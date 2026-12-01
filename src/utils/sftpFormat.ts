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
