import { invoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "@/api/health";
import { t } from "@/i18n";

export interface PlatformInfo {
  os: string;
  isMobile: boolean;
  supportsBiometricPlugin: boolean;
  systemLocale?: string | null;
}

export interface SessionProbeResult {
  alive: boolean;
  reason: string | null;
}

export interface BiometricAvailability {
  available: boolean;
  biometryType: string | null;
  error: string | null;
}

/**
 * JavaScript interface injected by the Android host activity
 * (`mobile/android/MainActivity.kt`). Absent on desktop, iOS, and browsers.
 */
export interface TermPulseNativeBridge {
  setSystemBarTheme?(isDark: boolean, cssColor: string): void;
  getKeyboardState?(): string;
  handlesSafeArea?(): boolean;
  supportsNativeUpdater?(): boolean;
  checkForUpdate?(requestId: string, currentVersion: string): void;
  downloadAndInstallUpdate?(
    downloadUrl: string,
    fileName: string,
    expectedSha256: string,
  ): void;
  cancelUpdateDownload?(): void;
  installPendingUpdate?(): boolean;
  openExternalUrl?(url: string): boolean;
  setKeepAliveActive?(enabled: boolean, sessionCount: number): void;
}

export interface NativeKeyboardState {
  visible: boolean;
  /** Keyboard height in CSS px (already excluded from the WebView viewport). */
  height: number;
}

export interface AndroidUpdateMetadata {
  downloadUrl: string;
  fileName: string;
  size: number | null;
  sha256: string | null;
  source: "mirror" | "github";
}

export type NativeUpdateEvent =
  | {
      type: "check_result";
      requestId: string;
      hasUpdate: boolean;
      currentVersion: string;
      version: string;
      date: string | null;
      notes: string | null;
      downloadUrl: string;
      fileName: string;
      size: number | null;
      sha256: string | null;
      source: "mirror" | "github";
    }
  | {
      type: "check_error";
      requestId: string;
      error: string;
    }
  | {
      type: "download_started";
      totalBytes: number | null;
    }
  | {
      type: "download_progress";
      downloadedBytes: number;
      totalBytes: number | null;
    }
  | {
      type: "verifying";
    }
  | {
      type: "permission_required";
      message: string;
    }
  | {
      type: "installer_launched";
    }
  | {
      type: "error";
      error: string;
      code?: string;
    };

/** Event dispatched on `window` by the Android host whenever the IME shows/hides. */
export const NATIVE_KEYBOARD_EVENT = "termpulse:native-keyboard";

/** Event dispatched on `window` by the Android host during in-app APK update steps. */
export const NATIVE_UPDATE_EVENT = "termpulse:native-update";

export const MOBILE_DOWNLOAD_PORTAL_URL = "https://yanghyy.com/termpulse/";
export const MOBILE_CLOUD_MANIFEST_URL =
  "https://yanghyy.com/termpulse/releases/downloads.json";
export const MOBILE_GITHUB_LATEST_API =
  "https://api.github.com/repos/pppolf/TermPulse/releases/latest";

export function normalizeSemver(raw: string): string {
  return raw.trim().replace(/^[vV]/, "");
}

/**
 * Compares two semver strings (`remote > current`). Handles optional `v` prefix
 * and considers a stable release newer than a pre-release with the same numeric core.
 */
export function isNewerSemver(remote: string, current: string): boolean {
  const parseCore = (v: string): number[] => {
    const core = normalizeSemver(v).split("-")[0]?.split("+")[0] ?? "";
    if (!core) {
      return [];
    }
    return core.split(".").map((seg) => {
      const n = Number.parseInt(seg, 10);
      return Number.isFinite(n) ? n : 0;
    });
  };
  const rParts = parseCore(remote);
  const cParts = parseCore(current);
  const len = Math.max(rParts.length, cParts.length);
  for (let i = 0; i < len; i++) {
    const r = rParts[i] ?? 0;
    const c = cParts[i] ?? 0;
    if (r !== c) {
      return r > c;
    }
  }
  const rPre = normalizeSemver(remote).includes("-");
  const cPre = normalizeSemver(current).includes("-");
  return !rPre && cPre;
}

/** Resolves relative asset URLs from `downloads.json` against the TermPulse download site. */
export function resolveAndroidManifestUrl(rawUrl: string): string {
  const trimmed = rawUrl.trim();
  if (/^https?:\/\//i.test(trimmed)) {
    return trimmed;
  }
  const cleaned = trimmed.replace(/^\.\//, "").replace(/^\/+/, "");
  return `${MOBILE_DOWNLOAD_PORTAL_URL}${cleaned}`;
}

export function supportsAndroidNativeUpdater(): boolean {
  const bridge = getNativeBridge();
  try {
    return Boolean(
      bridge?.supportsNativeUpdater?.() &&
        bridge.checkForUpdate &&
        bridge.downloadAndInstallUpdate,
    );
  } catch {
    return false;
  }
}

export function openMobileExternalUrl(url: string): boolean {
  const bridge = getNativeBridge();
  if (bridge?.openExternalUrl) {
    try {
      if (bridge.openExternalUrl(url)) {
        return true;
      }
    } catch {
      // fall through to window.open
    }
  }
  if (typeof window !== "undefined") {
    window.open(url, "_blank", "noopener,noreferrer");
    return true;
  }
  return false;
}

export function getNativeBridge(): TermPulseNativeBridge | null {
  if (typeof window === "undefined") {
    return null;
  }
  const bridge = (window as unknown as { TermPulseNative?: TermPulseNativeBridge })
    .TermPulseNative;
  return bridge ?? null;
}

export function parseNativeKeyboardState(raw: unknown): NativeKeyboardState | null {
  let value = raw;
  if (typeof value === "string") {
    try {
      value = JSON.parse(value);
    } catch {
      return null;
    }
  }
  if (!value || typeof value !== "object") {
    return null;
  }
  const record = value as Record<string, unknown>;
  if (typeof record.visible !== "boolean") {
    return null;
  }
  const height = Number(record.height);
  return {
    visible: record.visible,
    height: Number.isFinite(height) && height > 0 ? height : 0,
  };
}

/** Reads the current soft-keyboard state from the Android host, if available. */
export function readNativeKeyboardState(): NativeKeyboardState | null {
  const bridge = getNativeBridge();
  if (!bridge?.getKeyboardState) {
    return null;
  }
  try {
    return parseNativeKeyboardState(bridge.getKeyboardState());
  } catch {
    return null;
  }
}

/**
 * Paints the Android status / navigation bar strips with the current page
 * background and picks light or dark bar icons to match the app appearance.
 */
export function syncNativeSystemBars(isDark: boolean) {
  const bridge = getNativeBridge();
  if (!bridge?.setSystemBarTheme || typeof document === "undefined") {
    return;
  }
  const color = getComputedStyle(document.documentElement)
    .getPropertyValue("--bg-page")
    .trim();
  try {
    bridge.setSystemBarTheme(isDark, color);
  } catch {
    // Older APKs without the bridge method: ignore.
  }
}

/**
 * Syncs the Android foreground SSH keep-alive notification service with the user's
 * KeepAlive preference and active connected session count. No-op on desktop/iOS/web.
 */
export function syncNativeKeepAlive(enabled: boolean, connectedCount: number): boolean {
  const bridge = getNativeBridge();
  if (!bridge?.setKeepAliveActive) {
    return false;
  }
  const normalizedCount =
    Number.isFinite(connectedCount) && connectedCount > 0 ? Math.floor(connectedCount) : 0;
  const active = Boolean(enabled) && normalizedCount > 0;
  try {
    bridge.setKeepAliveActive(active, active ? normalizedCount : 0);
    return true;
  } catch {
    return false;
  }
}

/**
 * Queries Rust for the actual host OS and mobile native plugin support.
 */
export async function fetchPlatformInfo(): Promise<PlatformInfo> {
  if (!isTauriRuntime()) {
    const ua = typeof navigator !== "undefined" ? navigator.userAgent : "";
    const isAndroid = /Android/i.test(ua);
    const isIos = /iPhone|iPad|iPod/i.test(ua);
    return {
      os: isAndroid ? "android" : isIos ? "ios" : "web",
      isMobile: isAndroid || isIos,
      supportsBiometricPlugin: false,
    };
  }
  return invoke<PlatformInfo>("app_platform_info");
}

/**
 * Actively probes whether an SSH session is still alive after mobile background
 * suspension or Wi-Fi / cellular network transitions.
 */
export async function sessionProbe(
  sessionId: string,
  timeoutMs = 3000,
): Promise<SessionProbeResult> {
  if (!isTauriRuntime()) {
    return { alive: false, reason: t("mobile.previewMode") };
  }
  return invoke<SessionProbeResult>("session_probe", {
    sessionId,
    timeoutMs,
  });
}

/**
 * Returns a writable local download file path on mobile platforms where native
 * save-as pickers are unavailable or skipped.
 */
export async function sftpDefaultDownloadPath(fileName: string): Promise<string> {
  return invoke<string>("sftp_default_download_path", { fileName });
}

/**
 * Extracts a clean remote filename from regular paths (`C:\...`, `/tmp/...`),
 * iOS `file://...` URLs, or Android SAF `content://...` URIs (including
 * percent-encoded `primary:` / `raw:` document IDs).
 */
export function extractUploadFileName(localPath: string): string {
  const trimmed = localPath.trim();
  if (!trimmed) {
    return "upload";
  }

  let candidate = trimmed;
  if (candidate.startsWith("content://") || candidate.startsWith("file://")) {
    // Strip query string / fragment first
    const qIdx = candidate.indexOf("?");
    if (qIdx !== -1) {
      candidate = candidate.slice(0, qIdx);
    }
    const hIdx = candidate.indexOf("#");
    if (hIdx !== -1) {
      candidate = candidate.slice(0, hIdx);
    }
    try {
      candidate = decodeURIComponent(candidate);
    } catch {
      // keep raw candidate if percent-encoding is malformed
    }
    // Strip Android SAF prefixes such as `primary:Download/foo.txt` or `raw:/storage/...`
    const colonIdx = candidate.lastIndexOf(":");
    if (colonIdx !== -1 && colonIdx > candidate.indexOf("://") + 2) {
      candidate = candidate.slice(colonIdx + 1);
    }
  }

  const segments = candidate.replace(/\\/g, "/").split("/").filter(Boolean);
  const last = segments[segments.length - 1]?.trim();
  if (!last || last === "." || last === "..") {
    return "upload";
  }
  return last;
}

/**
 * Checks whether Android BiometricPrompt or iOS Face ID / Touch ID is available.
 * Safe to call on desktop/web (gracefully reports `available: false`).
 */
export async function checkBiometricAvailability(): Promise<BiometricAvailability> {
  if (!isTauriRuntime()) {
    return { available: false, biometryType: null, error: t("mobile.biometricNativeOnly") };
  }
  try {
    const info = await fetchPlatformInfo();
    if (!info.supportsBiometricPlugin) {
      return { available: false, biometryType: null, error: null };
    }
    const biometric = await import("@tauri-apps/plugin-biometric");
    const status = await biometric.checkStatus();
    return {
      available: Boolean(status.isAvailable),
      biometryType:
        status.biometryType !== undefined ? String(status.biometryType) : null,
      error: status.error ?? null,
    };
  } catch (err) {
    return {
      available: false,
      biometryType: null,
      error: err instanceof Error ? err.message : String(err),
    };
  }
}

/**
 * Triggers native Android BiometricPrompt or iOS Face ID / Touch ID verification.
 */
export async function promptBiometricAuth(reason: string): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }
  try {
    const biometric = await import("@tauri-apps/plugin-biometric");
    await biometric.authenticate(reason, {
      allowDeviceCredential: true,
      cancelTitle: t("common.cancel"),
      title: t("mobile.biometricTitle"),
      subtitle: t("mobile.biometricSubtitle"),
    });
    return true;
  } catch {
    return false;
  }
}
