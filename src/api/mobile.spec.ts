import { afterEach, describe, expect, it, vi } from "vitest";
import {
  extractUploadFileName,
  isNewerSemver,
  parseNativeKeyboardState,
  resolveAndroidManifestUrl,
  syncNativeKeepAlive,
} from "./mobile";

describe("mobile updater version & manifest helpers", () => {
  it("compares semver strings accurately with or without v prefix", () => {
    expect(isNewerSemver("1.1.2", "1.1.1")).toBe(true);
    expect(isNewerSemver("v1.2.0", "1.1.9")).toBe(true);
    expect(isNewerSemver("v2.0.0", "v1.9.9")).toBe(true);
    expect(isNewerSemver("1.1.1", "1.1.1")).toBe(false);
    expect(isNewerSemver("1.1.0", "1.1.1")).toBe(false);
    expect(isNewerSemver("1.2.0", "1.2.0-beta.1")).toBe(true);
    expect(isNewerSemver("1.2.0-beta.1", "1.2.0")).toBe(false);
  });

  it("resolves relative downloads.json URLs against the download portal", () => {
    expect(
      resolveAndroidManifestUrl("./releases/v1.1.2/TermPulse_1.1.2_android_arm64.apk"),
    ).toBe("https://yanghyy.com/termpulse/releases/v1.1.2/TermPulse_1.1.2_android_arm64.apk");
    expect(
      resolveAndroidManifestUrl("https://github.com/pppolf/TermPulse/releases/download/v1.1.2/app.apk"),
    ).toBe("https://github.com/pppolf/TermPulse/releases/download/v1.1.2/app.apk");
  });
});

describe("native keyboard state parsing", () => {
  it("accepts the JSON string returned by the Android bridge", () => {
    expect(parseNativeKeyboardState('{"visible":true,"height":312}')).toEqual({
      visible: true,
      height: 312,
    });
  });

  it("accepts CustomEvent detail objects and clamps bad heights", () => {
    expect(parseNativeKeyboardState({ visible: false, height: -4 })).toEqual({
      visible: false,
      height: 0,
    });
  });

  it("rejects malformed payloads", () => {
    expect(parseNativeKeyboardState("not json")).toBeNull();
    expect(parseNativeKeyboardState({ height: 10 })).toBeNull();
    expect(parseNativeKeyboardState(null)).toBeNull();
  });
});

describe("mobile URI filename extraction", () => {
  it("extracts plain Windows and POSIX filenames cleanly", () => {
    expect(extractUploadFileName("C:\\Users\\demo\\nginx.conf")).toBe("nginx.conf");
    expect(extractUploadFileName("/home/dev/deploy script.sh")).toBe("deploy script.sh");
  });

  it("decodes Android SAF content:// URIs with raw: and primary: document IDs", () => {
    expect(
      extractUploadFileName(
        "content://com.android.providers.downloads.documents/document/raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2Fdocker-compose.yml",
      ),
    ).toBe("docker-compose.yml");
    expect(
      extractUploadFileName(
        "content://com.android.externalstorage.documents/document/primary%3ADocuments%2Fmy%20key.pem",
      ),
    ).toBe("my key.pem");
  });

  it("decodes iOS file:// URLs with spaces and query parameters", () => {
    expect(
      extractUploadFileName("file:///private/var/mobile/Containers/Shared/app%20config.json?foo=1"),
    ).toBe("app config.json");
  });

  it("falls back safely on empty or root paths", () => {
    expect(extractUploadFileName("")).toBe("upload");
    expect(extractUploadFileName("/")).toBe("upload");
  });
});

describe("Android KeepAlive native bridge sync", () => {
  afterEach(() => {
    delete (globalThis as { window?: unknown }).window;
  });

  it("returns false cleanly when TermPulseNative bridge is absent", () => {
    expect(syncNativeKeepAlive(true, 2)).toBe(false);
  });

  it("forwards enabled state and clamped connected session count to TermPulseNative", () => {
    const setKeepAliveActive = vi.fn();
    (globalThis as { window?: unknown }).window = {
      TermPulseNative: { setKeepAliveActive },
    };

    expect(syncNativeKeepAlive(true, 3)).toBe(true);
    expect(setKeepAliveActive).toHaveBeenLastCalledWith(true, 3);

    // Disabling setting stops service even if sessions are connected
    expect(syncNativeKeepAlive(false, 3)).toBe(true);
    expect(setKeepAliveActive).toHaveBeenLastCalledWith(false, 0);

    // Zero or negative connected sessions stops service even if setting is enabled
    expect(syncNativeKeepAlive(true, 0)).toBe(true);
    expect(setKeepAliveActive).toHaveBeenLastCalledWith(false, 0);
    expect(syncNativeKeepAlive(true, -2)).toBe(true);
    expect(setKeepAliveActive).toHaveBeenLastCalledWith(false, 0);
  });
});
