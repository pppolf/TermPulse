import { computed, nextTick, watch } from "vue";
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it } from "vitest";
import { useSessionsStore } from "./sessions";

describe("multi-tab session isolation (AC-05)", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it("keeps command drafts and SFTP directories strictly isolated across tabs", () => {
    const store = useSessionsStore();

    const tabA = store.createTab({
      title: "dev-01",
      hostId: "h-1",
      historyEnabled: true,
      connectRequest: {
        hostname: "127.0.0.1",
        port: 2221,
        username: "testuser",
        authType: "password",
      },
    });
    store.updateDraft(tabA.tabId, "git sta --short");
    tabA.sftpDir = "/srv/team docs";

    const tabB = store.createTab({
      title: "logs-02",
      hostId: "h-2",
      historyEnabled: false,
      connectRequest: {
        hostname: "127.0.0.1",
        port: 2222,
        username: "ops",
        authType: "password",
      },
    });
    expect(store.activeTabId).toBe(tabB.tabId);
    expect(store.activeTab?.draft).toBe("");
    expect(store.activeTab?.sftpDir).toBe("/");

    store.updateDraft(tabB.tabId, "tail -f /var/log/syslog");

    // Switching back to A restores A's half-written draft and SFTP directory untouched
    store.selectTab(tabA.tabId);
    expect(store.activeTab?.draft).toBe("git sta --short");
    expect(store.activeTab?.sftpDir).toBe("/srv/team docs");

    // Closing B keeps A selected cleanly
    store.removeTab(tabB.tabId);
    expect(store.tabs).toHaveLength(1);
    expect(store.activeTabId).toBe(tabA.tabId);
  });

  it("returns reactive Proxy from createTab so sessionId/state updates immediately trigger SFTP & monitor watchers", async () => {
    const store = useSessionsStore();
    const tab = store.createTab({
      title: "prod-web",
      hostId: "h-1",
      historyEnabled: false,
      connectRequest: {
        hostname: "127.0.0.1",
        port: 2221,
        username: "root",
        authType: "password",
      },
    });

    const isReady = computed(
      () => Boolean(store.activeTab?.sessionId && store.activeTab.state === "connected"),
    );
    const observed: Array<[string | null, string]> = [];
    watch(
      () => [store.activeTab?.sessionId ?? null, store.activeTab?.state ?? "disconnected"] as const,
      ([sid, state]) => {
        observed.push([sid, state]);
      },
      { immediate: true },
    );

    expect(isReady.value).toBe(false);

    tab.state = "connected";
    await nextTick();
    expect(isReady.value).toBe(false);

    tab.sessionId = "sess-123";
    await nextTick();
    expect(isReady.value).toBe(true);
    expect(observed[observed.length - 1]).toEqual(["sess-123", "connected"]);
  });

  it("manages split panes inside workspaces, adjacent focus, zoom, and safe broadcast filtering", () => {
    const store = useSessionsStore();
    const baseReq = {
      hostname: "10.0.0.1",
      port: 22,
      username: "ops",
      authType: "password" as const,
    };

    const pane1 = store.createTab({
      title: "web-01",
      hostId: "h-1",
      historyEnabled: true,
      connectRequest: baseReq,
    });
    expect(store.workspaces).toHaveLength(1);

    const pane2 = store.createSplitPane(pane1.tabId, "horizontal", {
      title: "web-02",
      hostId: "h-2",
      historyEnabled: true,
      connectRequest: { ...baseReq, hostname: "10.0.0.2" },
    })!;
    expect(store.workspaces).toHaveLength(1);
    expect(store.activeTabId).toBe(pane2.tabId);

    const pane3 = store.createSplitPane(pane2.tabId, "vertical", {
      title: "db-01",
      hostId: "h-3",
      historyEnabled: false,
      connectRequest: { ...baseReq, hostname: "10.0.0.3" },
    })!;

    // Adjacent focus navigation moves cleanly across nested splits
    expect(store.focusAdjacentPane("up")).toBe(pane2.tabId);
    expect(store.focusAdjacentPane("left")).toBe(pane1.tabId);
    expect(store.activeTabId).toBe(pane1.tabId);

    // Broadcast fans out to connected panes while skipping non-focused Alternate Screen panes
    pane1.state = "connected";
    pane1.sessionId = "s1";
    pane2.state = "connected";
    pane2.sessionId = "s2";
    pane2.isAlternateScreen = true; // e.g., running vim
    pane3.state = "connected";
    pane3.sessionId = "s3";

    expect(store.toggleBroadcast()).toBe(true);
    const fanout = store.getInputTargetTabs(pane1.tabId);
    expect(fanout.isBroadcast).toBe(true);
    expect(fanout.skippedAlternateCount).toBe(1);
    expect(fanout.targets.map((t) => t.tabId)).toEqual([pane1.tabId, pane3.tabId]);

    // Zoom toggle & closing panes collapses workspace and auto-disables broadcast when 1 pane left
    expect(store.toggleZoomPane(pane1.tabId)).toBe(pane1.tabId);
    expect(store.toggleZoomPane(pane1.tabId)).toBeNull();

    store.removeTab(pane2.tabId);
    store.removeTab(pane3.tabId);
    expect(store.workspaces).toHaveLength(1);
    expect(store.activeWorkspace?.broadcastEnabled).toBe(false);
    expect(store.activeTabId).toBe(pane1.tabId);
  });
});
