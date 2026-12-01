import { Channel, invoke } from "@tauri-apps/api/core";
import type { SftpEntry } from "./completion";

export type ConflictPolicy = "fail_if_exists" | "overwrite" | "rename";

export interface ListDirResult {
  dirPath: string;
  entries: SftpEntry[];
  truncated: boolean;
  totalSeen: number;
}

export interface TransferProgress {
  transferId: string;
  transferredBytes: number;
  totalBytes: number;
  resumedFromBytes?: number;
  filesDone?: number;
  filesTotal?: number;
  currentFile?: string;
}

export interface RemoteTextFile {
  remotePath: string;
  content: string;
  sizeBytes: number;
  permissions: number | null;
  modifiedAt: number | null;
}

export interface UploadOutcome {
  remotePath: string;
  bytesWritten: number;
  atomicReplaced: boolean;
  resumedFromBytes?: number;
}

export interface DownloadOutcome {
  localPath: string;
  bytesWritten: number;
  resumedFromBytes?: number;
}

export async function sftpHomeDir(sessionId: string): Promise<string> {
  return invoke<string>("sftp_home_dir", { sessionId });
}

export async function sftpListDir(
  sessionId: string,
  dirPath: string,
  maxEntries = 1000,
  bypassCache = true,
): Promise<ListDirResult> {
  return invoke<ListDirResult>("sftp_list_dir", {
    sessionId,
    dirPath,
    maxEntries,
    bypassCache,
  });
}

export async function sftpMkdir(
  sessionId: string,
  path: string,
): Promise<void> {
  await invoke("sftp_mkdir", { sessionId, path });
}

export async function sftpRename(
  sessionId: string,
  oldPath: string,
  newPath: string,
): Promise<void> {
  await invoke("sftp_rename", { sessionId, oldPath, newPath });
}

export async function sftpChmod(
  sessionId: string,
  path: string,
  mode: number,
): Promise<void> {
  await invoke("sftp_chmod", { sessionId, path, mode });
}

export async function sftpDelete(
  sessionId: string,
  path: string,
  isDir: boolean,
): Promise<void> {
  await invoke("sftp_delete", { sessionId, path, isDir });
}

export async function sftpUpload(
  sessionId: string,
  localPath: string,
  remotePath: string,
  isDir: boolean,
  conflictPolicy: ConflictPolicy,
  transferId: string,
  onProgress: (ev: TransferProgress) => void,
  resume = true,
): Promise<UploadOutcome> {
  const channel = new Channel<TransferProgress>();
  channel.onmessage = onProgress;
  return invoke<UploadOutcome>("sftp_upload", {
    sessionId,
    localPath,
    remotePath,
    isDir,
    conflictPolicy,
    transferId,
    resume,
    onProgress: channel,
  });
}

export async function sftpDownload(
  sessionId: string,
  remotePath: string,
  localPath: string,
  transferId: string,
  onProgress: (ev: TransferProgress) => void,
  isDir = false,
  resume = true,
): Promise<DownloadOutcome> {
  const channel = new Channel<TransferProgress>();
  channel.onmessage = onProgress;
  return invoke<DownloadOutcome>("sftp_download", {
    sessionId,
    remotePath,
    localPath,
    isDir,
    transferId,
    resume,
    onProgress: channel,
  });
}

export async function sftpStatLocalIsDir(localPath: string): Promise<boolean> {
  return invoke<boolean>("sftp_stat_local_is_dir", { localPath });
}

export async function sftpPauseTransfer(transferId: string): Promise<void> {
  await invoke("sftp_pause_transfer", { transferId });
}

export async function sftpCancelTransfer(transferId: string): Promise<void> {
  await invoke("sftp_cancel_transfer", { transferId });
}

export async function sftpDiscardPartial(
  sessionId: string,
  direction: "upload" | "download",
  remotePath: string,
  localPath: string,
): Promise<number> {
  return invoke<number>("sftp_discard_partial", {
    sessionId,
    direction,
    remotePath,
    localPath,
  });
}

export async function sftpReadTextFile(
  sessionId: string,
  remotePath: string,
): Promise<RemoteTextFile> {
  return invoke<RemoteTextFile>("sftp_read_text_file", {
    sessionId,
    remotePath,
  });
}

export async function sftpWriteTextFile(
  sessionId: string,
  remotePath: string,
  content: string,
): Promise<UploadOutcome> {
  return invoke<UploadOutcome>("sftp_write_text_file", {
    sessionId,
    remotePath,
    content,
  });
}
