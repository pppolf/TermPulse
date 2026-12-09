import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { isTauriRuntime } from "@/api/health";
import {
  fetchPlatformInfo,
  getNativeBridge,
  isNewerSemver,
  MOBILE_CLOUD_MANIFEST_URL,
  MOBILE_DOWNLOAD_PORTAL_URL,
  MOBILE_GITHUB_LATEST_API,
  NATIVE_UPDATE_EVENT,
  normalizeSemver,
  openMobileExternalUrl,
  resolveAndroidManifestUrl,
  supportsAndroidNativeUpdater,
  type AndroidUpdateMetadata,
  type NativeUpdateEvent,
  type PlatformInfo,
} from "@/api/mobile";
import { useAppStore } from "@/stores/app";
import { t } from "@/i18n";

export type UpdaterStatus =
  | "idle"
  | "checking"
  | "available"
  | "up-to-date"
  | "downloading"
  | "verifying"
  | "installing"
  | "awaiting-permission"
  | "installer-launched"
  | "ready-to-restart"
  | "error";

function formatUpdaterError(err: unknown): string {
  if (err instanceof Error && err.message) {
    return err.message;
  }
  if (typeof err === "string" && err.trim()) {
    return err;
  }
  return t("updater.error.network");
}

export const useUpdaterStore = defineStore("updater", () => {
  const status = ref<UpdaterStatus>("idle");
  const availableUpdate = shallowRef<Update | null>(null);
  const androidUpdate = ref<AndroidUpdateMetadata | null>(null);
  const platformInfo = ref<PlatformInfo | null>(null);
  const nativeAndroidBridgeReady = ref(supportsAndroidNativeUpdater());
  const currentVersion = ref<string | null>(null);
  const targetVersion = ref<string | null>(null);
  const releaseDate = ref<string | null>(null);
  const releaseNotes = ref<string | null>(null);
  const downloadedBytes = ref(0);
  const totalBytes = ref<number | null>(null);
  const permissionMessage = ref<string | null>(null);
  const errorMessage = ref<string | null>(null);
  const errorCode = ref<string | null>(null);
  const modalOpen = ref(false);
  const lastCheckedAt = ref<number | null>(null);
  const dismissedVersion = ref<string | null>(null);

  let nativeListenerInstalled = false;
  let pendingCheckResolver: ((ev: NativeUpdateEvent) => void) | null = null;
  let pendingCheckRequestId: string | null = null;

  const isMobileUpdater = computed(() => Boolean(platformInfo.value?.isMobile));
  const hasNativeAndroidInstaller = computed(
    () => platformInfo.value?.os === "android" && nativeAndroidBridgeReady.value,
  );
  const hasUpdate = computed(() =>
    Boolean((availableUpdate.value || androidUpdate.value) && targetVersion.value),
  );
  const isBusy = computed(
    () =>
      status.value === "downloading" ||
      status.value === "verifying" ||
      status.value === "installing",
  );
  const progressPercent = computed<number | null>(() => {
    if (
      status.value === "verifying" ||
      status.value === "installing" ||
      status.value === "awaiting-permission" ||
      status.value === "installer-launched" ||
      status.value === "ready-to-restart"
    ) {
      return 100;
    }
    if (!totalBytes.value || totalBytes.value <= 0) {
      return null;
    }
    return Math.min(100, Math.round((downloadedBytes.value / totalBytes.value) * 100));
  });

  function ensureNativeListener() {
    if (nativeListenerInstalled || typeof window === "undefined") {
      return;
    }
    nativeListenerInstalled = true;
    window.addEventListener(NATIVE_UPDATE_EVENT, (rawEvent: Event) => {
      const detail = (rawEvent as CustomEvent<NativeUpdateEvent | undefined>).detail;
      if (!detail || typeof detail !== "object" || !("type" in detail)) {
        return;
      }

      if (detail.type === "check_result" || detail.type === "check_error") {
        if (
          pendingCheckResolver &&
          pendingCheckRequestId &&
          detail.requestId === pendingCheckRequestId
        ) {
          const resolve = pendingCheckResolver;
          pendingCheckResolver = null;
          pendingCheckRequestId = null;
          resolve(detail);
        }
        return;
      }

      switch (detail.type) {
        case "download_started":
          status.value = "downloading";
          downloadedBytes.value = 0;
          totalBytes.value =
            typeof detail.totalBytes === "number" && detail.totalBytes > 0
              ? detail.totalBytes
              : androidUpdate.value?.size ?? null;
          errorMessage.value = null;
          errorCode.value = null;
          permissionMessage.value = null;
          break;
        case "download_progress":
          status.value = "downloading";
          downloadedBytes.value = detail.downloadedBytes;
          if (typeof detail.totalBytes === "number" && detail.totalBytes > 0) {
            totalBytes.value = detail.totalBytes;
          }
          break;
        case "verifying":
          status.value = "verifying";
          break;
        case "permission_required":
          status.value = "awaiting-permission";
          permissionMessage.value =
            detail.message || t("updater.error.permissionDefault");
          errorMessage.value = null;
          errorCode.value = null;
          break;
        case "installer_launched":
          status.value = "installer-launched";
          permissionMessage.value = null;
          errorMessage.value = null;
          errorCode.value = null;
          break;
        case "error":
          status.value = "error";
          permissionMessage.value = null;
          errorCode.value =
            typeof detail.code === "string" && detail.code.trim()
              ? detail.code.trim()
              : null;
          errorMessage.value = detail.error || t("updater.error.generic");
          break;
      }
    });
  }

  async function ensurePlatformInfo(): Promise<PlatformInfo> {
    nativeAndroidBridgeReady.value = supportsAndroidNativeUpdater();
    if (platformInfo.value) {
      return platformInfo.value;
    }
    try {
      const info = await fetchPlatformInfo();
      platformInfo.value = info;
      return info;
    } catch {
      const fallback: PlatformInfo = {
        os: "unknown",
        isMobile: false,
        supportsBiometricPlugin: false,
      };
      platformInfo.value = fallback;
      return fallback;
    }
  }

  async function releasePreviousUpdate() {
    const prev = availableUpdate.value;
    availableUpdate.value = null;
    androidUpdate.value = null;
    if (prev) {
      try {
        await prev.close();
      } catch {
        // Ignore already-closed resource errors
      }
    }
  }

  function applyMobileReleaseResult(
    params: {
      hasUpdate: boolean;
      currentVer: string;
      version: string;
      date: string | null;
      notes: string | null;
      meta: AndroidUpdateMetadata;
    },
    silent: boolean,
  ): boolean {
    lastCheckedAt.value = Date.now();
    currentVersion.value = params.currentVer;

    if (params.hasUpdate) {
      availableUpdate.value = null;
      androidUpdate.value = params.meta;
      targetVersion.value = params.version;
      releaseDate.value = params.date;
      releaseNotes.value = params.notes;
      downloadedBytes.value = 0;
      totalBytes.value = params.meta.size;
      permissionMessage.value = null;
      status.value = "available";

      if (!silent || dismissedVersion.value !== params.version) {
        modalOpen.value = true;
      }
      return true;
    }

    androidUpdate.value = null;
    targetVersion.value = null;
    releaseDate.value = null;
    releaseNotes.value = null;
    permissionMessage.value = null;
    status.value = "up-to-date";
    return false;
  }

  async function checkMobileViaNativeBridge(
    currentVer: string,
    silent: boolean,
  ): Promise<boolean> {
    ensureNativeListener();
    const bridge = getNativeBridge();
    if (!bridge?.checkForUpdate) {
      throw new Error(t("updater.error.noNativeBridge"));
    }

    const requestId = `upd-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    const result = await new Promise<NativeUpdateEvent>((resolve, reject) => {
      const timer = window.setTimeout(() => {
        if (pendingCheckRequestId === requestId) {
          pendingCheckResolver = null;
          pendingCheckRequestId = null;
        }
        reject(new Error(t("updater.error.timeout")));
      }, 20000);

      pendingCheckRequestId = requestId;
      pendingCheckResolver = (ev) => {
        window.clearTimeout(timer);
        resolve(ev);
      };

      try {
        bridge.checkForUpdate?.(requestId, currentVer);
      } catch (err) {
        window.clearTimeout(timer);
        pendingCheckResolver = null;
        pendingCheckRequestId = null;
        reject(err);
      }
    });

    if (result.type === "check_error") {
      throw new Error(result.error || t("updater.error.network"));
    }
    if (result.type !== "check_result") {
      throw new Error(t("updater.error.unknownResponse"));
    }

    return applyMobileReleaseResult(
      {
        hasUpdate: result.hasUpdate,
        currentVer: result.currentVersion || currentVer,
        version: result.version,
        date: result.date,
        notes: result.notes,
        meta: {
          downloadUrl: result.downloadUrl,
          fileName: result.fileName,
          size: result.size,
          sha256: result.sha256,
          source: result.source,
        },
      },
      silent,
    );
  }

  /**
   * Fallback manifest check for older mobile APKs (before native AndroidUpdater)
   * or iOS, so clicking "检查更新" never hits the desktop-only updater plugin ACL.
   */
  async function checkMobileViaFetch(
    currentVer: string,
    silent: boolean,
  ): Promise<boolean> {
    // 1. Primary: cloud mirror downloads.json
    try {
      const res = await fetch(MOBILE_CLOUD_MANIFEST_URL, { cache: "no-store" });
      if (res.ok) {
        const data = (await res.json()) as {
          tag?: string;
          version?: string;
          pub_date?: string;
          assets?: Record<
            string,
            { name?: string; size?: number; sha256?: string; url?: string }
          >;
        };
        const version = normalizeSemver(data.version || data.tag || "");
        const asset = data.assets?.["android-arm64"];
        if (version && asset?.url) {
          return applyMobileReleaseResult(
            {
              hasUpdate: isNewerSemver(version, currentVer),
              currentVer,
              version,
              date: data.pub_date ?? null,
              notes: null,
              meta: {
                downloadUrl: resolveAndroidManifestUrl(asset.url),
                fileName: asset.name || `TermPulse_${version}_android_arm64.apk`,
                size: typeof asset.size === "number" ? asset.size : null,
                sha256: asset.sha256 ?? null,
                source: "mirror",
              },
            },
            silent,
          );
        }
      }
    } catch {
      // Fall through to GitHub Releases API
    }

    // 2. Fallback: GitHub Releases API
    const res = await fetch(MOBILE_GITHUB_LATEST_API, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!res.ok) {
      throw new Error(t("updater.error.http", { status: res.status }));
    }
    const rel = (await res.json()) as {
      tag_name?: string;
      published_at?: string;
      body?: string;
      assets?: Array<{
        name?: string;
        size?: number;
        browser_download_url?: string;
      }>;
    };
    const version = normalizeSemver(rel.tag_name || "");
    const apk =
      rel.assets?.find(
        (a) =>
          a.name?.toLowerCase().endsWith(".apk") &&
          /arm64|aarch64/i.test(a.name),
      ) ?? rel.assets?.find((a) => a.name?.toLowerCase().endsWith(".apk"));

    if (!version || !apk?.browser_download_url) {
      throw new Error(t("updater.error.noApk"));
    }

    return applyMobileReleaseResult(
      {
        hasUpdate: isNewerSemver(version, currentVer),
        currentVer,
        version,
        date: rel.published_at ?? null,
        notes: rel.body ?? null,
        meta: {
          downloadUrl: apk.browser_download_url,
          fileName: apk.name || `TermPulse_${version}_android_arm64.apk`,
          size: typeof apk.size === "number" ? apk.size : null,
          sha256: null,
          source: "github",
        },
      },
      silent,
    );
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
    if (
      silent &&
      (status.value === "awaiting-permission" ||
        status.value === "installer-launched" ||
        status.value === "ready-to-restart")
    ) {
      return false;
    }

    status.value = "checking";
    errorMessage.value = null;
    errorCode.value = null;
    permissionMessage.value = null;

    try {
      const info = await ensurePlatformInfo();
      const appStore = useAppStore();
      const currentVer = normalizeSemver(appStore.health?.coreVersion ?? "1.0.0");

      if (info.isMobile) {
        if (info.os === "android" && nativeAndroidBridgeReady.value) {
          return await checkMobileViaNativeBridge(currentVer, silent);
        }
        return await checkMobileViaFetch(currentVer, silent);
      }

      // Desktop (Windows / macOS / Linux): official Tauri updater plugin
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
        status.value = hasUpdate.value ? "available" : "idle";
      } else {
        status.value = "error";
        errorMessage.value = formatUpdaterError(err);
      }
      return false;
    }
  }

  async function installUpdate() {
    if (isBusy.value) {
      return;
    }

    // Android in-app APK updater path
    const mobileMeta = androidUpdate.value;
    if (isMobileUpdater.value && mobileMeta) {
      nativeAndroidBridgeReady.value = supportsAndroidNativeUpdater();
      if (hasNativeAndroidInstaller.value) {
        ensureNativeListener();
        status.value = "downloading";
        errorMessage.value = null;
        errorCode.value = null;
        permissionMessage.value = null;
        downloadedBytes.value = 0;
        totalBytes.value = mobileMeta.size;
        try {
          getNativeBridge()?.downloadAndInstallUpdate?.(
            mobileMeta.downloadUrl,
            mobileMeta.fileName,
            mobileMeta.sha256 ?? "",
          );
        } catch (err) {
          status.value = "error";
          errorMessage.value = t("updater.error.startDownload", {
            message: formatUpdaterError(err),
          });
        }
        return;
      }
      openDownloadFallback();
      return;
    }

    // Desktop Tauri updater path
    const update = availableUpdate.value;
    if (!update) {
      return;
    }

    status.value = "downloading";
    errorMessage.value = null;
    errorCode.value = null;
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
      errorMessage.value = t("updater.error.installFailed", {
        message: formatUpdaterError(err),
      });
    }
  }

  function retryAndroidInstall() {
    if (!hasNativeAndroidInstaller.value) {
      openDownloadFallback();
      return;
    }
    const launched = getNativeBridge()?.installPendingUpdate?.();
    if (!launched) {
      // Cached file was evicted; re-download cleanly.
      void installUpdate();
    }
  }

  function openDownloadFallback() {
    const targetUrl = androidUpdate.value?.downloadUrl || MOBILE_DOWNLOAD_PORTAL_URL;
    openMobileExternalUrl(targetUrl);
  }

  async function restartApp() {
    try {
      await relaunch();
    } catch (err) {
      status.value = "error";
      errorMessage.value = t("updater.error.restartFailed", {
        message: formatUpdaterError(err),
      });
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

  if (typeof window !== "undefined") {
    void ensurePlatformInfo();
  }

  return {
    status,
    currentVersion,
    targetVersion,
    releaseDate,
    releaseNotes,
    downloadedBytes,
    totalBytes,
    permissionMessage,
    errorMessage,
    errorCode,
    modalOpen,
    lastCheckedAt,
    androidUpdate,
    isMobileUpdater,
    hasNativeAndroidInstaller,
    hasUpdate,
    isBusy,
    progressPercent,
    ensurePlatformInfo,
    checkForUpdates,
    installUpdate,
    retryAndroidInstall,
    openDownloadFallback,
    restartApp,
    openModal,
    dismissModal,
  };
});
