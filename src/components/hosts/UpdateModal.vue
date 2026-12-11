<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  ArrowRight,
  CircleAlert,
  CircleCheck,
  CloudDownload,
  Download,
  ExternalLink,
  LoaderCircle,
  RotateCw,
  ShieldAlert,
  X,
} from "@lucide/vue";
import { openExternalUrl } from "@/api/hosts";
import { useI18n } from "@/i18n";
import { useUpdaterStore } from "@/stores/updater";
import {
  renderMarkdownToSafeHtml,
  resolveLocalizedReleaseNotes,
} from "@/utils/markdown";

const { t, locale } = useI18n();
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
  return parsed.toLocaleDateString(locale.value === "zh-CN" ? "zh-CN" : "en-US", {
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
    const verb = updater.isMobileUpdater
      ? t("update.downloadingMobile")
      : t("update.downloadingDesktop");
    if (updater.totalBytes && updater.progressPercent !== null) {
      return t("update.downloadingProgress", {
        verb,
        percent: updater.progressPercent,
        downloaded: formatBytes(updater.downloadedBytes),
        total: formatBytes(updater.totalBytes),
      });
    }
    if (updater.downloadedBytes > 0) {
      return t("update.downloadingBytes", {
        downloaded: formatBytes(updater.downloadedBytes),
      });
    }
    return t("update.connecting");
  }
  if (updater.status === "verifying") {
    return t("update.verifying");
  }
  if (updater.status === "installing") {
    return t("update.installing");
  }
  if (updater.status === "ready-to-restart") {
    return t("update.readyToRestart");
  }
  return "";
});

const primaryButtonLabel = computed(() => {
  if (updater.isMobileUpdater) {
    if (!updater.hasNativeAndroidInstaller) {
      return t("update.btnBrowserDownload");
    }
    if (updater.status === "verifying") {
      return t("update.btnVerifying");
    }
    if (updater.isBusy) {
      return t("update.btnDownloading");
    }
    return t("update.btnInstallMobile");
  }
  return updater.isBusy ? t("update.btnUpdating") : t("update.btnUpdateDesktop");
});

const statusAnnouncement = computed(() => {
  if (busyCloseNotice.value && updater.isBusy) {
    return t("update.busyCloseNotice");
  }
  return progressText.value;
});

const renderedReleaseNotes = computed(() => {
  if (!updater.releaseNotes) {
    return "";
  }
  const localized = resolveLocalizedReleaseNotes(
    updater.releaseNotes,
    locale.value,
  );
  return renderMarkdownToSafeHtml(localized);
});

function handleNotesClick(event: MouseEvent) {
  const target = event.target as HTMLElement | null;
  const anchor = target?.closest("a[href]") as HTMLAnchorElement | null;
  if (!anchor) {
    return;
  }
  const href = anchor.getAttribute("href");
  if (!href) {
    return;
  }
  event.preventDefault();
  void openExternalUrl(href);
}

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
    class="modal-dialog update-dialog"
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
        <h1 id="upd-title" class="modal-title">{{ t("update.title") }}</h1>
        <p class="modal-subtitle">
          {{
            updater.isMobileUpdater
              ? t("update.subtitleMobile")
              : t("update.subtitleDesktop")
          }}
        </p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        :title="t('common.close')"
        :aria-label="t('common.close')"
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

      <div v-if="updater.androidUpdate" class="apk-meta">
        <span class="badge">Android ARM64 APK</span>
        <span v-if="updater.androidUpdate.size" class="apk-meta-item mono">
          {{ formatBytes(updater.androidUpdate.size) }}
        </span>
        <span class="apk-meta-item">
          {{ updater.androidUpdate.sha256 ? t("update.sha256Badge") : t("update.githubSource") }}
        </span>
      </div>

      <div v-if="renderedReleaseNotes" class="notes-box">
        <div class="section-title">{{ t("update.releaseNotes") }}</div>
        <div
          class="notes-body"
          @click="handleNotesClick"
          v-html="renderedReleaseNotes"
        />
      </div>

      <div
        v-if="
          updater.status === 'downloading' ||
          updater.status === 'verifying' ||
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

      <p
        v-if="updater.status === 'awaiting-permission' && updater.permissionMessage"
        class="callout callout-warn"
        role="status"
      >
        <ShieldAlert :size="15" aria-hidden="true" />
        <span>{{ updater.permissionMessage }}</span>
      </p>

      <p
        v-else-if="updater.status === 'installer-launched'"
        class="callout callout-success"
        role="status"
      >
        <CircleCheck :size="15" aria-hidden="true" />
        <span>{{ t("update.installerLaunched") }}</span>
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
          {{ t("update.remindLater") }}
        </button>

        <button
          v-if="
            updater.isMobileUpdater &&
            updater.hasNativeAndroidInstaller &&
            updater.status === 'error' &&
            updater.errorCode !== 'signature_mismatch' &&
            updater.androidUpdate
          "
          type="button"
          class="btn"
          @click="updater.openDownloadFallback()"
        >
          <ExternalLink :size="14" aria-hidden="true" />
          {{ t("update.browserDownloadShort") }}
        </button>

        <button
          v-if="updater.status === 'ready-to-restart'"
          type="button"
          class="btn btn-primary"
          autofocus
          @click="updater.restartApp()"
        >
          <RotateCw :size="14" aria-hidden="true" />
          {{ t("update.restartNow") }}
        </button>

        <button
          v-else-if="
            updater.isMobileUpdater &&
            updater.status === 'error' &&
            updater.errorCode === 'signature_mismatch' &&
            updater.androidUpdate
          "
          type="button"
          class="btn btn-primary"
          autofocus
          @click="updater.openDownloadFallback()"
        >
          <ExternalLink :size="14" aria-hidden="true" />
          {{ t("update.downloadApkBrowser") }}
        </button>

        <button
          v-else-if="
            updater.status === 'awaiting-permission' ||
            updater.status === 'installer-launched'
          "
          type="button"
          class="btn btn-primary"
          autofocus
          @click="updater.retryAndroidInstall()"
        >
          <Download :size="14" aria-hidden="true" />
          {{ t("update.relaunchInstaller") }}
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
          <ExternalLink
            v-else-if="updater.isMobileUpdater && !updater.hasNativeAndroidInstaller"
            :size="14"
            aria-hidden="true"
          />
          <Download v-else :size="14" aria-hidden="true" />
          {{ primaryButtonLabel }}
        </button>
      </footer>
    </div>
  </dialog>
</template>

<style scoped>
.update-dialog {
  width: min(520px, calc(100dvw - 48px));
}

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

.apk-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 8px;
  font-size: var(--fs-xs);
  color: var(--text-muted);
}

.apk-meta-item {
  font-variant-numeric: tabular-nums;
}

.notes-box {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.notes-body {
  margin: 0;
  max-height: min(320px, 44vh);
  overflow-y: auto;
  padding: 12px 14px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
  color: var(--text-secondary);
  font-family: var(--font-sans);
  font-size: var(--fs-sm);
  line-height: 1.65;
  word-break: break-word;
  user-select: text;
}

.notes-body :deep(> :first-child) {
  margin-top: 0;
}

.notes-body :deep(> :last-child) {
  margin-bottom: 0;
}

.notes-body :deep(h2),
.notes-body :deep(h3),
.notes-body :deep(h4) {
  margin: 12px 0 6px;
  font-weight: 600;
  line-height: 1.35;
  color: var(--text-primary);
}

.notes-body :deep(.md-h1),
.notes-body :deep(.md-h2) {
  font-size: var(--fs-md);
  padding-bottom: 4px;
  border-bottom: 1px solid var(--border-subtle);
}

.notes-body :deep(.md-h3),
.notes-body :deep(.md-h4),
.notes-body :deep(.md-h5),
.notes-body :deep(.md-h6) {
  font-size: var(--fs-sm);
}

.notes-body :deep(p) {
  margin: 0 0 8px;
}

.notes-body :deep(strong) {
  font-weight: 600;
  color: var(--text-primary);
}

.notes-body :deep(ul),
.notes-body :deep(ol) {
  margin: 0 0 8px;
  padding-left: 18px;
}

.notes-body :deep(li) {
  margin: 3px 0;
}

.notes-body :deep(li > p) {
  margin: 0 0 4px;
}

.notes-body :deep(li > p:last-child),
.notes-body :deep(li > ul),
.notes-body :deep(li > ol) {
  margin-bottom: 0;
}

.notes-body :deep(li > ul),
.notes-body :deep(li > ol) {
  margin-top: 4px;
}

.notes-body :deep(code) {
  padding: 1px 5px;
  border-radius: var(--radius-xs);
  border: 1px solid var(--border-subtle);
  background: var(--bg-surface);
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: 0.9em;
}

.notes-body :deep(pre.md-code) {
  margin: 6px 0 8px;
  padding: 8px 10px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-sm);
  background: var(--bg-surface);
  overflow-x: auto;
  line-height: 1.5;
}

.notes-body :deep(pre.md-code code) {
  padding: 0;
  border: 0;
  background: transparent;
  font-size: var(--fs-xs);
  white-space: pre;
}

.notes-body :deep(blockquote) {
  margin: 6px 0 8px;
  padding: 6px 10px;
  border-left: 3px solid var(--accent-solid);
  border-radius: 0 var(--radius-xs) var(--radius-xs) 0;
  background: color-mix(in srgb, var(--accent-soft) 55%, var(--bg-surface));
  color: var(--text-muted);
  font-size: var(--fs-xs);
}

.notes-body :deep(blockquote > :last-child) {
  margin-bottom: 0;
}

.notes-body :deep(a) {
  color: var(--accent);
  text-decoration: underline;
  text-underline-offset: 2px;
  cursor: pointer;
}

.notes-body :deep(a:hover) {
  color: var(--accent-hover);
}

.notes-body :deep(hr) {
  margin: 10px 0;
  border: 0;
  border-top: 1px solid var(--border-subtle);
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
