//! Attachments: files the user gives one message. Each is copied into Lumen's data folder under its
//! SHA-256 (`files/<hash>`), so the original is never touched and the same file is stored once. Text
//! is extracted once, into `files/<hash>.txt`. Messages keep only a `FileRef`; contents never go into
//! settings or the chat file. See docs/workspace.md.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// Largest file Lumen will attach.
pub const MAX_FILE: u64 = 25 * 1024 * 1024;
/// Largest image sent to a provider (Anthropic's per-image limit; OpenAI and Gemini allow more).
pub const MAX_IMAGE: u64 = 5 * 1024 * 1024;
/// Most characters of one file's text sent with a message (about 50,000 tokens).
pub const MAX_TEXT_CHARS: usize = 200_000;
/// Most bytes read out of one entry of a zip-based document (guards against zip bombs).
const MAX_UNZIPPED: u64 = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Kind {
    #[default]
    Text,
    Image,
    Pdf,
    Docx,
    Xlsx,
    Pptx,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Text => "Text",
            Kind::Image => "Image",
            Kind::Pdf => "PDF",
            Kind::Docx => "Word document",
            Kind::Xlsx => "Excel workbook",
            Kind::Pptx => "PowerPoint presentation",
        }
    }
}

/// What a message keeps about an attached file.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct FileRef {
    /// SHA-256 of the content, hex. Also the stored file's name.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// image/png and so on; empty for documents.
    pub mime: String,
    #[ts(type = "number")]
    pub size: u64,
    /// Characters of extracted text (0 for images).
    #[ts(type = "number")]
    pub chars: u64,
    /// Something the user should know, such as "Not UTF-8; read as Windows-1252".
    pub note: String,
}

/// A valid file id: 64 lowercase hex digits. Ids name files in the data folder, so nothing else is accepted.
pub fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn dir(data: &Path) -> PathBuf {
    data.join("files")
}

fn blob(data: &Path, id: &str) -> PathBuf {
    dir(data).join(id)
}

fn text_path(data: &Path, id: &str) -> PathBuf {
    dir(data).join(format!("{id}.txt"))
}

const TEXT_EXT: &[&str] = &[
    "txt",
    "md",
    "markdown",
    "rst",
    "json",
    "jsonc",
    "yaml",
    "yml",
    "toml",
    "xml",
    "csv",
    "tsv",
    "log",
    "ini",
    "cfg",
    "conf",
    "env.example",
    "html",
    "htm",
    "css",
    "scss",
    "less",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "jsx",
    "svelte",
    "vue",
    "rs",
    "py",
    "cs",
    "cpp",
    "cc",
    "cxx",
    "c",
    "h",
    "hpp",
    "java",
    "kt",
    "kts",
    "go",
    "sql",
    "sh",
    "bash",
    "ps1",
    "bat",
    "cmd",
    "rb",
    "php",
    "swift",
    "lua",
    "gd",
    "shader",
    "hlsl",
    "glsl",
    "r",
    "m",
    "dart",
    "scala",
    "tex",
    "svg",
    "gitignore",
    "dockerfile",
    "makefile",
    "gradle",
    "proto",
    "graphql",
    "uproject",
    "uplugin",
    "csproj",
    "sln",
    "props",
    "editorconfig",
    "lock",
];

pub fn is_text_ext(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or(&lower);
    TEXT_EXT.contains(&ext)
}

fn ext(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Kind and MIME type from the content (magic bytes) first, the name second. Err: unsupported, with why.
pub fn detect(name: &str, bytes: &[u8]) -> Result<(Kind, &'static str), String> {
    let starts = |m: &[u8]| bytes.starts_with(m);
    if starts(b"\x89PNG\r\n\x1a\n") {
        return Ok((Kind::Image, "image/png"));
    }
    if starts(&[0xFF, 0xD8, 0xFF]) {
        return Ok((Kind::Image, "image/jpeg"));
    }
    if starts(b"GIF87a") || starts(b"GIF89a") {
        return Ok((Kind::Image, "image/gif"));
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok((Kind::Image, "image/webp"));
    }
    if starts(b"%PDF-") {
        return Ok((Kind::Pdf, ""));
    }
    if starts(b"PK\x03\x04") {
        return match ext(name).as_str() {
            "docx" => Ok((Kind::Docx, "")),
            "xlsx" => Ok((Kind::Xlsx, "")),
            "pptx" => Ok((Kind::Pptx, "")),
            e => Err(format!(
                "{} files aren't supported. Lumen reads text, code, PDF, Word (.docx), Excel (.xlsx), PowerPoint (.pptx) and PNG, JPEG, WebP or GIF images.",
                if e.is_empty() { "Zip".to_string() } else { format!(".{e}") }
            )),
        };
    }
    let head = &bytes[..bytes.len().min(8192)];
    let utf16 = starts(&[0xFF, 0xFE]) || starts(&[0xFE, 0xFF]);
    if !utf16 && head.contains(&0) {
        return Err(format!(
            "“{name}” is a binary file Lumen can't read. Supported: text and code, PDF, .docx, .xlsx, .pptx and PNG, JPEG, WebP or GIF images."
        ));
    }
    Ok((Kind::Text, ""))
}

/// Decodes text as faithfully as it can: UTF-8 (with or without BOM), UTF-16 with a BOM, otherwise
/// Windows-1252 with a note. Returns (text, note).
pub fn decode(bytes: &[u8]) -> (String, String) {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(rest).into_owned(), String::new());
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let enc = if bytes[0] == 0xFF {
            encoding_rs::UTF_16LE
        } else {
            encoding_rs::UTF_16BE
        };
        let (s, _, bad) = enc.decode(bytes);
        let note = if bad {
            "Some characters could not be decoded and were replaced."
        } else {
            ""
        };
        return (s.into_owned(), note.into());
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => (s.to_string(), String::new()),
        Err(_) => {
            let (s, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
            (
                s.into_owned(),
                "Not valid UTF-8, so it was read as Windows-1252.".into(),
            )
        }
    }
}

fn zip_entry(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.take(MAX_UNZIPPED).read_to_string(&mut s).ok()?;
    Some(s)
}

fn attr(e: &quick_xml::events::BytesStart, key: &[u8]) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == key)
        .and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()))
}

/// Walks XML and calls `f` for each start/empty tag (local name, element, is_empty), end tag and text.
enum X<'a> {
    Open(&'a [u8], &'a quick_xml::events::BytesStart<'a>),
    Close(&'a [u8]),
    Text(&'a str),
}

fn walk_xml(xml: &str, mut f: impl FnMut(X)) -> Result<(), String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    loop {
        match r.read_event().map_err(|e| format!("damaged XML ({e})"))? {
            Event::Start(e) => f(X::Open(e.local_name().as_ref(), &e)),
            Event::Empty(e) => {
                f(X::Open(e.local_name().as_ref(), &e));
                f(X::Close(e.local_name().as_ref()));
            }
            Event::End(e) => f(X::Close(e.local_name().as_ref())),
            Event::Text(t) => {
                if let Ok(s) = t.unescape() {
                    f(X::Text(&s))
                }
            }
            Event::CData(t) => f(X::Text(&String::from_utf8_lossy(&t))),
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

/// Word: paragraphs, headings as Markdown "#", table rows as "a | b | c".
fn docx(bytes: &[u8]) -> Result<String, String> {
    let mut z =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("not a valid .docx ({e})"))?;
    let xml = zip_entry(&mut z, "word/document.xml").ok_or("word/document.xml is missing")?;
    let mut out = String::new();
    let (mut para, mut heading, mut in_t, mut cells) =
        (String::new(), 0usize, false, Vec::<String>::new());
    let mut in_cell = 0usize;
    walk_xml(&xml, |x| match x {
        X::Open(b"pStyle", e) => {
            let v = attr(e, b"val").unwrap_or_default().to_ascii_lowercase();
            if let Some(n) = v.strip_prefix("heading") {
                heading = n.trim().parse().unwrap_or(1).clamp(1, 6);
            } else if v == "title" {
                heading = 1;
            }
        }
        X::Open(b"t", _) => in_t = true,
        X::Close(b"t") => in_t = false,
        X::Open(b"tab", _) => para.push('\t'),
        X::Open(b"br", _) | X::Open(b"cr", _) => para.push('\n'),
        X::Text(s) if in_t => para.push_str(s),
        X::Open(b"tc", _) => in_cell += 1,
        X::Close(b"tc") => {
            in_cell = in_cell.saturating_sub(1);
            cells.push(std::mem::take(&mut para).trim().to_string());
        }
        X::Close(b"tr") => {
            out.push_str(&cells.join(" | "));
            out.push('\n');
            cells.clear();
        }
        X::Close(b"tbl") => out.push('\n'),
        X::Close(b"p") if in_cell == 0 => {
            let t = std::mem::take(&mut para);
            if !t.trim().is_empty() {
                if heading > 0 {
                    out.push_str(&"#".repeat(heading));
                    out.push(' ');
                }
                out.push_str(t.trim_end());
                out.push_str("\n\n");
            }
            heading = 0;
        }
        X::Close(b"p") => para.push(' '),
        _ => {}
    })?;
    Ok(out)
}

/// Excel: one section per sheet, in workbook order, rows as "a | b | c" with the cell reference column kept.
fn xlsx(bytes: &[u8]) -> Result<String, String> {
    let mut z =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("not a valid .xlsx ({e})"))?;
    let mut shared = vec![];
    if let Some(xml) = zip_entry(&mut z, "xl/sharedStrings.xml") {
        let (mut cur, mut in_t, mut in_rph) = (String::new(), false, false);
        walk_xml(&xml, |x| match x {
            X::Open(b"rPh", _) => in_rph = true,
            X::Close(b"rPh") => in_rph = false,
            X::Open(b"t", _) => in_t = true,
            X::Close(b"t") => in_t = false,
            X::Text(s) if in_t && !in_rph => cur.push_str(s),
            X::Close(b"si") => shared.push(std::mem::take(&mut cur)),
            _ => {}
        })?;
    }
    let book = zip_entry(&mut z, "xl/workbook.xml").ok_or("xl/workbook.xml is missing")?;
    let mut sheets = vec![]; // (name, relationship id)
    walk_xml(&book, |x| {
        if let X::Open(b"sheet", e) = x {
            sheets.push((
                attr(e, b"name").unwrap_or_default(),
                attr(e, b"id").unwrap_or_default(),
            ));
        }
    })?;
    let mut targets = std::collections::HashMap::new();
    if let Some(rels) = zip_entry(&mut z, "xl/_rels/workbook.xml.rels") {
        walk_xml(&rels, |x| {
            if let X::Open(b"Relationship", e) = x {
                let t = attr(e, b"Target").unwrap_or_default();
                let t = t
                    .trim_start_matches('/')
                    .trim_start_matches("xl/")
                    .to_string();
                targets.insert(attr(e, b"Id").unwrap_or_default(), format!("xl/{t}"));
            }
        })?;
    }
    let mut out = String::new();
    for (i, (name, rid)) in sheets.iter().enumerate() {
        let path = targets
            .get(rid)
            .cloned()
            .unwrap_or(format!("xl/worksheets/sheet{}.xml", i + 1));
        let Some(xml) = zip_entry(&mut z, &path) else {
            continue;
        };
        out.push_str(&format!("## Sheet: {name}\n"));
        let (mut row, mut val, mut kind, mut in_v, mut col) = (
            Vec::<String>::new(),
            String::new(),
            String::new(),
            false,
            String::new(),
        );
        let mut r = String::new();
        walk_xml(&xml, |x| match x {
            X::Open(b"row", e) => {
                r = attr(e, b"r").unwrap_or_default();
                row.clear();
            }
            X::Open(b"c", e) => {
                kind = attr(e, b"t").unwrap_or_default();
                col = attr(e, b"r").unwrap_or_default();
                val.clear();
            }
            X::Open(b"v", _) | X::Open(b"t", _) => in_v = true,
            X::Close(b"v") | X::Close(b"t") => in_v = false,
            X::Text(s) if in_v => val.push_str(s),
            X::Close(b"c") => {
                let v = match kind.as_str() {
                    "s" => val
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| shared.get(i).cloned())
                        .unwrap_or_default(),
                    "b" => (if val.trim() == "1" { "TRUE" } else { "FALSE" }).into(),
                    _ => val.clone(),
                };
                if !v.is_empty() {
                    // Column letters keep gaps visible: "A: x | C: y".
                    let letters: String = col
                        .chars()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .collect();
                    row.push(format!("{letters}: {}", v.replace('\n', " ")));
                }
            }
            X::Close(b"row") if !row.is_empty() => {
                out.push_str(&format!("Row {r}: {}\n", row.join(" | ")));
            }
            _ => {}
        })?;
        out.push('\n');
    }
    if sheets.is_empty() {
        return Err("the workbook lists no sheets".into());
    }
    Ok(out)
}

/// PowerPoint: one section per slide, in file order, paragraphs on their own lines.
fn pptx(bytes: &[u8]) -> Result<String, String> {
    let mut z =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("not a valid .pptx ({e})"))?;
    let mut slides: Vec<(u32, String)> = z
        .file_names()
        .filter_map(|n| {
            let num = n
                .strip_prefix("ppt/slides/slide")?
                .strip_suffix(".xml")?
                .parse()
                .ok()?;
            Some((num, n.to_string()))
        })
        .collect();
    slides.sort();
    if slides.is_empty() {
        return Err("the presentation has no slides".into());
    }
    let mut out = String::new();
    for (n, path) in slides {
        let Some(xml) = zip_entry(&mut z, &path) else {
            continue;
        };
        out.push_str(&format!("## Slide {n}\n"));
        let (mut para, mut in_t) = (String::new(), false);
        walk_xml(&xml, |x| match x {
            X::Open(b"t", _) => in_t = true,
            X::Close(b"t") => in_t = false,
            X::Text(s) if in_t => para.push_str(s),
            X::Close(b"p") => {
                let t = std::mem::take(&mut para);
                if !t.trim().is_empty() {
                    out.push_str(t.trim());
                    out.push('\n');
                }
            }
            _ => {}
        })?;
        out.push('\n');
    }
    Ok(out)
}

fn pdf(bytes: &[u8]) -> Result<String, String> {
    // The PDF parser can panic on unusual files; a panic must not take the app down.
    let r = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(bytes));
    let text = match r {
        Ok(Ok(t)) => t,
        Ok(Err(e)) => return Err(format!("the PDF could not be read ({e})")),
        Err(_) => return Err("the PDF could not be read (the parser failed on this file)".into()),
    };
    if text.trim().is_empty() {
        return Err("no text was found in this PDF. Scanned pages are images, and Lumen can't read text from images in PDFs yet".into());
    }
    // Pages are separated by form feeds; show them as headings so excerpts can say which page.
    let pages: Vec<&str> = text.split('\x0c').collect();
    if pages.len() <= 1 {
        return Ok(text);
    }
    Ok(pages
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.trim().is_empty())
        .map(|(i, p)| format!("## Page {}\n{}\n", i + 1, p.trim()))
        .collect())
}

/// Extracted text of a document or text file. Err explains why nothing usable came out.
pub fn extract(kind: Kind, bytes: &[u8]) -> Result<(String, String), String> {
    let (text, note) = match kind {
        Kind::Text => decode(bytes),
        Kind::Docx => (docx(bytes)?, String::new()),
        Kind::Xlsx => (xlsx(bytes)?, String::new()),
        Kind::Pptx => (pptx(bytes)?, String::new()),
        Kind::Pdf => (pdf(bytes)?, String::new()),
        Kind::Image => return Ok((String::new(), String::new())),
    };
    if kind != Kind::Text && text.trim().is_empty() {
        return Err("no text was found in this file".into());
    }
    Ok((text, note))
}

/// Copies a file the user chose into the data folder and extracts its text. The original is only read.
pub fn import(data: &Path, src: &Path) -> Result<FileRef, String> {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let meta = fs::metadata(src).map_err(|e| format!("“{name}” can't be opened ({e})."))?;
    if meta.is_dir() {
        return Err(format!(
            "“{name}” is a folder. Add folders as workspace folders in the context menu instead."
        ));
    }
    if meta.len() > MAX_FILE {
        return Err(format!(
            "“{name}” is {} MB. Files can be up to {} MB.",
            meta.len() / 1_048_576,
            MAX_FILE / 1_048_576
        ));
    }
    let bytes = fs::read(src).map_err(|e| format!("“{name}” can't be read ({e})."))?;
    let (kind, mime) = detect(&name, &bytes)?;
    if kind == Kind::Image && bytes.len() as u64 > MAX_IMAGE {
        return Err(format!(
            "“{name}” is larger than {} MB, the most providers accept for one image.",
            MAX_IMAGE / 1_048_576
        ));
    }
    let (text, note) = extract(kind, &bytes).map_err(|e| format!("“{name}”: {e}."))?;
    let id = format!("{:x}", Sha256::digest(&bytes));
    fs::create_dir_all(dir(data))
        .map_err(|e| format!("Could not create the attachments folder ({e})."))?;
    let dest = blob(data, &id);
    if !dest.exists() {
        crate::store::write_atomic(&dest, &bytes)?;
    }
    if kind != Kind::Image {
        crate::store::write_atomic(&text_path(data, &id), text.as_bytes())?;
    }
    Ok(FileRef {
        id,
        name,
        kind,
        mime: mime.into(),
        size: bytes.len() as u64,
        chars: text.chars().count() as u64,
        note,
    })
}

/// The stored text of a document, re-extracted if the cache is gone. Err if the file itself is gone.
pub fn text(data: &Path, f: &FileRef) -> Result<String, String> {
    if !valid_id(&f.id) {
        return Err("invalid attachment".into());
    }
    if let Ok(t) = fs::read_to_string(text_path(data, &f.id)) {
        return Ok(t);
    }
    let bytes =
        fs::read(blob(data, &f.id)).map_err(|_| format!("“{}” is no longer stored", f.name))?;
    let (t, _) = extract(f.kind, &bytes)?;
    let _ = crate::store::write_atomic(&text_path(data, &f.id), t.as_bytes());
    Ok(t)
}

pub fn bytes(data: &Path, f: &FileRef) -> Result<Vec<u8>, String> {
    if !valid_id(&f.id) {
        return Err("invalid attachment".into());
    }
    fs::read(blob(data, &f.id)).map_err(|_| format!("“{}” is no longer stored", f.name))
}

/// A data: URL for showing an image attachment in the app (small images only).
pub fn preview(data: &Path, f: &FileRef) -> Option<String> {
    use base64::Engine;
    if f.kind != Kind::Image || f.size > 2 * 1024 * 1024 {
        return None;
    }
    let b = bytes(data, f).ok()?;
    Some(format!(
        "data:{};base64,{}",
        f.mime,
        base64::engine::general_purpose::STANDARD.encode(b)
    ))
}

/// Deletes stored files no message refers to. Files younger than `grace_ms` are kept, because the
/// composer may hold them for a message not sent yet. Returns how many files were removed.
pub fn collect_garbage(data: &Path, referenced: &HashSet<String>, grace_ms: u64) -> usize {
    let Ok(rd) = fs::read_dir(dir(data)) else {
        return 0;
    };
    let now = std::time::SystemTime::now();
    let mut n = 0;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let id = name.strip_suffix(".txt").unwrap_or(&name);
        if !valid_id(id) || referenced.contains(id) {
            continue;
        }
        let age = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if age >= grace_ms && fs::remove_file(e.path()).is_ok() && !name.ends_with(".txt") {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    pub fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lumen-files-{tag}-{}", crate::net::now_ms()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    pub fn zip_of(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            for (name, body) in entries {
                w.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                w.write_all(body.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    /// A one-page PDF with "Hello PDF" in Helvetica, offsets computed so the xref is valid.
    pub fn tiny_pdf(text: &str) -> Vec<u8> {
        let stream = format!("BT /F1 18 Tf 72 720 Td ({text}) Tj ET");
        let objs = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
            format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offs = vec![];
        for (i, o) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
        for o in offs {
            out.extend(format!("{o:010} 00000 n \n").bytes());
        }
        out.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .bytes(),
        );
        out
    }

    #[test]
    fn detects_by_content_and_refuses_binaries() {
        assert_eq!(
            detect("a.png", b"\x89PNG\r\n\x1a\nrest").unwrap(),
            (Kind::Image, "image/png")
        );
        assert_eq!(
            detect("renamed.txt", &[0xFF, 0xD8, 0xFF, 0xE0]).unwrap().0,
            Kind::Image,
            "content wins over the name"
        );
        assert_eq!(
            detect("x.webp", b"RIFF\0\0\0\0WEBPVP8 ").unwrap().1,
            "image/webp"
        );
        assert_eq!(detect("doc.pdf", b"%PDF-1.7").unwrap().0, Kind::Pdf);
        assert_eq!(detect("a.docx", b"PK\x03\x04..").unwrap().0, Kind::Docx);
        assert!(detect("a.zip", b"PK\x03\x04..")
            .unwrap_err()
            .contains(".zip files aren't supported"));
        assert!(detect("game.exe", b"MZ\x90\0\x03\0\0\0")
            .unwrap_err()
            .contains("binary"));
        assert_eq!(detect("main.rs", b"fn main() {}").unwrap().0, Kind::Text);
        assert_eq!(
            detect("u16.txt", &[0xFF, 0xFE, b'h', 0]).unwrap().0,
            Kind::Text,
            "UTF-16 has NULs but is text"
        );
        assert!(valid_id(&"a".repeat(64)) && !valid_id("../../etc") && !valid_id(&"A".repeat(64)));
    }

    #[test]
    fn decodes_utf8_utf16_and_falls_back_to_windows_1252() {
        assert_eq!(decode("héllo".as_bytes()), ("héllo".into(), String::new()));
        assert_eq!(decode(b"\xEF\xBB\xBFbom").0, "bom");
        assert_eq!(decode(&[0xFF, 0xFE, b'h', 0, b'i', 0]).0, "hi");
        assert_eq!(decode(&[0xFE, 0xFF, 0, b'h', 0, b'i']).0, "hi");
        let (s, note) = decode(b"caf\xE9");
        assert_eq!(s, "café");
        assert!(note.contains("Windows-1252"));
    }

    #[test]
    fn office_documents_keep_their_structure() {
        let d = zip_of(&[(
            "word/document.xml",
            r#"<w:document xmlns:w="w"><w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Plan</w:t></w:r></w:p>
            <w:p><w:r><w:t xml:space="preserve">First &amp; </w:t></w:r><w:r><w:t>second.</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            </w:body></w:document>"#,
        )]);
        let t = docx(&d).unwrap();
        assert!(
            t.contains("# Plan\n") && t.contains("First & second.") && t.contains("A | B"),
            "{t}"
        );

        let x = zip_of(&[
            (
                "xl/workbook.xml",
                r#"<workbook><sheets><sheet name="Budget" sheetId="1" r:id="rId1" xmlns:r="r"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/sharedStrings.xml",
                r#"<sst><si><t>Item</t></si><si><t>Cost</t></si><si><t>GPU</t></si></sst>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet><sheetData>
                <row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row>
                <row r="2"><c r="A2" t="s"><v>2</v></c><c r="C2"><v>1299.5</v></c></row>
                </sheetData></worksheet>"#,
            ),
        ]);
        let t = xlsx(&x).unwrap();
        assert!(
            t.contains("## Sheet: Budget")
                && t.contains("Row 1: A: Item | B: Cost")
                && t.contains("Row 2: A: GPU | C: 1299.5"),
            "{t}"
        );

        let p = zip_of(&[
            (
                "ppt/slides/slide2.xml",
                r#"<p:sld><a:p><a:r><a:t>Second</a:t></a:r></a:p></p:sld>"#,
            ),
            (
                "ppt/slides/slide10.xml",
                r#"<p:sld><a:p><a:r><a:t>Tenth</a:t></a:r></a:p></p:sld>"#,
            ),
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld><a:p><a:r><a:t>Title </a:t></a:r><a:r><a:t>slide</a:t></a:r></a:p></p:sld>"#,
            ),
        ]);
        let t = pptx(&p).unwrap();
        let (a, b, c) = (
            t.find("Slide 1").unwrap(),
            t.find("Slide 2").unwrap(),
            t.find("Slide 10").unwrap(),
        );
        assert!(
            a < b && b < c && t.contains("Title slide"),
            "slides in numeric order: {t}"
        );
        assert!(docx(b"PK\x03\x04garbage").is_err());
    }

    #[test]
    fn pdf_text_is_extracted_and_empty_pdfs_say_so() {
        let t = pdf(&tiny_pdf("Hello PDF")).unwrap();
        assert!(t.contains("Hello PDF"), "{t:?}");
        assert!(pdf(b"%PDF-1.4 not really").is_err());
    }

    #[test]
    fn oversized_files_and_images_are_refused_before_reading() {
        let data = tmp("sizes");
        let big = data.join("big.txt");
        fs::File::create(&big)
            .unwrap()
            .set_len(MAX_FILE + 1)
            .unwrap();
        assert!(import(&data, &big)
            .unwrap_err()
            .contains("Files can be up to 25 MB"));
        let img = data.join("huge.png");
        let mut f = fs::File::create(&img).unwrap();
        std::io::Write::write_all(&mut f, &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a])
            .unwrap();
        f.set_len(MAX_IMAGE + 1).unwrap();
        drop(f);
        assert!(import(&data, &img)
            .unwrap_err()
            .contains("most providers accept for one image"));
        assert!(!dir(&data).exists(), "nothing was stored");
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn import_copies_dedupes_never_touches_the_original_and_collects_garbage() {
        let data = tmp("import");
        let src = data.join("notes.md");
        fs::write(&src, "# Notes\nhello").unwrap();
        let before = fs::read(&src).unwrap();
        let a = import(&data, &src).unwrap();
        let b = import(&data, &src).unwrap();
        assert_eq!(a.id, b.id, "same content, same id");
        assert_eq!(
            (a.kind, a.chars, a.name.as_str()),
            (Kind::Text, 13, "notes.md")
        );
        assert_eq!(fs::read(&src).unwrap(), before, "the original is unchanged");
        assert_eq!(
            fs::read_dir(dir(&data)).unwrap().count(),
            2,
            "one copy plus its text"
        );
        assert_eq!(text(&data, &a).unwrap(), "# Notes\nhello");
        fs::remove_file(text_path(&data, &a.id)).unwrap();
        assert_eq!(
            text(&data, &a).unwrap(),
            "# Notes\nhello",
            "text is rebuilt from the copy"
        );

        assert!(import(&data, &data).unwrap_err().contains("folder"));
        let big = data.join("big.bin");
        fs::File::create(&big)
            .unwrap()
            .set_len(MAX_FILE + 1)
            .unwrap();
        assert!(import(&data, &big).unwrap_err().contains("up to 25 MB"));
        assert!(import(&data, &data.join("missing.txt"))
            .unwrap_err()
            .contains("can't be opened"));

        let mut keep = HashSet::new();
        assert_eq!(
            collect_garbage(&data, &keep, 60_000),
            0,
            "young files are kept for the composer"
        );
        keep.insert(a.id.clone());
        assert_eq!(collect_garbage(&data, &keep, 0), 0, "referenced files stay");
        assert_eq!(collect_garbage(&data, &HashSet::new(), 0), 1);
        assert!(fs::read_dir(dir(&data)).unwrap().next().is_none());
        assert!(src.exists(), "the original survives garbage collection");
        fs::remove_dir_all(&data).unwrap();
    }
}
