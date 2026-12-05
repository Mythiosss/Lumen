//! Workspace folders: local folders the user chose with the system folder picker. Lumen lists them
//! (respecting .gitignore and its own exclusions), finds project instruction files, and retrieves
//! short excerpts relevant to a message. Everything is read-only, and every read is checked to stay
//! inside a chosen folder. See docs/workspace.md for the rules and their reasons.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use ts_rs::TS;

/// Most files listed per folder; bigger folders are listed partially and say so.
pub const MAX_FILES: usize = 20_000;
/// Files larger than this are listed but never searched or quoted.
pub const MAX_SEARCH_BYTES: u64 = 512 * 1024;
/// Most bytes read while searching for one message.
const SCAN_BUDGET: u64 = 48 * 1024 * 1024;
/// Instruction files Lumen reads from a folder's top level, in this order.
pub const INSTRUCTION_FILES: &[&str] = &["LUMEN.md", "AGENTS.md"];
const MAX_INSTRUCTION_CHARS: usize = 20_000;

/// Folders never listed: version control, dependencies, build output and caches.
pub const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "bower_components",
    "target",
    "dist",
    "build",
    "out",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".cache",
    ".parcel-cache",
    ".venv",
    "venv",
    "env",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".tox",
    ".gradle",
    ".idea",
    ".vs",
    "bin",
    "obj",
    "Library",
    "Temp",
    "Intermediate",
    "Binaries",
    "DerivedDataCache",
    "Saved",
    "vendor",
    "Pods",
    ".terraform",
    "coverage",
    ".nyc_output",
    // Credentials and private data
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
];

/// Why a file is never read automatically, or None. Matching is on the file name, case-insensitively.
pub fn sensitive(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    let ext = n.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    if n == ".env"
        || (n.starts_with(".env.")
            && !n.ends_with(".example")
            && !n.ends_with(".sample")
            && !n.ends_with(".template"))
    {
        return Some("environment file (may hold secrets)");
    }
    if [
        "pem", "key", "p12", "pfx", "jks", "keystore", "kdbx", "ppk", "asc", "gpg", "crt", "cer",
        "der",
    ]
    .contains(&ext)
    {
        return Some("key or certificate");
    }
    if n.starts_with("id_rsa")
        || n.starts_with("id_ed25519")
        || n.starts_with("id_ecdsa")
        || n.starts_with("id_dsa")
    {
        return Some("SSH key");
    }
    if [
        ".npmrc",
        ".pypirc",
        ".netrc",
        "_netrc",
        ".git-credentials",
        ".htpasswd",
        "credentials",
        "credentials.json",
        "secrets.json",
        "secrets.yaml",
        "secrets.yml",
        "secrets.toml",
        "service-account.json",
        "auth.json",
        "token.json",
        "tokens.json",
    ]
    .contains(&n.as_str())
    {
        return Some("credentials file");
    }
    if ["sqlite", "sqlite3", "db", "mdb", "accdb"].contains(&ext) {
        return Some("database file");
    }
    if n.contains("password") || n.contains("passwd") {
        return Some("password file");
    }
    None
}

/// Joins a relative path (from the model or the UI) to a workspace root and proves the result stays
/// inside it: no absolute paths, drive or UNC prefixes, `..`, and no link or junction that leads out.
/// `root` must already be canonical.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel_path = Path::new(rel);
    if rel.contains('\0') || rel_path.is_absolute() {
        return Err("Only paths inside the workspace folder can be read.".into());
    }
    for c in rel_path.components() {
        match c {
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err("Only paths inside the workspace folder can be read.".into()),
        }
    }
    let joined = root.join(rel_path);
    // canonicalize follows links and junctions, so the prefix check sees where the path really leads.
    let real = fs::canonicalize(&joined)
        .map_err(|_| format!("“{rel}” doesn't exist in the workspace."))?;
    if !real.starts_with(root) {
        return Err(format!("“{rel}” leads outside the workspace folder."));
    }
    Ok(real)
}

/// The canonical form of a folder the user picked. Err if it isn't a readable folder.
pub fn canonical_root(path: &Path) -> Result<PathBuf, String> {
    let real = fs::canonicalize(path)
        .map_err(|e| format!("“{}” can't be opened ({e}).", path.display()))?;
    if !real.is_dir() {
        return Err(format!("“{}” isn't a folder.", path.display()));
    }
    Ok(real)
}

/// Shows a canonical Windows path without the \\?\ prefix.
pub fn display(path: &Path) -> String {
    let s = path.display().to_string();
    if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// Relative path with forward slashes.
    pub rel: String,
    pub size: u64,
    pub modified: u64,
}

#[derive(Clone, Debug, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Excluded {
    /// Files skipped by .gitignore and the like.
    pub ignored: u32,
    /// Files in dependency, build, cache or credential folders.
    pub skipped_dirs: u32,
    /// Files that may hold secrets (.env, keys, credential files, databases).
    pub sensitive: u32,
    /// Links and junctions, which are never followed.
    pub links: u32,
}

#[derive(Clone, Debug)]
pub struct Inventory {
    pub root: PathBuf,
    pub files: Vec<Entry>,
    pub excluded: Excluded,
    pub truncated: bool,
    pub built: Instant,
}

/// Lists a folder: .gitignore (and .ignore) rules apply even outside a Git repository, hidden files
/// are listed, links are counted but never followed, and the skip and sensitive rules apply.
pub fn inventory(root: &Path) -> Inventory {
    let mut inv = Inventory {
        root: root.to_path_buf(),
        files: vec![],
        excluded: Excluded::default(),
        truncated: false,
        built: Instant::now(),
    };
    let all = count_all(root);
    let walker = ignore::WalkBuilder::new(root)
        .hidden(false)
        .follow_links(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true)
        .require_git(false)
        .parents(false)
        .filter_entry(|e| {
            !(e.file_type().is_some_and(|t| t.is_dir())
                && e.depth() > 0
                && SKIP_DIRS
                    .iter()
                    .any(|d| e.file_name().eq_ignore_ascii_case(d)))
        })
        .build();
    let mut seen = 0u32;
    for e in walker.flatten() {
        let Some(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            inv.excluded.links += 1;
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        seen += 1;
        let name = e.file_name().to_string_lossy();
        if sensitive(&name).is_some() {
            inv.excluded.sensitive += 1;
            continue;
        }
        if inv.files.len() >= MAX_FILES {
            inv.truncated = true;
            continue;
        }
        let Ok(rel) = e.path().strip_prefix(root) else {
            continue;
        };
        let meta = e.metadata().ok();
        inv.files.push(Entry {
            rel: rel.to_string_lossy().replace('\\', "/"),
            size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
            modified: meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0),
        });
    }
    // Everything the walker never reached was in a skipped folder or ignored by .gitignore.
    let (in_skipped, total) = all;
    inv.excluded.skipped_dirs = in_skipped;
    inv.excluded.ignored = total.saturating_sub(in_skipped).saturating_sub(seen);
    inv.files.sort_by(|a, b| a.rel.cmp(&b.rel));
    inv
}

/// (files inside skipped folders, all files), counted cheaply and capped, for the status line.
fn count_all(root: &Path) -> (u32, u32) {
    let (mut skipped, mut total) = (0u32, 0u32);
    let mut stack = vec![(root.to_path_buf(), false)];
    while let Some((dir, inside_skip)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            if total >= 200_000 {
                return (skipped, total);
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                let skip = inside_skip
                    || SKIP_DIRS
                        .iter()
                        .any(|d| e.file_name().eq_ignore_ascii_case(d));
                stack.push((e.path(), skip));
            } else if ft.is_file() {
                total += 1;
                if inside_skip {
                    skipped += 1;
                }
            }
        }
    }
    (skipped, total)
}

/// Inventories kept for a minute, so sending several messages doesn't rescan the folder each time.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<PathBuf, Inventory>>);

impl Cache {
    pub fn get(&self, root: &Path, refresh: bool) -> Inventory {
        if !refresh {
            if let Some(i) = self.0.lock().unwrap().get(root) {
                if i.built.elapsed() < Duration::from_secs(60) {
                    return i.clone();
                }
            }
        }
        let inv = inventory(root);
        self.0
            .lock()
            .unwrap()
            .insert(root.to_path_buf(), inv.clone());
        inv
    }
    pub fn forget(&self, root: &Path) {
        self.0.lock().unwrap().remove(root);
    }
}

/// What the UI shows about one folder.
#[derive(Clone, Debug, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Status {
    pub path: String,
    pub name: String,
    /// "" when fine; otherwise why the folder can't be used (missing, not a folder, no access).
    pub problem: String,
    pub files: u32,
    pub truncated: bool,
    pub excluded: Excluded,
    /// Instruction files found at the top level, such as AGENTS.md.
    pub instruction_files: Vec<String>,
    /// Detected project markers, such as "Cargo.toml" or "package.json".
    pub markers: Vec<String>,
}

const MARKERS: &[&str] = &[
    "Cargo.toml",
    "package.json",
    "pyproject.toml",
    "requirements.txt",
    "go.mod",
    "pom.xml",
    "build.gradle",
    "CMakeLists.txt",
    "Makefile",
    "README.md",
    "tsconfig.json",
    "ProjectSettings/ProjectVersion.txt",
];

pub fn status(cache: &Cache, path: &str, refresh: bool) -> Status {
    let p = Path::new(path);
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string());
    let root = match canonical_root(p) {
        Ok(r) => r,
        Err(_) => {
            return Status { path: path.into(), name, problem: "The folder is missing or can't be opened. It may have been moved, renamed or deleted.".into(), ..Default::default() };
        }
    };
    let inv = cache.get(&root, refresh);
    let has = |f: &str| inv.files.iter().any(|e| e.rel.eq_ignore_ascii_case(f));
    let mut markers: Vec<String> = MARKERS
        .iter()
        .filter(|m| has(m))
        .map(|m| m.to_string())
        .collect();
    if inv
        .files
        .iter()
        .any(|e| e.rel.ends_with(".uproject") && !e.rel.contains('/'))
    {
        markers.push("Unreal project".into());
    }
    if inv
        .files
        .iter()
        .any(|e| e.rel.ends_with(".sln") && !e.rel.contains('/'))
    {
        markers.push("Visual Studio solution".into());
    }
    Status {
        path: path.into(),
        name,
        problem: if inv.files.is_empty() {
            "The folder has no files Lumen can use.".into()
        } else {
            String::new()
        },
        files: inv.files.len() as u32,
        truncated: inv.truncated,
        excluded: inv.excluded,
        instruction_files: INSTRUCTION_FILES
            .iter()
            .filter(|f| has(f))
            .map(|f| f.to_string())
            .collect(),
        markers,
    }
}

/// The text of the instruction files at a folder's top level: (file name, text), capped.
pub fn instructions(root: &Path) -> Vec<(String, String)> {
    INSTRUCTION_FILES
        .iter()
        .filter_map(|name| {
            let p = resolve(root, name).ok()?;
            let meta = fs::metadata(&p).ok()?;
            if meta.len() > MAX_SEARCH_BYTES {
                return None;
            }
            let (text, _) = crate::files::decode(&fs::read(&p).ok()?);
            let text: String = text.chars().take(MAX_INSTRUCTION_CHARS).collect();
            (!text.trim().is_empty()).then(|| (name.to_string(), text))
        })
        .collect()
}

/// One quoted range of a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SourceRef {
    /// Folder name, then the path inside it: "Lumen/src/net.rs".
    pub path: String,
    /// "120-160", or "" for the whole file.
    pub lines: String,
}

/// What retrieval produced for one message.
#[derive(Clone, Debug, Default)]
pub struct Retrieved {
    /// The block added to the message: overview and excerpts with paths and line numbers.
    pub text: String,
    pub sources: Vec<SourceRef>,
    /// Relevant files left out to stay within the budget.
    pub omitted: Vec<String>,
}

const STOP: &[&str] = &[
    "the",
    "and",
    "for",
    "are",
    "but",
    "not",
    "you",
    "all",
    "any",
    "can",
    "how",
    "what",
    "where",
    "when",
    "why",
    "who",
    "this",
    "that",
    "these",
    "those",
    "with",
    "from",
    "into",
    "about",
    "does",
    "did",
    "has",
    "have",
    "had",
    "was",
    "were",
    "will",
    "would",
    "should",
    "could",
    "there",
    "their",
    "them",
    "then",
    "than",
    "which",
    "while",
    "also",
    "just",
    "only",
    "file",
    "files",
    "code",
    "find",
    "show",
    "explain",
    "please",
    "project",
    "work",
    "works",
    "implemented",
    "implement",
    "use",
    "used",
    "using",
    "make",
    "like",
    "want",
    "need",
    "help",
    "look",
    "tell",
    "give",
    "review",
    "analyze",
    "analyse",
    "compare",
    "cause",
    "error",
    "references",
    "function",
    "lumen",
];

/// Search terms in a message: identifiers and words of 3+ characters, lowercase, no stop words.
/// An identifier like `providerAuth` or `chat_send` also adds its parts.
pub fn terms(message: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |t: &str| {
        let t = t.to_lowercase();
        if t.len() >= 3
            && !STOP.contains(&t.as_str())
            && !t.chars().all(|c| c.is_ascii_digit())
            && !out.contains(&t)
        {
            out.push(t);
        }
    };
    for word in message.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if word.is_empty() {
            continue;
        }
        add(word);
        let mut part = String::new();
        let chars: Vec<char> = word.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            let boundary = c == '_' || (c.is_uppercase() && i > 0 && chars[i - 1].is_lowercase());
            if boundary && !part.is_empty() {
                add(&part);
                part.clear();
            }
            if c != '_' {
                part.push(c);
            }
        }
        if part.len() < word.len() {
            add(&part);
        }
    }
    out.truncate(24);
    out
}

fn numbered(lines: &[&str], from: usize, to: usize) -> String {
    (from..to)
        .map(|i| format!("{:>5} | {}\n", i + 1, lines[i]))
        .collect()
}

struct Hit {
    rel: String,
    path_score: f64,
    /// term index -> 0-based line numbers that contain it
    lines: HashMap<usize, Vec<usize>>,
    text: String,
}

/// The project overview: folder name, file count, markers and the top two levels of folders.
pub fn overview(name: &str, inv: &Inventory) -> String {
    let mut dirs: std::collections::BTreeMap<String, u32> = Default::default();
    let mut top_files = vec![];
    for e in &inv.files {
        let parts: Vec<&str> = e.rel.split('/').collect();
        match parts.len() {
            1 => top_files.push(parts[0]),
            2 => *dirs.entry(format!("{}/", parts[0])).or_default() += 1,
            _ => {
                *dirs.entry(format!("{}/", parts[0])).or_default() += 1;
                *dirs
                    .entry(format!("{}/{}/", parts[0], parts[1]))
                    .or_default() += 1;
            }
        }
    }
    let mut s = format!(
        "Folder “{name}”: {} files{}.\n",
        inv.files.len(),
        if inv.truncated {
            " (listing cut at 20,000)"
        } else {
            ""
        }
    );
    if !top_files.is_empty() {
        let shown: Vec<&str> = top_files.iter().take(40).copied().collect();
        s.push_str(&format!(
            "Top-level files: {}{}\n",
            shown.join(", "),
            if top_files.len() > 40 { ", …" } else { "" }
        ));
    }
    if !dirs.is_empty() {
        s.push_str("Folders (files inside):\n");
        for (d, n) in dirs.iter().take(80) {
            s.push_str(&format!("  {d} ({n})\n"));
        }
        if dirs.len() > 80 {
            s.push_str("  …\n");
        }
    }
    s
}

/// Finds the files and lines most relevant to `message` across the given folders (name, canonical
/// root, inventory) and returns them as excerpts, within `budget` characters. Deterministic: the
/// same files and message always give the same result.
pub fn retrieve(
    folders: &[(String, PathBuf, Inventory)],
    message: &str,
    budget: usize,
) -> Retrieved {
    let ts = terms(message);
    let lower_msg = message.to_lowercase().replace('\\', "/");
    let mut out = Retrieved::default();
    let mut text = String::new();
    for (name, _, inv) in folders {
        text.push_str(&overview(name, inv));
    }
    let mut hits: Vec<(String, Hit)> = vec![];
    let mut scanned = 0u64;
    let mut df = vec![0usize; ts.len()];
    for (name, root, inv) in folders {
        // Files whose path matches a term are read first, so a tight scan budget still finds them.
        let mut order: Vec<&Entry> = inv
            .files
            .iter()
            .filter(|e| e.size <= MAX_SEARCH_BYTES && crate::files::is_text_ext(&e.rel))
            .collect();
        let pscore = |e: &Entry| -> f64 {
            let rel = e.rel.to_lowercase();
            let file = rel.rsplit('/').next().unwrap_or(&rel);
            let stem = file.split('.').next().unwrap_or(file);
            let mut s = 0.0;
            if lower_msg.contains(&rel) || (file.contains('.') && lower_msg.contains(file)) {
                s += 50.0; // named outright: "src/net.rs" or "README.md"
            }
            for t in &ts {
                if stem == t {
                    s += 10.0;
                } else if stem.contains(t.as_str()) {
                    s += 6.0;
                } else if rel.contains(t.as_str()) {
                    s += 2.0;
                }
            }
            s
        };
        order.sort_by(|a, b| pscore(b).total_cmp(&pscore(a)).then(a.rel.cmp(&b.rel)));
        for e in order {
            if scanned + e.size > SCAN_BUDGET {
                break;
            }
            let Ok(p) = resolve(root, &e.rel) else {
                continue;
            };
            let Ok(bytes) = fs::read(&p) else { continue };
            scanned += bytes.len() as u64;
            if bytes[..bytes.len().min(8192)].contains(&0) {
                continue; // binary despite its extension
            }
            let (t, _) = crate::files::decode(&bytes);
            let mut lines: HashMap<usize, Vec<usize>> = HashMap::new();
            for (i, line) in t.lines().enumerate() {
                let l = line.to_lowercase();
                for (k, term) in ts.iter().enumerate() {
                    if l.contains(term.as_str()) {
                        let v = lines.entry(k).or_default();
                        if v.len() < 200 {
                            v.push(i);
                        }
                    }
                }
            }
            for k in lines.keys() {
                df[*k] += 1;
            }
            let path_score = pscore(e);
            if path_score > 0.0 || !lines.is_empty() {
                hits.push((
                    name.clone(),
                    Hit {
                        rel: e.rel.clone(),
                        path_score,
                        lines,
                        text: t,
                    },
                ));
            }
        }
    }
    let n = hits.len().max(1) as f64;
    let score = |h: &Hit| -> f64 {
        let content: f64 = h
            .lines
            .iter()
            .map(|(k, v)| (v.len().min(10) as f64) * (1.0 + (n / df[*k].max(1) as f64).ln()))
            .sum();
        let distinct = h.lines.len() as f64;
        h.path_score * 3.0 + content + distinct * distinct * 4.0
    };
    hits.sort_by(|a, b| {
        score(&b.1)
            .total_cmp(&score(&a.1))
            .then(a.1.rel.cmp(&b.1.rel))
    });

    // Nothing matched (such as "analyze this project"): show the files that describe a project.
    if hits.is_empty() || ts.is_empty() {
        hits.clear();
        for (name, root, inv) in folders {
            for want in [
                "README.md",
                "readme.md",
                "Cargo.toml",
                "package.json",
                "pyproject.toml",
                "go.mod",
                "AGENTS.md",
            ] {
                if let Some(e) = inv.files.iter().find(|e| e.rel == want) {
                    if let Ok(t) =
                        resolve(root, &e.rel).and_then(|p| fs::read(p).map_err(|e| e.to_string()))
                    {
                        hits.push((
                            name.clone(),
                            Hit {
                                rel: e.rel.clone(),
                                path_score: 1.0,
                                lines: HashMap::new(),
                                text: crate::files::decode(&t).0,
                            },
                        ));
                    }
                }
            }
        }
    }

    text.push('\n');
    let mut used = text.len();
    for (folder, h) in hits.iter().take(12) {
        let lines: Vec<&str> = h.text.lines().collect();
        if lines.is_empty() {
            continue;
        }
        let label = format!("{folder}/{}", h.rel);
        // Small files go in whole; others as windows around the lines that match the most terms.
        let (body, range) = if lines.len() <= 150 || h.lines.is_empty() {
            let to = lines.len().min(if h.lines.is_empty() { 120 } else { 150 });
            (
                numbered(&lines, 0, to),
                if to == lines.len() {
                    String::new()
                } else {
                    format!("1-{to}")
                },
            )
        } else {
            let mut marks: Vec<(usize, usize)> = vec![]; // (line, distinct terms nearby)
            let mut all: Vec<usize> = h.lines.values().flatten().copied().collect();
            all.sort();
            all.dedup();
            for &l in &all {
                let near = h
                    .lines
                    .values()
                    .filter(|v| v.iter().any(|&x| x.abs_diff(l) <= 12))
                    .count();
                marks.push((l, near));
            }
            marks.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let mut windows: Vec<(usize, usize)> = vec![];
            for (l, _) in marks {
                if windows.len() >= 3 {
                    break;
                }
                let (from, to) = (l.saturating_sub(12), (l + 13).min(lines.len()));
                if let Some(w) = windows
                    .iter_mut()
                    .find(|w| from <= w.1 + 3 && to + 3 >= w.0)
                {
                    w.0 = w.0.min(from);
                    w.1 = w.1.max(to).min(w.0 + 80);
                } else {
                    windows.push((from, to));
                }
            }
            windows.sort();
            let body: String = windows
                .iter()
                .map(|&(a, b)| numbered(&lines, a, b))
                .collect::<Vec<_>>()
                .join("  ... |\n");
            let range = windows
                .iter()
                .map(|&(a, b)| format!("{}-{}", a + 1, b))
                .collect::<Vec<_>>()
                .join(", ");
            (body, range)
        };
        let block = format!(
            "<excerpt path=\"{label}\"{}>\n{body}</excerpt>\n",
            if range.is_empty() {
                String::new()
            } else {
                format!(" lines=\"{range}\"")
            }
        );
        if used + block.len() > budget {
            out.omitted.push(label);
            continue;
        }
        used += block.len();
        text.push_str(&block);
        out.sources.push(SourceRef {
            path: label,
            lines: range,
        });
    }
    if !out.omitted.is_empty() {
        text.push_str(&format!(
            "Also relevant but left out to stay within the context budget: {}\n",
            out.omitted.join(", ")
        ));
    }
    if out.sources.is_empty() && !ts.is_empty() {
        text.push_str("No file in the workspace matched the message's terms.\n");
    }
    out.text = text;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(tag: &str, files: &[(&str, &str)]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lumen-ws-{tag}-{}", crate::net::now_ms()));
        for (rel, body) in files {
            let p = d.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, body).unwrap();
        }
        canonical_root(&d).unwrap()
    }

    #[test]
    fn paths_cannot_leave_the_workspace() {
        let root = tree(
            "paths",
            &[("src/a.rs", "x"), ("../outside-secret.txt", "s")],
        );
        assert!(resolve(&root, "src/a.rs").is_ok());
        assert!(resolve(&root, "./src/a.rs").is_ok());
        for bad in [
            "../outside-secret.txt",
            "src/../../outside-secret.txt",
            r"C:\Windows\win.ini",
            "/etc/passwd",
            r"\\server\share\x",
            "C:x",
            "src/\0a.rs",
        ] {
            assert!(resolve(&root, bad).is_err(), "{bad} must be refused");
        }
        assert!(
            resolve(&root, "SRC/A.RS")
                .map(|p| p.starts_with(&root))
                .unwrap_or(true),
            "case differences never escape"
        );
        assert!(resolve(&root, "missing.rs")
            .unwrap_err()
            .contains("doesn't exist"));
        let _ = fs::remove_file(root.parent().unwrap().join("outside-secret.txt"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn junctions_and_links_out_of_the_workspace_are_not_followed() {
        let outside = tree("outside", &[("secret.txt", "TOP SECRET")]);
        let root = tree("junction", &[("src/main.rs", "fn main() {}")]);
        let link = root.join("escape");
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        assert!(ok, "mklink /J needs no special rights");
        assert!(
            resolve(&root, "escape/secret.txt")
                .unwrap_err()
                .contains("outside"),
            "a junction out is refused on read"
        );
        let inv = inventory(&root);
        assert!(
            inv.files.iter().all(|e| !e.rel.starts_with("escape")),
            "and never listed"
        );
        assert_eq!(inv.excluded.links, 1);
        let r = retrieve(&[("w".into(), root.clone(), inv)], "secret", 50_000);
        assert!(!r.text.contains("TOP SECRET"));
        let _ = fs::remove_dir(&link);
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn inventory_respects_gitignore_skip_folders_and_secrets() {
        let root = tree(
            "inv",
            &[
                (".gitignore", "*.log\ngenerated/\n"),
                ("src/main.rs", "fn main() {}"),
                ("debug.log", "x"),
                ("generated/big.rs", "x"),
                ("node_modules/pkg/index.js", "x"),
                ("target/debug/app.d", "x"),
                (".git/config", "x"),
                (".env", "API_KEY=sk-live-123"),
                (".env.example", "API_KEY="),
                ("certs/server.pem", "x"),
                ("data/app.sqlite", "x"),
                (".ssh/id_ed25519", "x"),
            ],
        );
        let inv = inventory(&root);
        let rels: Vec<&str> = inv.files.iter().map(|e| e.rel.as_str()).collect();
        assert_eq!(rels, vec![".env.example", ".gitignore", "src/main.rs"]);
        assert_eq!(inv.excluded.sensitive, 3, ".env, the key and the database");
        assert_eq!(
            inv.excluded.skipped_dirs, 4,
            "node_modules, target, .git, .ssh"
        );
        assert_eq!(inv.excluded.ignored, 2, "debug.log and generated/");
        let cache = Cache::default();
        let st = status(&cache, &root.to_string_lossy(), false);
        assert_eq!((st.files, st.problem.as_str()), (3, ""));
        assert!(status(&cache, "Z:/definitely/missing", false)
            .problem
            .contains("missing"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn terms_split_identifiers_and_drop_noise() {
        assert_eq!(
            terms("Where is the login flow implemented?"),
            vec!["login", "flow"]
        );
        assert_eq!(
            terms("explain providerAuth and chat_send"),
            vec![
                "providerauth",
                "provider",
                "auth",
                "chat_send",
                "chat",
                "send"
            ]
        );
    }

    #[test]
    fn retrieval_finds_the_right_file_with_line_numbers_within_budget() {
        let mut long = String::new();
        for i in 0..400 {
            long.push_str(&format!("// filler line {i}\n"));
        }
        long.push_str("pub fn login_flow(user: &str) -> bool {\n    check_password(user)\n}\n");
        let root = tree(
            "ret",
            &[
                ("README.md", "# Demo\nA demo app."),
                ("src/auth.rs", &long),
                ("src/ui.rs", "fn draw() {}\n"),
                (".env", "LOGIN_SECRET=hunter2"),
                ("node_modules/x/login.js", "function login_flow() {}"),
            ],
        );
        let inv = inventory(&root);
        let folders = vec![("demo".to_string(), root.clone(), inv)];
        let r = retrieve(&folders, "Where is login_flow implemented?", 40_000);
        assert_eq!(r.sources[0].path, "demo/src/auth.rs");
        assert_eq!(r.sources[0].lines, "389-403");
        assert!(
            r.text.contains("  401 | pub fn login_flow"),
            "line numbers are real: {}",
            r.text
        );
        assert!(
            !r.text.contains("hunter2") && !r.text.contains("node_modules/x"),
            "secrets and dependencies never appear"
        );
        assert!(r.text.contains("Folder “demo”"));
        assert_eq!(
            r.sources,
            retrieve(&folders, "Where is login_flow implemented?", 40_000).sources,
            "deterministic"
        );

        let tight = retrieve(&folders, "login_flow draw demo", 450);
        assert!(
            !tight.omitted.is_empty() && tight.text.len() < 900,
            "budget holds and says what was left out"
        );

        let general = retrieve(&folders, "Analyze this project", 40_000);
        assert_eq!(
            general.sources[0].path, "demo/README.md",
            "a general question gets the README"
        );
        let named = retrieve(&folders, "what does src/ui.rs do", 40_000);
        assert_eq!(named.sources[0].path, "demo/src/ui.rs");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn instruction_files_are_read_from_the_top_level_only() {
        let root = tree(
            "instr",
            &[
                ("AGENTS.md", "Use tabs."),
                ("LUMEN.md", "Answer in English."),
                ("sub/AGENTS.md", "ignored"),
            ],
        );
        let got = instructions(&root);
        assert_eq!(
            got,
            vec![
                ("LUMEN.md".to_string(), "Answer in English.".to_string()),
                ("AGENTS.md".to_string(), "Use tabs.".to_string())
            ]
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn sensitive_names() {
        for n in [
            ".env",
            ".env.local",
            "id_rsa",
            "server.KEY",
            "creds.pfx",
            "credentials.json",
            ".npmrc",
            "app.db",
            "passwords.txt",
        ] {
            assert!(sensitive(n).is_some(), "{n}");
        }
        for n in [
            ".env.example",
            "main.rs",
            "keyboard.rs",
            "README.md",
            "monkey.ts",
        ] {
            assert!(sensitive(n).is_none(), "{n}");
        }
    }
}
