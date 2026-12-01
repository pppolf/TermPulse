<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  ArrowRight,
  CircleAlert,
  CircleCheck,
  CloudDownload,
  Download,
  LoaderCircle,
  RotateCw,
  X,
} from "@lucide/vue";
import { useUpdaterStore } from "@/stores/updater";

const updater = useUpdaterStore();
const dialogRef = ref<HTMLDialogElement | null>(null);
const busyCloseNotice = ref(false);

const formattedDate = computed(() => {
  if (!updater.releaseDate) {
    return null;
  }
  const parsed = new Date(updater.releaseDate);
  if (Number.isNaN(parsed.getTime())) {
    return updater.releaseDate;
  }
  return parsed.toLocaleDateString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  });
});

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

const progressText = computed(() => {
  if (updater.status === "downloading") {
    if (updater.totalBytes && updater.progressPercent !== null) {
      return `正在下载并校验签名 · ${updater.progressPercent}% (${formatBytes(updater.downloadedBytes)} / ${formatBytes(updater.totalBytes)})`;
    }
    if (updater.downloadedBytes > 0) {
      return `正在下载更新包 · 已接收 ${formatBytes(updater.downloadedBytes)}…`;
    }
    return "正在连接云端更新源…";
  }
  if (updater.status === "installing") {
    return "下载完成，正在校验签名并安装更新…";
  }
  if (updater.status === "ready-to-restart") {
    return "更新已安装完成，正在重启 TermPulse…";
  }
  return "";
});

const statusAnnouncement = computed(() => {
  if (busyCloseNotice.value && updater.isBusy) {
    return "更新正在下载或安装中，请等待完成后再关闭窗口。";
  }
  return progressText.value;
});

watch(
  () => updater.modalOpen,
  async (open) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    busyCloseNotice.value = false;
    if (open) {
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close("");
    }
  },
);

function handleCancel(event: Event) {
  if (updater.isBusy) {
    event.preventDefault();
    busyCloseNotice.value = true;
  }
}

function handleClose() {
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  busyCloseNotice.value = false;
  if (updater.modalOpen) {
    updater.dismissModal();
  }
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-sm update-dialog"
    aria-labelledby="upd-title"
    :closedby="updater.isBusy ? 'none' : 'closerequest'"
    @cancel="handleCancel"
    @close="handleClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true">
        <CloudDownload />
      </div>
      <div class="modal-heading">
        <h1 id="upd-title" class="modal-title">发现新版本</h1>
        <p class="modal-subtitle">
          TermPulse 云端已发布更新，支持签名校验后一键自动安装
        </p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        title="关闭"
        aria-label="关闭"
        :disabled="updater.isBusy"
        @click="updater.dismissModal()"
      >
        <X />
      </button>
    </header>

    <div class="modal-body">
      <div class="ver-row">
        <span class="badge mono">v{{ updater.currentVersion ?? "1.0.0" }}</span>
        <ArrowRight :size="14" class="ver-arrow" aria-hidden="true" />
        <span class="badge badge-accent mono">
          v{{ updater.targetVersion ?? "—" }}
        </span>
        <span v-if="formattedDate" class="ver-date">{{ formattedDate }}</span>
      </div>

      <div v-if="updater.releaseNotes" class="notes-box">
        <div class="section-title">更新内容</div>
        <pre class="notes-body">{{ updater.releaseNotes }}</pre>
      </div>

      <div
        v-if="
          updater.status === 'downloading' ||
          updater.status === 'installing' ||
          updater.status === 'ready-to-restart'
        "
        class="progress-box"
      >
        <label for="upd-progress-bar" class="progress-label">
          <LoaderCircle
            v-if="updater.status !== 'ready-to-restart'"
            :size="14"
            class="spin"
            aria-hidden="true"
          />
          <CircleCheck v-else :size="14" class="ok-icon" aria-hidden="true" />
          <span>{{ progressText }}</span>
        </label>
        <progress
          id="upd-progress-bar"
          class="upd-progress"
          max="100"
          :value="
            updater.status === 'downloading' && updater.progressPercent === null
              ? undefined
              : updater.progressPercent ?? 100
          "
        />
      </div>

      <p
        v-if="statusAnnouncement"
        class="sr-status"
        :class="{ 'is-visible': busyCloseNotice && updater.isBusy }"
        role="status"
        aria-live="polite"
      >
        {{ statusAnnouncement }}
      </p>

      <p v-if="updater.errorMessage" class="err-msg" role="alert">
        <CircleAlert :size="14" aria-hidden="true" />
        <span>{{ updater.errorMessage }}</span>
      </p>

      <footer class="actions">
        <button
          type="button"
          class="btn"
          :disabled="updater.isBusy"
          @click="updater.dismissModal()"
        >
          稍后提醒
        </button>

        <button
          v-if="updater.status === 'ready-to-restart'"
          type="button"
          class="btn btn-primary"
          autofocus
          @click="updater.restartApp()"
        >
          <RotateCw :size="14" aria-hidden="true" />
          立即重启
        </button>

        <button
          v-else
          type="button"
          class="btn btn-primary"
          autofocus
          :disabled="updater.isBusy || !updater.hasUpdate"
          @click="updater.installUpdate()"
        >
          <LoaderCircle
            v-if="updater.isBusy"
            :size="14"
            class="spin"
            aria-hidden="true"
          />
          <Download v-else :size="14" aria-hidden="true" />
          {{ updater.isBusy ? "正在更新…" : "立即更新并重启" }}
        </button>
      </footer>
    </div>
  </dialog>
</template>

<style scoped>
.update-dialog:modal {
  overscroll-behavior: contain;
}

.update-dialog::backdrop {
  overflow: hidden;
  overscroll-behavior: contain;
}

.ver-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.ver-arrow {
  color: var(--text-muted);
}

.ver-date {
  margin-left: auto;
  font-size: var(--fs-xs);
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.notes-box {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.notes-body {
  margin: 0;
  max-height: 200px;
  overflow-y: auto;
  padding: 10px 12px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
  color: var(--text-secondary);
  font-family: var(--font-sans);
  font-size: var(--fs-sm);
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
}

.progress-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.progress-label {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.ok-icon {
  color: var(--success);
}

.upd-progress {
  appearance: none;
  display: block;
  width: 100%;
  height: 8px;
  border: 0 solid;
  border-radius: 1e5px;
  background: var(--bg-sunken);
  overflow: clip;
  container-type: inline-size;
  --progress-bar-indeterminate-size: 32%;
  --progress-bar-indeterminate-animation-duration: 1.4s;

  @media (prefers-reduced-motion: reduce) {
    --progress-bar-indeterminate-animation-duration: 10s;
  }
}

.upd-progress:indeterminate {
  --progress-bar-animation: upd-progress-indeterminate
    var(--progress-bar-indeterminate-animation-duration) infinite linear;
}

.upd-progress:dir(rtl) {
  --progress-bar-animation: upd-progress-indeterminate
    var(--progress-bar-indeterminate-animation-duration) infinite linear reverse;
}

.upd-progress::-webkit-progress-bar {
  background: transparent;
}

.upd-progress::-webkit-progress-value {
  background: var(--accent-solid);
  border-radius: 1e5px;
  transition: inline-size 0.25s var(--ease-out);
  animation: var(--progress-bar-animation, revert-rule);
}

.upd-progress::-moz-progress-bar {
  background: var(--accent-solid);
  border-radius: 1e5px;
  transition: inline-size 0.25s var(--ease-out);
  animation: var(--progress-bar-animation, revert-rule);
}

@keyframes upd-progress-indeterminate {
  from,
  to {
    inline-size: var(--progress-bar-indeterminate-size);
    margin-right: auto;
  }
  from {
    translate: -100%;
  }
  to {
    translate: 100cqi;
  }
}

.sr-status {
  margin: 0;
  font-size: var(--fs-xs);
  color: var(--warn);
  min-height: 16px;
  visibility: hidden;
}

.sr-status.is-visible {
  visibility: visible;
}

.err-msg > svg {
  flex: none;
  margin-top: 2px;
}

/* Phones: let the two footer buttons share the row and wrap if needed. */
@media (max-width: 480px) {
  footer.actions > .btn {
    flex: 1 1 auto;
  }
}
</style>
