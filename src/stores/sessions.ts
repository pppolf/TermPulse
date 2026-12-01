import { computed, ref } from "vue";
import { defineStore } from "pinia";
import type { HostEnvColor } from "@/types/host";
import type {
  ConnectRequest,
  HostKeyChallenge,
  KeyboardInteractiveChallenge,
  ServerTelemetry,
  SessionState,
  TelemetrySamplePoint,
  TmuxSessionInfo,
} from "@/types/session";
import {
  collectLeafTabIds,
  computePaneRects,
  containsLeaf,
  createLeaf,
  findAdjacentPane,
  removeLeaf,
  splitLeaf,
  updateSplitRatio,
  type FocusDirection,
  type PaneNode,
  type SplitDirection,
} from "@/utils/paneTree";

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
  telemetryHistory: TelemetrySamplePoint[];
  tmuxAvailable: boolean;
  tmuxSessions: TmuxSessionInfo[];
  tmuxBannerDismissed: boolean;
  shellIntegrated: boolean;
  lastExitCode: number | null;
  lastCommandText: string | null;
  envColor: HostEnvColor;
  startupCommand: string;
  autoReconnect: boolean;
}

export interface WorkspaceGroup {
  workspaceId: string;
  root: PaneNode;
  focusedTabId: string;
  zoomedTabId: string | null;
  broadcastEnabled: boolean;
}

export interface PendingTabHostKeyPrompt {
  tabId: string;
  challengeId: string;
  challenge: HostKeyChallenge;
}

export interface PendingTabAuthPrompt {
  tabId: string;
  challengeId: string;
  challenge: KeyboardInteractiveChallenge;
}

export interface CreateTabParams {
  title: string;
  hostId: string | null;
  connectRequest: ConnectRequest;
  historyEnabled: boolean;
  envColor?: HostEnvColor;
  startupCommand?: string;
  autoReconnect?: boolean;
}

export const MAX_PANES_PER_WORKSPACE = 8;

let tabCounter = 0;
let workspaceCounter = 0;

export const useSessionsStore = defineStore("sessions", () => {
  const tabs = ref<SessionTab[]>([]);
  const workspaces = ref<WorkspaceGroup[]>([]);
  const activeWorkspaceId = ref<string | null>(null);
  const activeTabId = ref<string | null>(null);
  const pendingPrompt = ref<PendingTabHostKeyPrompt | null>(null);
  const pendingKbdAuthPrompt = ref<PendingTabAuthPrompt | null>(null);

  const activeWorkspace = computed(
    () =>
      workspaces.value.find((w) => w.workspaceId === activeWorkspaceId.value) ??
      null,
  );

  const activeTab = computed(
    () => tabs.value.find((t) => t.tabId === activeTabId.value) ?? null,
  );

  function buildSessionTab(params: CreateTabParams): SessionTab {
    tabCounter += 1;
    const raw: SessionTab = {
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
      telemetryHistory: [],
      tmuxAvailable: false,
      tmuxSessions: [],
      tmuxBannerDismissed: false,
      shellIntegrated: false,
      lastExitCode: null,
      lastCommandText: null,
      envColor: params.envColor ?? "",
      startupCommand: params.startupCommand ?? "",
      autoReconnect: params.autoReconnect ?? false,
    };
    tabs.value.push(raw);
    // Return reactive Proxy stored inside `tabs.value` so downstream mutations trigger watchers.
    return tabs.value[tabs.value.length - 1];
  }

  function findWorkspaceByTabId(tabId: string): WorkspaceGroup | undefined {
    return workspaces.value.find((w) => containsLeaf(w.root, tabId));
  }

  function getWorkspace(workspaceId: string): WorkspaceGroup | undefined {
    return workspaces.value.find((w) => w.workspaceId === workspaceId);
  }

  function getWorkspaceTabIds(workspaceId: string): string[] {
    const ws = getWorkspace(workspaceId);
    return ws ? collectLeafTabIds(ws.root) : [];
  }

  function getWorkspaceTabs(workspaceId: string): SessionTab[] {
    const ids = getWorkspaceTabIds(workspaceId);
    const list: SessionTab[] = [];
    for (const id of ids) {
      const found = tabs.value.find((t) => t.tabId === id);
      if (found) {
        list.push(found);
      }
    }
    return list;
  }

  function createTab(params: CreateTabParams): SessionTab {
    const tab = buildSessionTab(params);
    workspaceCounter += 1;
    const ws: WorkspaceGroup = {
      workspaceId: `ws-${Date.now()}-${workspaceCounter}`,
      root: createLeaf(tab.tabId),
      focusedTabId: tab.tabId,
      zoomedTabId: null,
      broadcastEnabled: false,
    };
    workspaces.value.push(ws);
    activeWorkspaceId.value = ws.workspaceId;
    activeTabId.value = tab.tabId;
    return tab;
  }

  /**
   * Splits `targetTabId` inside its workspace in `direction` ("horizontal" = left|right,
   * "vertical" = top/bottom) and returns the newly created reactive `SessionTab`.
   * Returns `null` if the workspace already reached `MAX_PANES_PER_WORKSPACE`.
   */
  function createSplitPane(
    targetTabId: string,
    direction: SplitDirection,
    params: CreateTabParams,
  ): SessionTab | null {
    const ws = findWorkspaceByTabId(targetTabId) ?? activeWorkspace.value;
    if (!ws) {
      return createTab(params);
    }
    const existingIds = collectLeafTabIds(ws.root);
    if (existingIds.length >= MAX_PANES_PER_WORKSPACE) {
      return null;
    }

    const anchorTabId = containsLeaf(ws.root, targetTabId)
      ? targetTabId
      : ws.focusedTabId;
    const newTab = buildSessionTab(params);
    ws.root = splitLeaf(ws.root, anchorTabId, newTab.tabId, direction);
    ws.zoomedTabId = null;
    ws.focusedTabId = newTab.tabId;
    activeWorkspaceId.value = ws.workspaceId;
    activeTabId.value = newTab.tabId;
    return newTab;
  }

  function selectTab(tabId: string) {
    if (!tabs.value.some((t) => t.tabId === tabId)) {
      return;
    }
    const ws = findWorkspaceByTabId(tabId);
    if (ws) {
      ws.focusedTabId = tabId;
      if (ws.zoomedTabId && ws.zoomedTabId !== tabId) {
        ws.zoomedTabId = tabId;
      }
      activeWorkspaceId.value = ws.workspaceId;
    }
    activeTabId.value = tabId;
  }

  function selectWorkspace(workspaceId: string) {
    const ws = getWorkspace(workspaceId);
    if (!ws) {
      return;
    }
    activeWorkspaceId.value = ws.workspaceId;
    const leafIds = collectLeafTabIds(ws.root);
    const target = leafIds.includes(ws.focusedTabId)
      ? ws.focusedTabId
      : leafIds[0] ?? null;
    if (target) {
      ws.focusedTabId = target;
      activeTabId.value = target;
    }
  }

  function removeTab(tabId: string) {
    const idx = tabs.value.findIndex((t) => t.tabId === tabId);
    if (idx === -1) {
      return;
    }
    tabs.value.splice(idx, 1);

    if (pendingPrompt.value?.tabId === tabId) {
      pendingPrompt.value = null;
    }
    if (pendingKbdAuthPrompt.value?.tabId === tabId) {
      pendingKbdAuthPrompt.value = null;
    }

    const wsIdx = workspaces.value.findIndex((w) => containsLeaf(w.root, tabId));
    if (wsIdx === -1) {
      if (activeTabId.value === tabId) {
        const next = tabs.value[idx] ?? tabs.value[idx - 1] ?? null;
        activeTabId.value = next ? next.tabId : null;
      }
      return;
    }

    const ws = workspaces.value[wsIdx];
    const prevOrder = collectLeafTabIds(ws.root);
    const removedPos = prevOrder.indexOf(tabId);
    const nextRoot = removeLeaf(ws.root, tabId);

    if (nextRoot === null) {
      workspaces.value.splice(wsIdx, 1);
      if (activeWorkspaceId.value === ws.workspaceId) {
        const nextWs = workspaces.value[wsIdx] ?? workspaces.value[wsIdx - 1] ?? null;
        activeWorkspaceId.value = nextWs ? nextWs.workspaceId : null;
        activeTabId.value = nextWs ? nextWs.focusedTabId : null;
      }
      return;
    }

    ws.root = nextRoot;
    const remaining = collectLeafTabIds(nextRoot);
    if (remaining.length <= 1) {
      ws.broadcastEnabled = false;
      ws.zoomedTabId = null;
    } else if (ws.zoomedTabId === tabId) {
      ws.zoomedTabId = null;
    }

    if (ws.focusedTabId === tabId || !remaining.includes(ws.focusedTabId)) {
      const fallback =
        remaining[Math.min(Math.max(0, removedPos), remaining.length - 1)] ??
        remaining[0];
      ws.focusedTabId = fallback;
    }

    if (activeWorkspaceId.value === ws.workspaceId) {
      activeTabId.value = ws.focusedTabId;
    }
  }

  function removeWorkspace(workspaceId: string): string[] {
    const wsIdx = workspaces.value.findIndex((w) => w.workspaceId === workspaceId);
    if (wsIdx === -1) {
      return [];
    }
    const ws = workspaces.value[wsIdx];
    const leafIds = collectLeafTabIds(ws.root);
    const leafSet = new Set(leafIds);

    tabs.value = tabs.value.filter((t) => !leafSet.has(t.tabId));
    if (pendingPrompt.value && leafSet.has(pendingPrompt.value.tabId)) {
      pendingPrompt.value = null;
    }
    if (pendingKbdAuthPrompt.value && leafSet.has(pendingKbdAuthPrompt.value.tabId)) {
      pendingKbdAuthPrompt.value = null;
    }

    workspaces.value.splice(wsIdx, 1);
    if (activeWorkspaceId.value === workspaceId) {
      const nextWs = workspaces.value[wsIdx] ?? workspaces.value[wsIdx - 1] ?? null;
      activeWorkspaceId.value = nextWs ? nextWs.workspaceId : null;
      activeTabId.value = nextWs ? nextWs.focusedTabId : null;
    }
    return leafIds;
  }

  function updateWorkspaceSplitRatio(
    workspaceId: string,
    splitId: string,
    ratio: number,
  ) {
    const ws = getWorkspace(workspaceId);
    if (!ws) {
      return;
    }
    ws.root = updateSplitRatio(ws.root, splitId, ratio);
  }

  function toggleBroadcast(workspaceId?: string): boolean {
    const ws = workspaceId ? getWorkspace(workspaceId) : activeWorkspace.value;
    if (!ws) {
      return false;
    }
    if (collectLeafTabIds(ws.root).length <= 1) {
      ws.broadcastEnabled = false;
      return false;
    }
    ws.broadcastEnabled = !ws.broadcastEnabled;
    return ws.broadcastEnabled;
  }

  function toggleZoomPane(tabId?: string): string | null {
    const targetId = tabId ?? activeTabId.value;
    if (!targetId) {
      return null;
    }
    const ws = findWorkspaceByTabId(targetId);
    if (!ws || collectLeafTabIds(ws.root).length <= 1) {
      return null;
    }
    ws.zoomedTabId = ws.zoomedTabId === targetId ? null : targetId;
    return ws.zoomedTabId;
  }

  function focusAdjacentPane(dir: FocusDirection): string | null {
    const ws = activeWorkspace.value;
    if (!ws || ws.zoomedTabId) {
      return null;
    }
    const rects = computePaneRects(ws.root);
    if (rects.length <= 1) {
      return null;
    }
    const nextTabId = findAdjacentPane(rects, ws.focusedTabId, dir);
    if (nextTabId) {
      selectTab(nextTabId);
    }
    return nextTabId;
  }

  /**
   * Resolves target tabs for terminal / command-bar input.
   * When broadcast is active in `sourceTabId`'s workspace, returns all connected panes in that
   * workspace except non-source panes currently inside an Alternate Screen full-screen app
   * (`vim`/`top`/`htop`), preventing accidental corruption of full-screen editors.
   */
  function getInputTargetTabs(sourceTabId: string): {
    targets: SessionTab[];
    isBroadcast: boolean;
    skippedAlternateCount: number;
  } {
    const source = getTab(sourceTabId);
    if (!source) {
      return { targets: [], isBroadcast: false, skippedAlternateCount: 0 };
    }
    const ws = findWorkspaceByTabId(sourceTabId);
    if (!ws || !ws.broadcastEnabled) {
      return {
        targets: source.state === "connected" && source.sessionId ? [source] : [],
        isBroadcast: false,
        skippedAlternateCount: 0,
      };
    }

    const wsTabs = getWorkspaceTabs(ws.workspaceId);
    const targets: SessionTab[] = [];
    let skippedAlternateCount = 0;
    for (const t of wsTabs) {
      if (!t.sessionId || t.state !== "connected") {
        continue;
      }
      if (t.tabId !== sourceTabId && t.isAlternateScreen) {
        skippedAlternateCount += 1;
        continue;
      }
      targets.push(t);
    }
    return {
      targets,
      isBroadcast: true,
      skippedAlternateCount,
    };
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
    workspaces,
    activeWorkspaceId,
    activeWorkspace,
    activeTabId,
    activeTab,
    pendingPrompt,
    pendingKbdAuthPrompt,
    createTab,
    createSplitPane,
    selectTab,
    selectWorkspace,
    removeTab,
    removeWorkspace,
    findWorkspaceByTabId,
    getWorkspace,
    getWorkspaceTabIds,
    getWorkspaceTabs,
    updateWorkspaceSplitRatio,
    toggleBroadcast,
    toggleZoomPane,
    focusAdjacentPane,
    getInputTargetTabs,
    getTab,
    updateDraft,
  };
});
