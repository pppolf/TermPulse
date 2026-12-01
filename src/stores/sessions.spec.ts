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
});
