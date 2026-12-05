// Sidebar organization: chat sorting and folder grouping. Pure functions, so they are unit tested.

export type Sort = 'updated' | 'created' | 'oldest' | 'aToZ' | 'zToA';
export interface ChatLike { id: string; title?: string; created?: number; updated?: number; folder?: string }
export interface FolderLike { id: string; name: string }
export interface Section<C> { folder: FolderLike | null; chats: C[]; collapsed: boolean }

export const SORTS: { id: Sort; label: string }[] = [
  { id: 'updated', label: 'Recently updated' },
  { id: 'created', label: 'Recently created' },
  { id: 'oldest', label: 'Oldest first' },
  { id: 'aToZ', label: 'Name A–Z' },
  { id: 'zToA', label: 'Name Z–A' },
];

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
const title = (c: ChatLike) => (c.title || 'Untitled').trim();

/** A sorted copy. Ties fall back to the id so the order never jumps between renders. */
export function sortChats<C extends ChatLike>(chats: C[], mode: Sort): C[] {
  const by: Record<Sort, (a: C, b: C) => number> = {
    updated: (a, b) => (b.updated ?? 0) - (a.updated ?? 0),
    created: (a, b) => (b.created ?? 0) - (a.created ?? 0),
    oldest: (a, b) => (a.created ?? 0) - (b.created ?? 0),
    aToZ: (a, b) => collator.compare(title(a), title(b)),
    zToA: (a, b) => collator.compare(title(b), title(a)),
  };
  const cmp = by[mode] ?? by.updated;
  return [...chats].sort((a, b) => cmp(a, b) || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}

/** Folders A–Z (then by id, for duplicate names), each with its chats, then Unfiled.
 *  A chat pointing to a folder that no longer exists is Unfiled. While searching, only
 *  folders with matches are listed and none are collapsed. */
export function sections<C extends ChatLike>(chats: C[], folders: FolderLike[], mode: Sort, collapsed: string[], query = ''): Section<C>[] {
  const q = query.trim().toLowerCase();
  const shown = q ? chats.filter((c) => title(c).toLowerCase().includes(q)) : chats;
  const sorted = sortChats(shown, mode);
  const known = new Set(folders.map((f) => f.id));
  const ordered = [...folders].sort((a, b) => collator.compare(a.name, b.name) || (a.id < b.id ? -1 : 1));
  const out: Section<C>[] = ordered
    .map((f) => ({ folder: f, chats: sorted.filter((c) => c.folder === f.id), collapsed: !q && collapsed.includes(f.id) }))
    .filter((s) => !q || s.chats.length);
  out.push({ folder: null, chats: sorted.filter((c) => !c.folder || !known.has(c.folder)), collapsed: false });
  return out;
}

/** "Projects" or "Projects (2)" when another folder already has that name. */
export function uniqueName(name: string, taken: string[], max = 60): string {
  const base = name.split(/\s+/).filter(Boolean).join(' ').slice(0, max);
  const lower = new Set(taken.map((t) => t.toLowerCase()));
  if (!lower.has(base.toLowerCase())) return base;
  for (let i = 2; ; i++) {
    const n = `${base} (${i})`;
    if (!lower.has(n.toLowerCase())) return n;
  }
}

export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
