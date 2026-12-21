export interface RecentFileEntry {
  path: string;
  name: string;
  kind: "data" | "project";
  openedAt: number;
}

const KEY = "plotway_recent_files_v1";
const MAX_ITEMS = 5;

export function loadRecentFiles(): RecentFileEntry[] {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((x) => x && typeof x.path === "string" && typeof x.name === "string")
      .slice(0, MAX_ITEMS);
  } catch {
    return [];
  }
}

export function pushRecentFile(path: string, kind: "data" | "project"): RecentFileEntry[] {
  const name = path.split(/[\\/]/).pop() || path;
  const next: RecentFileEntry[] = [
    { path, name, kind, openedAt: Date.now() },
    ...loadRecentFiles().filter((r) => r.path !== path),
  ].slice(0, MAX_ITEMS);
  try {
    localStorage.setItem(KEY, JSON.stringify(next));
  } catch {
    // Ignore storage quota errors
  }
  return next;
}

export function clearRecentFiles(): RecentFileEntry[] {
  try {
    localStorage.removeItem(KEY);
  } catch {
    // Ignore
  }
  return [];
}
