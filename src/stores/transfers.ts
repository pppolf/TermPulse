import { ref } from "vue";
import { defineStore } from "pinia";
import {
  sftpCancelTransfer,
  sftpDownload,
  sftpUpload,
  type ConflictPolicy,
} from "@/api/sftp";
import { formatIpcError } from "@/api/session";
import type { ErrorPayload } from "@/types/session";

export type TransferStatus =
  | "running"
  | "completed"
  | "cancelled"
  | "failed"
  | "conflict";

export interface TransferItem {
  transferId: string;
  tabId: string;
  sessionId: string;
  direction: "upload" | "download";
  localPath: string;
  remotePath: string;
  isDir: boolean;
  fileName: string;
  transferredBytes: number;
  totalBytes: number;
  filesDone?: number;
  filesTotal?: number;
  currentFile?: string;
  startedAt: number;
  speedBps: number;
  status: TransferStatus;
  error: string | null;
  atomicReplaced?: boolean;
}

export interface PendingConflict {
  transferId: string;
  remotePath: string;
  reason: "target_exists" | "atomic_unsupported";
}

let transferCounter = 0;

function extractBaseName(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export const useTransfersStore = defineStore("transfers", () => {
  const items = ref<TransferItem[]>([]);
  const pendingConflict = ref<PendingConflict | null>(null);

  async function startUpload(params: {
    tabId: string;
    sessionId: string;
    localPath: string;
    remotePath: string;
    isDir: boolean;
    conflictPolicy?: ConflictPolicy;
    existingTransferId?: string;
    onComplete?: () => void;
  }) {
    const policy: ConflictPolicy = params.conflictPolicy ?? "fail_if_exists";
    let item: TransferItem;

    if (params.existingTransferId) {
      const found = items.value.find(
        (i) => i.transferId === params.existingTransferId,
      );
      if (!found) {
        return;
      }
      found.status = "running";
      found.error = null;
      found.transferredBytes = 0;
      found.totalBytes = 0;
      found.filesDone = undefined;
      found.filesTotal = undefined;
      found.currentFile = undefined;
      found.startedAt = Date.now();
      found.speedBps = 0;
      item = found;
    } else {
      transferCounter += 1;
      item = {
        transferId: `tx-${Date.now()}-${transferCounter}`,
        tabId: params.tabId,
        sessionId: params.sessionId,
        direction: "upload",
        localPath: params.localPath,
        remotePath: params.remotePath,
        isDir: params.isDir,
        fileName: extractBaseName(params.localPath),
        transferredBytes: 0,
        totalBytes: 0,
        startedAt: Date.now(),
        speedBps: 0,
        status: "running",
        error: null,
      };
      items.value.unshift(item);
    }

    try {
      const outcome = await sftpUpload(
        item.sessionId,
        item.localPath,
        item.remotePath,
        item.isDir,
        policy,
        item.transferId,
        (prog) => {
          item.transferredBytes = prog.transferredBytes;
          item.totalBytes = prog.totalBytes;
          item.filesDone = prog.filesDone;
          item.filesTotal = prog.filesTotal;
          item.currentFile = prog.currentFile;
          const elapsedSec = Math.max(0.05, (Date.now() - item.startedAt) / 1000);
          item.speedBps = Math.round(prog.transferredBytes / elapsedSec);
        },
      );
      item.remotePath = outcome.remotePath;
      item.transferredBytes = outcome.bytesWritten;
      if (item.totalBytes === 0) {
        item.totalBytes = outcome.bytesWritten;
      }
      const totalElapsed = Math.max(0.05, (Date.now() - item.startedAt) / 1000);
      item.speedBps = Math.round(outcome.bytesWritten / totalElapsed);
      item.atomicReplaced = outcome.atomicReplaced;
      item.status = "completed";
      params.onComplete?.();
    } catch (err) {
      const payload = err as Partial<ErrorPayload> | undefined;
      if (payload?.code === "SFTP_TARGET_EXISTS") {
        item.status = "conflict";
        item.error = "远端已存在同名文件";
        pendingConflict.value = {
          transferId: item.transferId,
          remotePath: item.remotePath,
          reason: "target_exists",
        };
      } else if (payload?.code === "SFTP_ATOMIC_REPLACE_UNSUPPORTED") {
        item.status = "conflict";
        item.error = "服务端不支持原子替换，请选择另存为新文件名";
        pendingConflict.value = {
          transferId: item.transferId,
          remotePath: item.remotePath,
          reason: "atomic_unsupported",
        };
      } else if (payload?.code === "TRANSFER_CANCELLED") {
        item.status = "cancelled";
        item.error = "已取消（目标原文件保持完好）";
      } else {
        item.status = "failed";
        item.error = formatIpcError(err);
      }
    }
  }

  async function startDownload(params: {
    tabId: string;
    sessionId: string;
    remotePath: string;
    localPath: string;
    isDir?: boolean;
    existingTransferId?: string;
  }) {
    let item: TransferItem;

    if (params.existingTransferId) {
      const found = items.value.find(
        (i) => i.transferId === params.existingTransferId,
      );
      if (!found) {
        return;
      }
      found.status = "running";
      found.error = null;
      found.transferredBytes = 0;
      found.totalBytes = 0;
      found.filesDone = undefined;
      found.filesTotal = undefined;
      found.currentFile = undefined;
      found.startedAt = Date.now();
      found.speedBps = 0;
      item = found;
    } else {
      transferCounter += 1;
      item = {
        transferId: `tx-${Date.now()}-${transferCounter}`,
        tabId: params.tabId,
        sessionId: params.sessionId,
        direction: "download",
        localPath: params.localPath,
        remotePath: params.remotePath,
        isDir: Boolean(params.isDir),
        fileName: extractBaseName(params.remotePath),
        transferredBytes: 0,
        totalBytes: 0,
        startedAt: Date.now(),
        speedBps: 0,
        status: "running",
        error: null,
      };
      items.value.unshift(item);
    }

    try {
      const outcome = await sftpDownload(
        item.sessionId,
        item.remotePath,
        item.localPath,
        item.transferId,
        (prog) => {
          item.transferredBytes = prog.transferredBytes;
          item.totalBytes = prog.totalBytes;
          item.filesDone = prog.filesDone;
          item.filesTotal = prog.filesTotal;
          item.currentFile = prog.currentFile;
          const elapsedSec = Math.max(0.05, (Date.now() - item.startedAt) / 1000);
          item.speedBps = Math.round(prog.transferredBytes / elapsedSec);
        },
        item.isDir,
      );
      item.transferredBytes = outcome.bytesWritten;
      if (item.totalBytes === 0) {
        item.totalBytes = outcome.bytesWritten;
      }
      const totalElapsed = Math.max(0.05, (Date.now() - item.startedAt) / 1000);
      item.speedBps = Math.round(outcome.bytesWritten / totalElapsed);
      item.status = "completed";
    } catch (err) {
      const payload = err as Partial<ErrorPayload> | undefined;
      if (payload?.code === "TRANSFER_CANCELLED") {
        item.status = "cancelled";
        item.error = "已取消下载";
      } else {
        item.status = "failed";
        item.error = formatIpcError(err);
      }
    }
  }

  async function resolveConflict(
    action: "overwrite" | "rename" | "cancel",
    onComplete?: () => void,
  ) {
    const conflict = pendingConflict.value;
    pendingConflict.value = null;
    if (!conflict) {
      return;
    }
    const item = items.value.find((i) => i.transferId === conflict.transferId);
    if (!item) {
      return;
    }
    if (action === "cancel") {
      item.status = "cancelled";
      item.error = "用户取消覆盖";
      return;
    }
    await startUpload({
      tabId: item.tabId,
      sessionId: item.sessionId,
      localPath: item.localPath,
      remotePath: item.remotePath,
      isDir: item.isDir,
      conflictPolicy: action,
      existingTransferId: item.transferId,
      onComplete,
    });
  }

  async function cancel(transferId: string) {
    await sftpCancelTransfer(transferId);
  }

  async function retry(transferId: string, onComplete?: () => void) {
    const item = items.value.find((i) => i.transferId === transferId);
    if (!item) {
      return;
    }
    if (item.direction === "upload") {
      await startUpload({
        tabId: item.tabId,
        sessionId: item.sessionId,
        localPath: item.localPath,
        remotePath: item.remotePath,
        isDir: item.isDir,
        conflictPolicy: "fail_if_exists",
        existingTransferId: item.transferId,
        onComplete,
      });
    } else {
      await startDownload({
        tabId: item.tabId,
        sessionId: item.sessionId,
        remotePath: item.remotePath,
        localPath: item.localPath,
        isDir: item.isDir,
        existingTransferId: item.transferId,
      });
    }
  }

  function clearFinished() {
    items.value = items.value.filter((i) => i.status === "running");
  }

  return {
    items,
    pendingConflict,
    startUpload,
    startDownload,
    resolveConflict,
    cancel,
    retry,
    clearFinished,
  };
});
