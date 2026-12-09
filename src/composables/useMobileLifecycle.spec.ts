import { describe, expect, it, vi } from "vitest";
import { t } from "@/i18n";
import type { SessionTab } from "@/stores/sessions";
import { probeConnectedTabs } from "./useMobileLifecycle";

function makeTab(overrides: Partial<SessionTab> = {}): SessionTab {
  return {
    tabId: "tab-1",
    title: "prod-api",
    hostId: "host-1",
    hostname: "10.0.0.10",
    port: 22,
    username: "ops",
    connectRequest: {
      hostname: "10.0.0.10",
      port: 22,
      username: "ops",
      authType: "password",
    },
    sessionId: "sess-1",
    state: "connected",
    isReconnectSession: false,
    isAlternateScreen: false,
    draft: "systemctl restart nginx",
    historyEnabled: true,
    skipHistoryOnce: false,
    errorBanner: null,
    sftpDir: "/var/log",
    homeDir: "/home/ops",
    remoteCwd: "/var/log",
    followTerminalCwd: true,
    sftpAvailable: true,
    sftpError: null,
    telemetry: null,
    telemetryError: null,
    telemetryHistory: [],
    tmuxAvailable: false,
    tmuxSessions: [],
    tmuxBannerDismissed: false,
    shellIntegrated: false,
    lastExitCode: null,
    lastCommandText: null,
    envColor: "",
    startupCommand: "",
    autoReconnect: false,
    ...overrides,
  };
}

describe("useMobileLifecycle AC-10 background/weak-network session probe", () => {
  it("marks dead sessions disconnected while strictly preserving command draft", async () => {
    const tabDead = makeTab({
      tabId: "tab-dead",
      sessionId: "sess-dead",
      draft: "kubectl rollout restart deploy/api",
      isAlternateScreen: true,
    });
    const tabAlive = makeTab({
      tabId: "tab-alive",
      sessionId: "sess-alive",
      draft: "git status",
    });
    const tabAlreadyOff = makeTab({
      tabId: "tab-off",
      sessionId: null,
      state: "disconnected",
      draft: "tail -f /var/log/syslog",
    });

    const onDropped = vi.fn();
    const probeFn = vi.fn(async (sid: string) =>
      sid === "sess-dead"
        ? { alive: false, reason: "网络切换导致 SSH 连接中断" }
        : { alive: true, reason: null },
    );

    const dropped = await probeConnectedTabs({
      tabs: [tabDead, tabAlive, tabAlreadyOff],
      probeFn,
      onSessionDropped: onDropped,
    });

    expect(dropped).toBe(1);
    expect(probeFn).toHaveBeenCalledTimes(2);

    // Dead tab transitioned cleanly, draft preserved untouched
    expect(tabDead.state).toBe("disconnected");
    expect(tabDead.sessionId).toBeNull();
    expect(tabDead.isAlternateScreen).toBe(false);
    expect(tabDead.draft).toBe("kubectl rollout restart deploy/api");
    expect(tabDead.errorBanner).toBe(
      t("mobile.droppedBanner", { reason: "网络切换导致 SSH 连接中断" }),
    );
    expect(onDropped).toHaveBeenCalledWith(tabDead, "网络切换导致 SSH 连接中断");

    // Alive tab stays connected with draft untouched
    expect(tabAlive.state).toBe("connected");
    expect(tabAlive.sessionId).toBe("sess-alive");
    expect(tabAlive.draft).toBe("git status");

    // Already disconnected tab is skipped and keeps its draft
    expect(tabAlreadyOff.draft).toBe("tail -f /var/log/syslog");
  });

  it("ignores stale probe result if user already reconnected a new sessionId", async () => {
    const tab = makeTab({ sessionId: "sess-old", draft: "ls -la" });
    const dropped = await probeConnectedTabs({
      tabs: [tab],
      probeFn: async () => {
        // Simulate user clicking reconnect before probe completes
        tab.sessionId = "sess-new";
        tab.state = "connected";
        tab.isReconnectSession = true;
        return { alive: false, reason: "stale" };
      },
    });

    expect(dropped).toBe(0);
    expect(tab.state).toBe("connected");
    expect(tab.sessionId).toBe("sess-new");
    expect(tab.draft).toBe("ls -la");
  });
});
