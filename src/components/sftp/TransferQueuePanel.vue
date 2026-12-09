<script setup lang="ts">
import { computed } from "vue";
import {
  ArrowDown,
  ArrowDownUp,
  ArrowUp,
  Ban,
  BrushCleaning,
  ChevronRight,
  CircleCheck,
  CircleX,
  LoaderCircle,
  Pause,
  Play,
  RotateCw,
  X,
} from "@lucide/vue";
import { useI18n } from "@/i18n";
import type { TransferItem } from "@/stores/transfers";
import { formatBytes, formatSpeed, transferPercent } from "@/utils/sftpFormat";

const { t } = useI18n();

const props = defineProps<{
  transfers: TransferItem[];
  expanded: boolean;
}>();

const emit = defineEmits<{
  "update:expanded": [value: boolean];
  clearFinished: [];
  pause: [transferId: string];
  cancel: [transferId: string];
  retry: [transferId: string];
}>();

const runningCount = computed(
  () => props.transfers.filter((item) => item.status === "running").length,
);

const pausedCount = computed(
  () => props.transfers.filter((item) => item.status === "paused").length,
);
</script>

<template>
  <div v-if="props.transfers.length > 0" class="transfer-drawer" :aria-label="t('transfers.drawerAria')">
    <div class="transfer-head">
      <button
        type="button"
        class="tx-toggle"
        :aria-expanded="props.expanded"
        @click="emit('update:expanded', !props.expanded)"
      >
        <ChevronRight class="tx-chevron" aria-hidden="true" />
        <ArrowDownUp class="tx-head-icon" aria-hidden="true" />
        <strong>{{ t("transfers.title") }}</strong>
        <span class="badge badge-pill" :class="{ 'badge-accent': runningCount > 0, 'badge-warn': runningCount === 0 && pausedCount > 0 }">
          <template v-if="runningCount > 0">
            {{ t("transfers.runningBadge", { running: runningCount, total: props.transfers.length }) }}
          </template>
          <template v-else-if="pausedCount > 0">
            {{ t("transfers.pausedBadge", { paused: pausedCount, total: props.transfers.length }) }}
          </template>
          <template v-else>
            {{ t("transfers.totalBadge", { total: props.transfers.length }) }}
          </template>
        </span>
      </button>
      <button type="button" class="btn btn-ghost btn-sm" @click="emit('clearFinished')">
        <BrushCleaning />
        {{ t("transfers.clearFinished") }}
      </button>
    </div>

    <ul v-show="props.expanded" class="transfer-list">
      <li v-for="tx in props.transfers" :key="tx.transferId" class="tx-item" :data-status="tx.status">
        <span class="tx-dir" :data-dir="tx.direction" aria-hidden="true">
          <ArrowUp v-if="tx.direction === 'upload'" />
          <ArrowDown v-else />
        </span>

        <div class="tx-main">
          <div class="tx-line">
            <strong class="tx-name" :title="tx.remotePath">{{ tx.fileName }}</strong>
            <span class="tx-kind">
              {{
                tx.direction === "upload"
                  ? tx.isDir
                    ? t("transfers.kindUploadDir")
                    : t("transfers.kindUpload")
                  : tx.isDir
                    ? t("transfers.kindDownloadDir")
                    : t("transfers.kindDownload")
              }}
            </span>
            <span
              v-if="tx.resumedFromBytes && tx.resumedFromBytes > 0"
              class="badge badge-accent tx-resume-badge"
              :title="t('transfers.resumeTitle', { offset: formatBytes(tx.resumedFromBytes) })"
            >
              {{ t("transfers.resumeBadge") }}
            </span>
            <span
              v-if="tx.filesTotal !== undefined"
              class="tx-files-meta"
              :title="tx.currentFile"
            >
              {{ t("transfers.filesCount", { done: tx.filesDone ?? 0, total: tx.filesTotal }) }}<template v-if="tx.currentFile && tx.status === 'running'"> · {{ tx.currentFile }}</template>
            </span>
            <span class="tx-stat" :data-status="tx.status">
              <template v-if="tx.status === 'running'">
                {{ formatBytes(tx.transferredBytes) }} / {{ formatBytes(tx.totalBytes) }}
                <span v-if="tx.speedBps > 0" class="tx-speed">
                  · {{ formatSpeed(tx.speedBps) }}
                </span>
              </template>
              <template v-else-if="tx.status === 'paused'">
                {{ t("transfers.pausedAt", { done: formatBytes(tx.transferredBytes), total: formatBytes(tx.totalBytes) }) }}
              </template>
              <template v-else-if="tx.status === 'completed'">
                {{ formatBytes(tx.transferredBytes) }}
                <span v-if="tx.speedBps > 0" class="tx-speed">
                  ({{ formatSpeed(tx.speedBps) }})
                </span>
              </template>
              <template v-else>
                <span class="tx-error" :title="tx.error || tx.status">{{ tx.error || tx.status }}</span>
              </template>
            </span>
          </div>

          <div
            class="meter tx-meter"
            role="progressbar"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="transferPercent(tx)"
            :data-status="tx.status"
            :aria-label="t('transfers.progressAria', { name: tx.fileName })"
            :style="{ '--value': `${transferPercent(tx)}%` }"
          />
        </div>

        <div class="tx-ops">
          <span v-if="tx.status === 'running'" class="badge badge-accent tx-badge">
            <LoaderCircle class="spin" aria-hidden="true" />
            {{ transferPercent(tx) }}%
          </span>
          <span v-else-if="tx.status === 'paused'" class="badge badge-warn tx-badge">
            <Pause aria-hidden="true" />
            {{ t("transfers.statusPaused", { percent: transferPercent(tx) }) }}
          </span>
          <span v-else-if="tx.status === 'completed'" class="badge badge-success tx-badge">
            <CircleCheck aria-hidden="true" />
            {{ t("transfers.statusCompleted") }}
          </span>
          <span v-else-if="tx.status === 'cancelled'" class="badge badge-warn tx-badge">
            <Ban aria-hidden="true" />
            {{ t("transfers.statusCancelled") }}
          </span>
          <span v-else class="badge badge-danger tx-badge">
            <CircleX aria-hidden="true" />
            {{ tx.status === "conflict" ? t("transfers.statusConflict") : t("transfers.statusFailed") }}
          </span>

          <div class="tx-op-btns">
            <button
              v-if="tx.status === 'running' && !tx.isDir"
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              :title="t('transfers.pauseTitle')"
              :aria-label="t('transfers.pauseAria')"
              @click="emit('pause', tx.transferId)"
            >
              <Pause />
            </button>
            <button
              v-if="tx.status === 'paused'"
              type="button"
              class="btn btn-primary btn-icon btn-sm"
              :title="t('transfers.resumeBtnTitle')"
              :aria-label="t('transfers.resumeBtnTitle')"
              @click="emit('retry', tx.transferId)"
            >
              <Play />
            </button>
            <button
              v-if="tx.status === 'running' || tx.status === 'paused' || (tx.status === 'failed' && !tx.isDir && tx.transferredBytes > 0)"
              type="button"
              class="btn btn-danger-ghost btn-icon btn-sm"
              :title="tx.status === 'running' ? t('transfers.cancelRunningTitle') : t('transfers.cancelPausedTitle')"
              :aria-label="tx.status === 'running' ? t('transfers.cancelRunningAria') : t('transfers.cancelPausedAria')"
              @click="emit('cancel', tx.transferId)"
            >
              <X />
            </button>
            <button
              v-if="tx.status === 'failed' || tx.status === 'cancelled'"
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              :title="tx.status === 'failed' && !tx.isDir && tx.transferredBytes > 0 ? t('transfers.retryResumeTitle') : t('common.retry')"
              :aria-label="tx.status === 'failed' && !tx.isDir && tx.transferredBytes > 0 ? t('transfers.retryResumeTitle') : t('common.retry')"
              @click="emit('retry', tx.transferId)"
            >
              <Play v-if="tx.status === 'failed' && !tx.isDir && tx.transferredBytes > 0" />
              <RotateCw v-else />
            </button>
          </div>
        </div>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.transfer-drawer {
  flex: none;
  display: flex;
  flex-direction: column;
  max-height: 184px;
  border-top: 1px solid var(--border-color);
  background: color-mix(in srgb, var(--bg-elevated) 40%, var(--bg-surface));
}

.transfer-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: 34px;
  padding: 4px 8px 4px 6px;
  flex: none;
}

.tx-toggle {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: var(--control-h-sm);
  padding: 0 8px 0 4px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  font-size: var(--fs-sm);
  cursor: pointer;
  transition: background-color var(--dur-fast) var(--ease-out);
}

.tx-toggle:hover {
  background: var(--bg-hover);
}

.tx-toggle strong {
  font-weight: 600;
}

.tx-chevron {
  width: 14px;
  height: 14px;
  color: var(--text-faint);
  transition: transform var(--dur) var(--ease-out);
}

.tx-toggle[aria-expanded="true"] .tx-chevron {
  transform: rotate(90deg);
}

.tx-head-icon {
  width: 14px;
  height: 14px;
  color: var(--text-muted);
}

.transfer-list {
  margin: 0;
  padding: 0 8px 8px;
  list-style: none;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
}

.tx-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 6px;
  border-top: 1px solid var(--border-subtle);
  border-radius: var(--radius-sm);
}

.tx-item:first-child {
  border-top: 0;
}

.tx-item:hover {
  background: var(--bg-hover);
}

.tx-dir {
  display: grid;
  place-items: center;
  flex: none;
  width: 24px;
  height: 24px;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent);
}

.tx-dir[data-dir="download"] {
  background: var(--success-bg);
  color: var(--success);
}

.tx-dir > svg {
  width: 14px;
  height: 14px;
}

.tx-main {
  flex: 1 1 auto;
  min-inline-size: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.tx-line {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-inline-size: 0;
  font-size: var(--fs-sm);
}

.tx-name {
  min-inline-size: 0;
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 500;
}

.tx-kind {
  flex: none;
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

.tx-resume-badge {
  flex: none;
  height: 16px;
  padding: 0 5px;
  font-size: var(--fs-2xs);
}

.tx-files-meta {
  flex: 1 1 auto;
  min-inline-size: 0;
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tx-stat {
  margin-inline-start: auto;
  flex: none;
  max-width: 50%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
}

.tx-error {
  font-family: var(--font-sans);
  color: var(--danger);
}

.tx-stat[data-status="cancelled"] .tx-error,
.tx-stat[data-status="paused"] {
  color: var(--warn);
}

.tx-speed {
  color: var(--accent);
}

.tx-meter {
  height: 3px;
}

.tx-meter[data-status="completed"] {
  --meter-color: var(--success);
}

.tx-meter[data-status="failed"],
.tx-meter[data-status="conflict"] {
  --meter-color: var(--danger-solid);
}

.tx-meter[data-status="cancelled"],
.tx-meter[data-status="paused"] {
  --meter-color: var(--warn);
}

.tx-ops {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}

.tx-op-btns {
  display: flex;
  align-items: center;
  gap: 4px;
}

.tx-op-btns:empty {
  display: none;
}

.tx-badge {
  font-variant-numeric: tabular-nums;
}

/* ---------- Phones: stack name / status / actions instead of squeezing one row ---------- */
@media (max-width: 768px), (pointer: coarse) and (max-height: 540px) {
  .transfer-drawer {
    max-height: min(36dvh, 300px);
  }

  .transfer-head {
    flex-wrap: wrap;
    row-gap: 2px;
  }

  .tx-toggle {
    min-width: 0;
    height: var(--control-h-sm);
  }

  .transfer-list {
    padding: 0 6px 8px;
    overscroll-behavior: contain;
  }

  .tx-item {
    align-items: flex-start;
    gap: 10px;
    padding: 8px 4px;
  }

  .tx-dir {
    margin-top: 1px;
  }

  .tx-line {
    flex-wrap: wrap;
    row-gap: 2px;
  }

  .tx-name {
    flex: 1 1 100%;
    max-width: none;
    white-space: normal;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .tx-files-meta {
    flex: 1 1 100%;
  }

  .tx-stat {
    flex: 1 1 auto;
    min-width: 0;
    max-width: none;
    margin-inline-start: 0;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  /* Status badge always on top, action buttons side-by-side right-aligned beneath it */
  .tx-ops {
    flex-direction: column;
    align-items: flex-end;
    justify-content: flex-start;
    gap: 4px;
    max-width: 112px;
  }

  .tx-ops .tx-badge {
    max-width: 100%;
    white-space: nowrap;
  }
}
</style>
