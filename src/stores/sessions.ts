import { computed, ref } from "vue";
import { defineStore } from "pinia";
import type {
  ConnectRequest,
  HostKeyChallenge,
  ServerTelemetry,
  SessionState,
} from "@/types/session";

export interface SessionTab {
  tabId: string;
  title: string;
  hostId: string | null;
  hostname: string;
  port: number;
  username: string;
  connectRequest: ConnectRequest;
  sessionId: string | null;
  state: SessionState;
  isReconnectSession: boolean;
  isAlternateScreen: boolean;
  draft: string;
  historyEnabled: boolean;
  skipHistoryOnce: boolean;
  errorBanner: string | null;
  sftpDir: string;
  homeDir: string | null;
  remoteCwd: string | null;
  followTerminalCwd: boolean;
  sftpAvailable: boolean;
  sftpError: string | null;
  telemetry: ServerTelemetry | null;
  telemetryError: string | null;
}

export interface PendingTabHostKeyPrompt {
  tabId: string;
  challengeId: string;
  challenge: HostKeyChallenge;
}

let tabCounter = 0;

export const useSessionsStore = defineStore("sessions", () => {
  const tabs = ref<SessionTab[]>([]);
  const activeTabId = ref<string | null>(null);
  const pendingPrompt = ref<PendingTabHostKeyPrompt | null>(null);

  const activeTab = computed(
    () => tabs.value.find((t) => t.tabId === activeTabId.value) ?? null,
  );

  function createTab(params: {
    title: string;
    hostId: string | null;
    connectRequest: ConnectRequest;
    historyEnabled: boolean;
  }): SessionTab {
    tabCounter += 1;
    const tab: SessionTab = {
      tabId: `tab-${Date.now()}-${tabCounter}`,
      title: params.title,
      hostId: params.hostId,
      hostname: params.connectRequest.hostname,
      port: params.connectRequest.port,
      username: params.connectRequest.username,
      connectRequest: { ...params.connectRequest },
      sessionId: null,
      state: "disconnected",
      isReconnectSession: false,
      isAlternateScreen: false,
      draft: "",
      historyEnabled: params.historyEnabled,
      skipHistoryOnce: false,
      errorBanner: null,
      sftpDir: "/",
      homeDir: null,
      remoteCwd: null,
      followTerminalCwd: true,
      sftpAvailable: true,
      sftpError: null,
      telemetry: null,
      telemetryError: null,
    };
    tabs.value.push(tab);
    activeTabId.value = tab.tabId;
    // Return the reactive Proxy stored inside `tabs.value`, never the raw object,
    // so downstream mutations like `tab.sessionId = ...` always trigger Vue watchers.
    return tabs.value[tabs.value.length - 1];
  }

  function selectTab(tabId: string) {
    if (tabs.value.some((t) => t.tabId === tabId)) {
      activeTabId.value = tabId;
    }
  }

  function removeTab(tabId: string) {
    const idx = tabs.value.findIndex((t) => t.tabId === tabId);
    if (idx === -1) {
      return;
    }
    tabs.value.splice(idx, 1);
    if (activeTabId.value === tabId) {
      const next = tabs.value[idx] ?? tabs.value[idx - 1] ?? null;
      activeTabId.value = next ? next.tabId : null;
    }
    if (pendingPrompt.value?.tabId === tabId) {
      pendingPrompt.value = null;
    }
  }

  function getTab(tabId: string): SessionTab | undefined {
    return tabs.value.find((t) => t.tabId === tabId);
  }

  function updateDraft(tabId: string, draft: string) {
    const tab = getTab(tabId);
    if (tab) {
      tab.draft = draft;
    }
  }

  return {
    tabs,
    activeTabId,
    activeTab,
    pendingPrompt,
    createTab,
    selectTab,
    removeTab,
    getTab,
    updateDraft,
  };
});
