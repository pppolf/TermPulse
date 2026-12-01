import { onBeforeUnmount, onMounted, ref } from "vue";
import { sessionProbe, type SessionProbeResult } from "@/api/mobile";
import type { SessionTab } from "@/stores/sessions";

export interface MobileLifecycleOptions {
  getTabs: () => SessionTab[];
  shouldAutoProbe: () => boolean;
  onSessionDropped?: (tab: SessionTab, reason: string) => void;
  onResumeAfterLongBackground?: (elapsedMs: number) => void | Promise<void>;
  probeFn?: (sessionId: string, timeoutMs?: number) => Promise<SessionProbeResult>;
  resumeProbeThresholdMs?: number;
  longBackgroundMs?: number;
  onlineDebounceMs?: number;
}

/**
 * Pure lifecycle probe helper exported for deterministic unit testing (AC-10):
 * probes every connected session without ever altering `tab.draft`, transitions
 * unreachable sessions to `disconnected` with an explicit user-facing banner.
 */
export async function probeConnectedTabs(params: {
  tabs: SessionTab[];
  probeFn: (sessionId: string, timeoutMs?: number) => Promise<SessionProbeResult>;
  onSessionDropped?: (tab: SessionTab, reason: string) => void;
}): Promise<number> {
  const connectedTabs = params.tabs.filter(
    (t) => t.state === "connected" && Boolean(t.sessionId),
  );
  if (connectedTabs.length === 0) {
    return 0;
  }

  let droppedCount = 0;
  await Promise.all(
    connectedTabs.map(async (tab) => {
      const sid = tab.sessionId;
      if (!sid) {
        return;
      }
      try {
        const res = await params.probeFn(sid, 3000);
        // Only update if this tab still holds the exact same sessionId
        if (tab.sessionId !== sid) {
          return;
        }
        if (!res.alive) {
          droppedCount += 1;
          const reason =
            res.reason || "网络切换或后台休眠导致连接已断开";
          tab.state = "disconnected";
          tab.sessionId = null;
          tab.isAlternateScreen = false;
          tab.errorBanner = `${reason}（命令草稿已完整保留，点击重新连接将打开新会话）`;
          // Strictly preserve `tab.draft` — NEVER clear or auto-send!
          params.onSessionDropped?.(tab, reason);
        }
      } catch {
        // Ignore transient IPC probe errors
      }
    }),
  );
  return droppedCount;
}

/**
 * Monitors mobile foreground/background transitions (`visibilitychange` / `pagehide`)
 * and network handoffs (`offline` / `online`), probing live SSH connections so half-open
 * sockets are surfaced immediately with drafts intact (AC-10).
 */
export function useMobileLifecycle(options: MobileLifecycleOptions) {
  const isProbing = ref(false);
  const lastResumeEvent = ref<string | null>(null);

  let hiddenAt: number | null = null;
  let onlineTimer: ReturnType<typeof setTimeout> | null = null;

  const probeFn = options.probeFn ?? sessionProbe;
  const resumeThresholdMs = options.resumeProbeThresholdMs ?? 1500;
  const longBackgroundMs = options.longBackgroundMs ?? 60_000;
  const onlineDebounceMs = options.onlineDebounceMs ?? 500;

  async function runProbe(trigger: "resume" | "online") {
    if (isProbing.value || !options.shouldAutoProbe()) {
      return;
    }
    isProbing.value = true;
    try {
      const dropped = await probeConnectedTabs({
        tabs: options.getTabs(),
        probeFn,
        onSessionDropped: options.onSessionDropped,
      });
      if (dropped > 0) {
        lastResumeEvent.value =
          trigger === "online"
            ? `网络恢复后检测到 ${dropped} 个会话已断开（草稿已保留）`
            : `返回前台后检测到 ${dropped} 个会话已断开（草稿已保留）`;
      }
    } finally {
      isProbing.value = false;
    }
  }

  function handleVisibilityChange() {
    if (typeof document === "undefined") {
      return;
    }
    if (document.visibilityState === "hidden") {
      hiddenAt = Date.now();
      return;
    }
    if (document.visibilityState === "visible") {
      const elapsed = hiddenAt !== null ? Date.now() - hiddenAt : 0;
      hiddenAt = null;
      if (elapsed >= longBackgroundMs) {
        void options.onResumeAfterLongBackground?.(elapsed);
      }
      if (elapsed >= resumeThresholdMs) {
        void runProbe("resume");
      }
    }
  }

  function handleOffline() {
    if (onlineTimer) {
      clearTimeout(onlineTimer);
      onlineTimer = null;
    }
    for (const tab of options.getTabs()) {
      if (tab.state === "connected") {
        tab.errorBanner =
          "当前设备网络已离线（命令草稿已保留），网络恢复后将自动检测连接状态。";
      }
    }
  }

  function handleOnline() {
    if (onlineTimer) {
      clearTimeout(onlineTimer);
    }
    onlineTimer = setTimeout(() => {
      onlineTimer = null;
      void runProbe("online");
    }, onlineDebounceMs);
  }

  onMounted(() => {
    if (typeof document !== "undefined") {
      document.addEventListener("visibilitychange", handleVisibilityChange);
    }
    if (typeof window !== "undefined") {
      window.addEventListener("offline", handleOffline);
      window.addEventListener("online", handleOnline);
    }
  });

  onBeforeUnmount(() => {
    if (onlineTimer) {
      clearTimeout(onlineTimer);
      onlineTimer = null;
    }
    if (typeof document !== "undefined") {
      document.removeEventListener("visibilitychange", handleVisibilityChange);
    }
    if (typeof window !== "undefined") {
      window.removeEventListener("offline", handleOffline);
      window.removeEventListener("online", handleOnline);
    }
  });

  return {
    isProbing,
    lastResumeEvent,
    probeNow: () => runProbe("resume"),
  };
}
