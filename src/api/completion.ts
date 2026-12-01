import { invoke } from "@tauri-apps/api/core";
import type { HistoryCandidateDto } from "@/completion/merger";
import type { HistoryEntry, Snippet } from "@/types/host";

export type SftpEntryKind = "file" | "dir" | "symlink" | "other";

export interface SftpEntry {
  name: string;
  fullPath: string;
  kind: SftpEntryKind;
  isDir: boolean;
  size: number | null;
  permissions: number | null;
  modifiedAt: number | null;
  linkTarget?: string | null;
}

export interface RemotePathListResponse {
  sessionId: string;
  requestSeq: number;
  dirPath: string;
  entries: SftpEntry[];
  truncated: boolean;
  totalSeen: number;
}

export async function completionListPath(
  sessionId: string,
  requestSeq: number,
  dirPath: string,
  maxEntries = 200,
  bypassCache = false,
): Promise<RemotePathListResponse> {
  return invoke<RemotePathListResponse>("completion_list_path", {
    sessionId,
    requestSeq,
    dirPath,
    maxEntries,
    bypassCache,
  });
}

export async function completionQueryHistory(
  query: string,
  hostId: string | null,
  username: string | null,
  limit = 10,
): Promise<HistoryCandidateDto[]> {
  return invoke<HistoryCandidateDto[]>("completion_query_history", {
    query,
    hostId,
    username,
    limit,
  });
}

export async function completionRecordHistory(
  hostId: string,
  username: string,
  command: string,
): Promise<boolean> {
  return invoke<boolean>("completion_record_history", {
    hostId,
    username,
    command,
  });
}

export async function completionListHistory(
  hostId?: string | null,
  limit = 200,
): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("completion_list_history", {
    hostId: hostId ?? null,
    limit,
  });
}

export async function completionDeleteHistory(id: string): Promise<void> {
  await invoke("completion_delete_history", { id });
}

export async function completionClearHistory(
  hostId?: string | null,
): Promise<void> {
  await invoke("completion_clear_history", { hostId: hostId ?? null });
}

export async function snippetList(): Promise<Snippet[]> {
  return invoke<Snippet[]>("snippet_list");
}

export async function snippetUpsert(request: {
  id?: string | null;
  title: string;
  command: string;
  scopeType: "global" | "group" | "host";
  scopeId?: string | null;
  tags?: string[];
}): Promise<Snippet> {
  return invoke<Snippet>("snippet_upsert", {
    id: request.id ?? null,
    title: request.title,
    command: request.command,
    scopeType: request.scopeType,
    scopeId: request.scopeId ?? null,
    tags: request.tags ?? [],
  });
}

export async function snippetDelete(id: string): Promise<void> {
  await invoke("snippet_delete", { id });
}
