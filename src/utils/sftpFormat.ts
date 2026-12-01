import type { Component } from "vue";
import {
  File as FileIcon,
  FileArchive,
  FileBraces,
  FileCode,
  FileCog,
  FileImage,
  FileKey,
  FileSymlink,
  FileTerminal,
  FileText,
  Folder,
  FolderSymlink,
} from "@lucide/vue";
import type { SftpEntry } from "@/api/completion";
import type { TransferItem } from "@/stores/transfers";

export function joinPosix(dir: string, name: string): string {
  return dir === "/" ? `/${name}` : `${dir.replace(/\/+$/, "")}/${name}`;
}

export function splitFileExtension(name: string): { stem: string; ext: string } {
  const dot = name.lastIndexOf(".");
  if (dot <= 0 || dot >= name.length - 1 || name.length - dot > 8) {
    return { stem: name, ext: "" };
  }
  return { stem: name.slice(0, dot), ext: name.slice(dot) };
}

export function formatBytes(bytes: number | null): string {
  if (bytes === null) {
    return "—";
  }
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatSpeed(bps: number): string {
  if (bps <= 0) {
    return "";
  }
  return `${formatBytes(bps)}/s`;
}

export function transferPercent(tx: TransferItem): number {
  if (tx.status === "completed") {
    return 100;
  }
  if (tx.totalBytes > 0) {
    return Math.min(100, Math.round((tx.transferredBytes / tx.totalBytes) * 100));
  }
  if (tx.filesTotal && tx.filesTotal > 0 && tx.filesDone !== undefined) {
    return Math.min(100, Math.round((tx.filesDone / tx.filesTotal) * 100));
  }
  return 0;
}

export function formatMode(perms: number | null): string {
  if (perms === null) {
    return "—";
  }
  return (perms & 0o777).toString(8).padStart(3, "0");
}

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

/**
 * Formats a POSIX mtime (Unix seconds) concisely for the SFTP file table:
 * `MM-DD HH:mm` within the current year, `YYYY-MM-DD` for earlier years.
 */
export function formatModifiedAt(
  epochSecs: number | null,
  nowMs: number = Date.now(),
): string {
  if (epochSecs === null || !Number.isFinite(epochSecs) || epochSecs <= 0) {
    return "—";
  }
  const d = new Date(epochSecs * 1000);
  if (Number.isNaN(d.getTime())) {
    return "—";
  }
  const nowYear = new Date(nowMs).getFullYear();
  if (d.getFullYear() === nowYear) {
    return `${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
  }
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

export function formatModifiedAtIso(epochSecs: number | null): string | undefined {
  if (epochSecs === null || !Number.isFinite(epochSecs) || epochSecs <= 0) {
    return undefined;
  }
  const d = new Date(epochSecs * 1000);
  return Number.isNaN(d.getTime()) ? undefined : d.toISOString();
}

export type SftpSortKey = "name" | "kind" | "size" | "modifiedAt";
export type SftpSortDirection = "ascending" | "descending";

const nameCollator = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: "base",
});

function kindRank(entry: SftpEntry): number {
  if (entry.kind === "dir") {
    return 0;
  }
  if (entry.kind === "symlink") {
    return entry.isDir ? 1 : 2;
  }
  if (entry.kind === "file") {
    return 3;
  }
  return 4;
}

/**
 * Sorts SFTP entries cleanly using `Intl.Collator` for natural text sorting and
 * raw numeric values for size/timestamp, keeping directories grouped first.
 */
export function sortSftpEntries(
  entries: readonly SftpEntry[],
  sortKey: SftpSortKey,
  direction: SftpSortDirection,
): SftpEntry[] {
  const factor = direction === "ascending" ? 1 : -1;
  return [...entries].sort((a, b) => {
    if (a.isDir !== b.isDir) {
      return a.isDir ? -1 : 1;
    }
    let cmp = 0;
    switch (sortKey) {
      case "name":
        cmp = nameCollator.compare(a.name, b.name);
        break;
      case "kind":
        cmp = kindRank(a) - kindRank(b);
        break;
      case "size":
        cmp = (a.size ?? -1) - (b.size ?? -1);
        break;
      case "modifiedAt":
        cmp = (a.modifiedAt ?? -1) - (b.modifiedAt ?? -1);
        break;
    }
    if (cmp !== 0) {
      return cmp * factor;
    }
    return nameCollator.compare(a.name, b.name);
  });
}

const BOOKMARKS_STORAGE_KEY = "termpulse.sftp.bookmarks.v1";
const MAX_BOOKMARKS_PER_HOST = 20;

function readAllBookmarks(): Record<string, string[]> {
  try {
    const raw = globalThis.localStorage?.getItem(BOOKMARKS_STORAGE_KEY);
    if (!raw) {
      return {};
    }
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object") {
      return {};
    }
    const result: Record<string, string[]> = {};
    for (const [k, v] of Object.entries(parsed as Record<string, unknown>)) {
      if (Array.isArray(v)) {
        result[k] = v.filter((item): item is string => typeof item === "string" && item.startsWith("/"));
      }
    }
    return result;
  } catch {
    return {};
  }
}

function writeAllBookmarks(map: Record<string, string[]>) {
  try {
    globalThis.localStorage?.setItem(BOOKMARKS_STORAGE_KEY, JSON.stringify(map));
  } catch {
    // ignore storage quota errors
  }
}

export function normalizeBookmarkPath(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed || trimmed === "/") {
    return "/";
  }
  const normalized = trimmed.replace(/\/+/g, "/").replace(/\/+$/, "");
  return normalized.startsWith("/") ? normalized : `/${normalized}`;
}

export function loadSftpBookmarks(scopeKey: string): string[] {
  if (!scopeKey.trim()) {
    return [];
  }
  return readAllBookmarks()[scopeKey] ?? [];
}

export function toggleSftpBookmark(scopeKey: string, dirPath: string): string[] {
  if (!scopeKey.trim()) {
    return [];
  }
  const normalized = normalizeBookmarkPath(dirPath);
  const all = readAllBookmarks();
  const current = all[scopeKey] ?? [];
  const exists = current.includes(normalized);
  const next = exists
    ? current.filter((p) => p !== normalized)
    : [normalized, ...current].slice(0, MAX_BOOKMARKS_PER_HOST);
  all[scopeKey] = next;
  writeAllBookmarks(all);
  return next;
}

export function removeSftpBookmark(scopeKey: string, dirPath: string): string[] {
  if (!scopeKey.trim()) {
    return [];
  }
  const normalized = normalizeBookmarkPath(dirPath);
  const all = readAllBookmarks();
  const next = (all[scopeKey] ?? []).filter((p) => p !== normalized);
  all[scopeKey] = next;
  writeAllBookmarks(all);
  return next;
}

const ICON_BY_EXT: Record<string, Component> = {};
for (const ext of ["zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "zst", "jar", "deb", "rpm"]) {
  ICON_BY_EXT[ext] = FileArchive;
}
for (const ext of ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "avif"]) {
  ICON_BY_EXT[ext] = FileImage;
}
for (const ext of [
  "js", "mjs", "cjs", "ts", "jsx", "tsx", "vue", "py", "go", "rs", "java", "kt", "c", "h",
  "cpp", "hpp", "cc", "cs", "rb", "php", "lua", "pl", "swift", "sql", "html", "htm", "css", "scss",
]) {
  ICON_BY_EXT[ext] = FileCode;
}
for (const ext of ["sh", "bash", "zsh", "fish", "ps1", "bat", "cmd"]) {
  ICON_BY_EXT[ext] = FileTerminal;
}
for (const ext of ["json", "jsonc", "json5"]) {
  ICON_BY_EXT[ext] = FileBraces;
}
for (const ext of ["yaml", "yml", "toml", "ini", "conf", "cfg", "env", "xml", "properties", "service"]) {
  ICON_BY_EXT[ext] = FileCog;
}
for (const ext of ["txt", "md", "log", "csv", "tsv", "rst", "out"]) {
  ICON_BY_EXT[ext] = FileText;
}
for (const ext of ["pem", "key", "crt", "cer", "pub", "p12", "pfx"]) {
  ICON_BY_EXT[ext] = FileKey;
}

export function entryIcon(entry: SftpEntry): Component {
  if (entry.isDir) {
    return entry.kind === "symlink" ? FolderSymlink : Folder;
  }
  if (entry.kind === "symlink") {
    return FileSymlink;
  }
  const ext = splitFileExtension(entry.name).ext.slice(1).toLowerCase();
  if (ext && ICON_BY_EXT[ext]) {
    return ICON_BY_EXT[ext];
  }
  if (entry.name.startsWith(".")) {
    return FileCog;
  }
  return FileIcon;
}
