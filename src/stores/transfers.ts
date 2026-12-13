import { ref } from "vue";
import { defineStore } from "pinia";
import {
  sftpCancelTransfer,
  sftpDiscardPartial,
  sftpDownload,
  sftpPauseTransfer,
  sftpUpload,
  type ConflictPolicy,
} from "@/api/sftp";
import { formatIpcError } from "@/api/session";
import { t } from "@/i18n";
import type { ErrorPayload } from "@/types/session";

export type TransferStatus =
  | "running"
  | "paused"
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
  conflictPolicy: ConflictPolicy;
  fileName: string;
  transferredBytes: number;
  totalBytes: number;
  resumedFromBytes?: number;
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
    resume?: boolean;
    onComplete?: () => void;
  }) {
    const policy: ConflictPolicy = params.conflictPolicy ?? "fail_if_exists";
    const enableResume = params.resume ?? !params.isDir;
    let item: TransferItem;

    if (params.existingTransferId) {
      const found = items.value.find(
        (i) => i.transferId === params.existingTransferId,
      );
      if (!found) {
        return;
      }
      const keepProgress = enableResume && (found.status === "paused" || found.status === "failed");
      found.conflictPolicy = policy;
      found.status = "running";
      found.error = null;
      if (!keepProgress) {
        found.transferredBytes = 0;
        found.totalBytes = 0;
        found.resumedFromBytes = undefined;
      }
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
        conflictPolicy: policy,
        fileName: extractBaseName(params.localPath),
        transferredBytes: 0,
        totalBytes: 0,
        startedAt: Date.now(),
        speedBps: 0,
        status: "running",
        error: null,
      };
      items.value.unshift(item);
      item = items.value[0]!;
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
          if (prog.resumedFromBytes !== undefined) {
            item.resumedFromBytes = prog.resumedFromBytes;
          }
          item.filesDone = prog.filesDone;
          item.filesTotal = prog.filesTotal;
          item.currentFile = prog.currentFile;
          const elapsedSec = Math.max(0.05, (Date.now() - item.startedAt) / 1000);
          const sessionDelta = Math.max(
            0,
            prog.transferredBytes - (prog.resumedFromBytes ?? 0),
          );
          item.speedBps = Math.round(sessionDelta / elapsedSec);
        },
        enableResume,
      );
      item.remotePath = outcome.remotePath;
      item.transferredBytes = outcome.bytesWritten;
      if (outcome.resumedFromBytes !== undefined) {
        item.resumedFromBytes = outcome.resumedFromBytes;
      }
      if (item.totalBytes === 0) {
        item.totalBytes = outcome.bytesWritten;
      }
      const totalElapsed = Math.max(0.05, (Date.now() - item.startedAt) / 1000);
      const sessionWritten = Math.max(
        0,
        outcome.bytesWritten - (outcome.resumedFromBytes ?? 0),
      );
      item.speedBps = Math.round(sessionWritten / totalElapsed);
      item.atomicReplaced = outcome.atomicReplaced;
      item.status = "completed";
      params.onComplete?.();
    } catch (err) {
      const payload = err as Partial<ErrorPayload> | undefined;
      if (payload?.code === "SFTP_TARGET_EXISTS") {
        item.status = "conflict";
        item.error = t("transfer.error.targetExists");
        pendingConflict.value = {
          transferId: item.transferId,
          remotePath: item.remotePath,
          reason: "target_exists",
        };
      } else if (payload?.code === "SFTP_ATOMIC_REPLACE_UNSUPPORTED") {
        item.status = "conflict";
        item.error = t("transfer.error.atomicUnsupported");
        pendingConflict.value = {
          transferId: item.transferId,
          remotePath: item.remotePath,
          reason: "atomic_unsupported",
        };
      } else if (payload?.code === "TRANSFER_PAUSED") {
        item.status = "paused";
        item.speedBps = 0;
        item.error = null;
      } else if (payload?.code === "TRANSFER_CANCELLED") {
        item.status = "cancelled";
        item.speedBps = 0;
        item.error = t("transfer.error.uploadCancelled");
      } else {
        item.status = "failed";
        item.speedBps = 0;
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
    resume?: boolean;
  }) {
    const isDir = Boolean(params.isDir);
    const enableResume = params.resume ?? !isDir;
    let item: TransferItem;

    if (params.existingTransferId) {
      const found = items.value.find(
        (i) => i.transferId === params.existingTransferId,
      );
      if (!found) {
        return;
      }
      const keepProgress = enableResume && (found.status === "paused" || found.status === "failed");
      found.status = "running";
      found.error = null;
      if (!keepProgress) {
        found.transferredBytes = 0;
        found.totalBytes = 0;
        found.resumedFromBytes = undefined;
      }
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
        isDir,
        conflictPolicy: "overwrite",
        fileName: extractBaseName(params.remotePath),
        transferredBytes: 0,
        totalBytes: 0,
        startedAt: Date.now(),
        speedBps: 0,
        status: "running",
        error: null,
      };
      items.value.unshift(item);
      item = items.value[0]!;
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
          if (prog.resumedFromBytes !== undefined) {
            item.resumedFromBytes = prog.resumedFromBytes;
          }
          item.filesDone = prog.filesDone;
          item.filesTotal = prog.filesTotal;
          item.currentFile = prog.currentFile;
          const elapsedSec = Math.max(0.05, (Date.now() - item.startedAt) / 1000);
          const sessionDelta = Math.max(
            0,
            prog.transferredBytes - (prog.resumedFromBytes ?? 0),
          );
          item.speedBps = Math.round(sessionDelta / elapsedSec);
        },
        item.isDir,
        enableResume,
      );
      item.transferredBytes = outcome.bytesWritten;
      if (outcome.resumedFromBytes !== undefined) {
        item.resumedFromBytes = outcome.resumedFromBytes;
      }
      if (item.totalBytes === 0) {
        item.totalBytes = outcome.bytesWritten;
      }
      const totalElapsed = Math.max(0.05, (Date.now() - item.startedAt) / 1000);
      const sessionWritten = Math.max(
        0,
        outcome.bytesWritten - (outcome.resumedFromBytes ?? 0),
      );
      item.speedBps = Math.round(sessionWritten / totalElapsed);
      item.status = "completed";
    } catch (err) {
      const payload = err as Partial<ErrorPayload> | undefined;
      if (payload?.code === "TRANSFER_PAUSED") {
        item.status = "paused";
        item.speedBps = 0;
        item.error = null;
      } else if (payload?.code === "TRANSFER_CANCELLED") {
        item.status = "cancelled";
        item.speedBps = 0;
        item.error = t("transfer.error.downloadCancelled");
      } else {
        item.status = "failed";
        item.speedBps = 0;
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
      item.error = t("transfer.error.overwriteCancelled");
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

  async function pause(transferId: string) {
    await sftpPauseTransfer(transferId);
  }

  async function cancel(transferId: string) {
    const item = items.value.find((i) => i.transferId === transferId);
    if (!item) {
      return;
    }
    if (item.status === "running") {
      await sftpCancelTransfer(transferId);
      return;
    }
    if ((item.status === "paused" || item.status === "failed") && !item.isDir) {
      try {
        await sftpDiscardPartial(
          item.sessionId,
          item.direction,
          item.remotePath,
          item.localPath,
        );
      } catch {
        // Best-effort cleanup if session already closed
      }
      item.status = "cancelled";
      item.speedBps = 0;
      item.error = t("transfer.error.cancelledCleaned");
    }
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
        conflictPolicy: item.conflictPolicy,
        existingTransferId: item.transferId,
        resume: !item.isDir,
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
        resume: !item.isDir,
      });
    }
  }

  function clearFinished() {
    items.value = items.value.filter(
      (i) => i.status === "running" || i.status === "paused",
    );
  }

  return {
    items,
    pendingConflict,
    startUpload,
    startDownload,
    resolveConflict,
    pause,
    cancel,
    retry,
    clearFinished,
  };
});
