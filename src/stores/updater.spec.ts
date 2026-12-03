import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NATIVE_UPDATE_EVENT } from "@/api/mobile";
import { useUpdaterStore } from "./updater";

class FakeEventTarget {
  private listeners = new Map<string, Set<(event: Event) => void>>();

  addEventListener(type: string, listener: (event: Event) => void) {
    let bucket = this.listeners.get(type);
    if (!bucket) {
      bucket = new Set();
      this.listeners.set(type, bucket);
    }
    bucket.add(listener);
  }

  dispatchEvent(event: { type: string; detail?: unknown }) {
    const bucket = this.listeners.get(event.type);
    if (!bucket) {
      return;
    }
    for (const listener of bucket) {
      listener(event as unknown as Event);
    }
  }
}

describe("Android native updater event handling", () => {
  let fakeWindow: FakeEventTarget & {
    TermPulseNative?: Record<string, unknown>;
    setTimeout: typeof setTimeout;
    clearTimeout: typeof clearTimeout;
  };

  const originalNavigatorDescriptor = Object.getOwnPropertyDescriptor(
    globalThis,
    "navigator",
  );

  beforeEach(() => {
    setActivePinia(createPinia());
    fakeWindow = Object.assign(new FakeEventTarget(), {
      TermPulseNative: {
        supportsNativeUpdater: () => true,
        checkForUpdate: vi.fn(),
        downloadAndInstallUpdate: vi.fn(),
      },
      setTimeout,
      clearTimeout,
    });
    (globalThis as { window?: unknown }).window = fakeWindow;
    Object.defineProperty(globalThis, "navigator", {
      configurable: true,
      value: { userAgent: "Mozilla/5.0 (Linux; Android 14; Pixel 8)" },
    });
  });

  afterEach(() => {
    delete (globalThis as { window?: unknown }).window;
    if (originalNavigatorDescriptor) {
      Object.defineProperty(globalThis, "navigator", originalNavigatorDescriptor);
    } else {
      delete (globalThis as { navigator?: unknown }).navigator;
    }
  });

  it("captures signature_mismatch errorCode from AndroidUpdater and clears it on retry", async () => {
    const store = useUpdaterStore();
    await store.ensurePlatformInfo();
    store.androidUpdate = {
      downloadUrl: "https://yanghyy.com/termpulse/releases/v1.2.2/TermPulse_1.2.2_android_arm64.apk",
      fileName: "TermPulse_1.2.2_android_arm64.apk",
      size: 12_345_678,
      sha256: "a".repeat(64),
      source: "mirror",
    };

    await store.installUpdate();
    expect(store.status).toBe("downloading");
    expect(store.errorCode).toBeNull();

    fakeWindow.dispatchEvent({
      type: NATIVE_UPDATE_EVENT,
      detail: {
        type: "error",
        code: "signature_mismatch",
        error: "签名证书不一致，请先导出加密配置包后卸载重装。",
      },
    });

    expect(store.status).toBe("error");
    expect(store.errorCode).toBe("signature_mismatch");
    expect(store.errorMessage).toContain("签名证书不一致");

    fakeWindow.dispatchEvent({
      type: NATIVE_UPDATE_EVENT,
      detail: {
        type: "download_started",
        totalBytes: 12_345_678,
      },
    });

    expect(store.status).toBe("downloading");
    expect(store.errorCode).toBeNull();
    expect(store.errorMessage).toBeNull();
  });
});
