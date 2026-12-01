import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { isTauriRuntime } from "@/api/health";

export type UpdaterStatus =
  | "idle"
  | "checking"
  | "available"
  | "up-to-date"
  | "downloading"
  | "installing"
  | "ready-to-restart"
  | "error";

function formatUpdaterError(err: unknown): string {
  if (err instanceof Error && err.message) {
    return err.message;
  }
  if (typeof err === "string" && err.trim()) {
    return err;
  }
  return "无法连接到更新服务器，请检查网络连接后重试。";
}

export const useUpdaterStore = defineStore("updater", () => {
  const status = ref<UpdaterStatus>("idle");
  const availableUpdate = shallowRef<Update | null>(null);
  const currentVersion = ref<string | null>(null);
  const targetVersion = ref<string | null>(null);
  const releaseDate = ref<string | null>(null);
  const releaseNotes = ref<string | null>(null);
  const downloadedBytes = ref(0);
  const totalBytes = ref<number | null>(null);
  const errorMessage = ref<string | null>(null);
  const modalOpen = ref(false);
  const lastCheckedAt = ref<number | null>(null);
  const dismissedVersion = ref<string | null>(null);

  const hasUpdate = computed(() => Boolean(availableUpdate.value && targetVersion.value));
  const isBusy = computed(
    () => status.value === "downloading" || status.value === "installing",
  );
  const progressPercent = computed<number | null>(() => {
    if (status.value === "installing" || status.value === "ready-to-restart") {
      return 100;
    }
    if (!totalBytes.value || totalBytes.value <= 0) {
      return null;
    }
    return Math.min(100, Math.round((downloadedBytes.value / totalBytes.value) * 100));
  });

  async function releasePreviousUpdate() {
    const prev = availableUpdate.value;
    availableUpdate.value = null;
    if (prev) {
      try {
        await prev.close();
      } catch {
        // Ignore already-closed resource errors
      }
    }
  }

  async function checkForUpdates(options?: { silent?: boolean }) {
    const silent = Boolean(options?.silent);
    if (!isTauriRuntime()) {
      if (!silent) {
        status.value = "up-to-date";
        errorMessage.value = null;
      }
      return false;
    }
    if (status.value === "checking" || isBusy.value) {
      return false;
    }

    status.value = "checking";
    errorMessage.value = null;
    try {
      const update = await check({ timeout: 12000 });
      lastCheckedAt.value = Date.now();

      if (update) {
        await releasePreviousUpdate();
        availableUpdate.value = update;
        currentVersion.value = update.currentVersion;
        targetVersion.value = update.version;
        releaseDate.value = update.date ?? null;
        releaseNotes.value = update.body ?? null;
        downloadedBytes.value = 0;
        totalBytes.value = null;
        status.value = "available";

        if (!silent || dismissedVersion.value !== update.version) {
          modalOpen.value = true;
        }
        return true;
      }

      await releasePreviousUpdate();
      targetVersion.value = null;
      releaseDate.value = null;
      releaseNotes.value = null;
      status.value = "up-to-date";
      return false;
    } catch (err) {
      if (silent) {
        status.value = availableUpdate.value ? "available" : "idle";
      } else {
        status.value = "error";
        errorMessage.value = formatUpdaterError(err);
      }
      return false;
    }
  }

  async function installUpdate() {
    const update = availableUpdate.value;
    if (!update || isBusy.value) {
      return;
    }

    status.value = "downloading";
    errorMessage.value = null;
    downloadedBytes.value = 0;
    totalBytes.value = null;

    try {
      await update.downloadAndInstall((event) => {
        switch (event.event) {
          case "Started":
            totalBytes.value =
              typeof event.data.contentLength === "number" && event.data.contentLength > 0
                ? event.data.contentLength
                : null;
            downloadedBytes.value = 0;
            break;
          case "Progress":
            downloadedBytes.value += event.data.chunkLength;
            break;
          case "Finished":
            status.value = "installing";
            break;
        }
      });

      status.value = "ready-to-restart";
      await relaunch();
    } catch (err) {
      status.value = "error";
      errorMessage.value = `更新安装失败：${formatUpdaterError(err)}`;
    }
  }

  async function restartApp() {
    try {
      await relaunch();
    } catch (err) {
      status.value = "error";
      errorMessage.value = `重启应用失败：${formatUpdaterError(err)}`;
    }
  }

  function openModal() {
    if (hasUpdate.value || status.value === "error") {
      modalOpen.value = true;
    }
  }

  function dismissModal() {
    if (isBusy.value) {
      return;
    }
    if (targetVersion.value) {
      dismissedVersion.value = targetVersion.value;
    }
    modalOpen.value = false;
  }

  return {
    status,
    currentVersion,
    targetVersion,
    releaseDate,
    releaseNotes,
    downloadedBytes,
    totalBytes,
    errorMessage,
    modalOpen,
    lastCheckedAt,
    hasUpdate,
    isBusy,
    progressPercent,
    checkForUpdates,
    installUpdate,
    restartApp,
    openModal,
    dismissModal,
  };
});
