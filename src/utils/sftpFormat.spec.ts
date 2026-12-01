import { afterEach, describe, expect, it } from "vitest";
import type { SftpEntry } from "@/api/completion";
import {
  formatModifiedAt,
  loadSftpBookmarks,
  removeSftpBookmark,
  sortSftpEntries,
  toggleSftpBookmark,
} from "./sftpFormat";

function makeEntry(overrides: Partial<SftpEntry>): SftpEntry {
  return {
    name: "file.txt",
    fullPath: "/file.txt",
    kind: "file",
    isDir: false,
    size: 100,
    permissions: 0o644,
    modifiedAt: 1700000000,
    ...overrides,
  };
}

describe("sftpFormat sorting, timestamps, and bookmarks", () => {
  afterEach(() => {
    globalThis.localStorage?.clear();
  });

  it("sorts directories first and applies natural numeric name sort", () => {
    const entries = [
      makeEntry({ name: "log10.txt", fullPath: "/log10.txt" }),
      makeEntry({ name: "log2.txt", fullPath: "/log2.txt" }),
      makeEntry({ name: "etc", fullPath: "/etc", kind: "dir", isDir: true, size: 4096 }),
      makeEntry({ name: "app", fullPath: "/app", kind: "dir", isDir: true, size: 4096 }),
    ];

    const asc = sortSftpEntries(entries, "name", "ascending");
    expect(asc.map((e) => e.name)).toEqual(["app", "etc", "log2.txt", "log10.txt"]);

    const desc = sortSftpEntries(entries, "name", "descending");
    expect(desc.map((e) => e.name)).toEqual(["etc", "app", "log10.txt", "log2.txt"]);
  });

  it("sorts by raw numeric size and modifiedAt timestamp accurately", () => {
    const entries = [
      makeEntry({ name: "small.log", size: 512, modifiedAt: 1700000300 }),
      makeEntry({ name: "huge.tar", size: 50_000_000, modifiedAt: 1700000100 }),
      makeEntry({ name: "mid.bin", size: 4096, modifiedAt: 1700000200 }),
    ];

    expect(sortSftpEntries(entries, "size", "descending").map((e) => e.name)).toEqual([
      "huge.tar",
      "mid.bin",
      "small.log",
    ]);
    expect(sortSftpEntries(entries, "modifiedAt", "descending").map((e) => e.name)).toEqual([
      "small.log",
      "mid.bin",
      "huge.tar",
    ]);
  });

  it("formats Unix timestamps concisely for current year vs past years", () => {
    const now = new Date(2026, 11, 1, 12, 0, 0).getTime();
    const sameYear = Math.floor(new Date(2026, 4, 9, 8, 5, 0).getTime() / 1000);
    const prevYear = Math.floor(new Date(2024, 0, 15, 9, 30, 0).getTime() / 1000);

    expect(formatModifiedAt(sameYear, now)).toBe("05-09 08:05");
    expect(formatModifiedAt(prevYear, now)).toBe("2024-01-15");
    expect(formatModifiedAt(null, now)).toBe("—");
  });

  it("persists and toggles per-host directory bookmarks cleanly", () => {
    const mem = new Map<string, string>();
    Object.defineProperty(globalThis, "localStorage", {
      value: {
        getItem: (k: string) => mem.get(k) ?? null,
        setItem: (k: string, v: string) => mem.set(k, v),
        clear: () => mem.clear(),
      },
      configurable: true,
    });

    expect(loadSftpBookmarks("host-1")).toEqual([]);
    expect(toggleSftpBookmark("host-1", "/etc/nginx/")).toEqual(["/etc/nginx"]);
    expect(toggleSftpBookmark("host-1", "/var/log")).toEqual(["/var/log", "/etc/nginx"]);
    expect(loadSftpBookmarks("host-1")).toEqual(["/var/log", "/etc/nginx"]);
    expect(loadSftpBookmarks("host-2")).toEqual([]);

    expect(toggleSftpBookmark("host-1", "/etc/nginx")).toEqual(["/var/log"]);
    expect(removeSftpBookmark("host-1", "/var/log")).toEqual([]);
  });
});
