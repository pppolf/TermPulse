import { invoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "@/api/health";

export interface PlatformInfo {
  os: string;
  isMobile: boolean;
  supportsBiometricPlugin: boolean;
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
}

export interface NativeKeyboardState {
  visible: boolean;
  /** Keyboard height in CSS px (already excluded from the WebView viewport). */
  height: number;
}

/** Event dispatched on `window` by the Android host whenever the IME shows/hides. */
export const NATIVE_KEYBOARD_EVENT = "termpulse:native-keyboard";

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
    return { alive: false, reason: "当前处于浏览器预览模式" };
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
    return { available: false, biometryType: null, error: "仅原生移动端支持生物识别" };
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
      cancelTitle: "取消",
      title: "TermPulse 安全验证",
      subtitle: "验证身份以继续访问加密凭据",
    });
    return true;
  } catch {
    return false;
  }
}
