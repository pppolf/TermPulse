<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { portForwardListActive } from "@/api/forwards";
import { isTauriRuntime } from "@/api/health";
import { vaultLock } from "@/api/hosts";
import {
  fetchPlatformInfo,
  promptBiometricAuth,
  syncNativeKeepAlive,
  syncNativeSystemBars,
} from "@/api/mobile";
import { sessionDisconnect } from "@/api/session";
import { useMobileLifecycle } from "@/composables/useMobileLifecycle";
import { useMobileViewport } from "@/composables/useMobileViewport";
import { useSessionManager } from "@/composables/useSessionManager";
import { useAppStore } from "@/stores/app";
import { useHostsStore } from "@/stores/hosts";
import {
  MAX_PANES_PER_WORKSPACE,
  useSessionsStore,
  type SessionTab,
  type WorkspaceGroup,
} from "@/stores/sessions";
import { useTransfersStore } from "@/stores/transfers";
import { useUpdaterStore } from "@/stores/updater";
import { HOST_ENV_COLOR_META, type HostConfig } from "@/types/host";
import type { PaletteItem } from "@/utils/commandPalette";
import {
  encodeAuxKey,
  toggleModifierMode,
  type MobileAuxKeyId,
  type StickyModifierState,
} from "@/utils/mobileKeys";

import HostSidebar from "@/components/hosts/HostSidebar.vue";
import HostEditorModal from "@/components/hosts/HostEditorModal.vue";
import CredentialsModal from "@/components/hosts/CredentialsModal.vue";
import ImportExportModal from "@/components/hosts/ImportExportModal.vue";
import SnippetsHistoryModal from "@/components/hosts/SnippetsHistoryModal.vue";
import SettingsModal from "@/components/hosts/SettingsModal.vue";
import QuickConnectModal from "@/components/hosts/QuickConnectModal.vue";
import HostKeyModal from "@/components/hosts/HostKeyModal.vue";
import KbdInteractiveModal from "@/components/hosts/KbdInteractiveModal.vue";
import KnownHostsModal from "@/components/hosts/KnownHostsModal.vue";
import VaultUnlockModal from "@/components/hosts/VaultUnlockModal.vue";
import PortForwardsModal from "@/components/hosts/PortForwardsModal.vue";
import AuthPromptModal from "@/components/hosts/AuthPromptModal.vue";
import SplitWorkspace from "@/components/terminal/SplitWorkspace.vue";
import CommandBar from "@/components/terminal/CommandBar.vue";
import TmuxBanner from "@/components/terminal/TmuxBanner.vue";
import CommandPaletteModal from "@/components/common/CommandPaletteModal.vue";
import { buildTmuxAttachCommand } from "@/api/session";
import FilePanel from "@/components/sftp/FilePanel.vue";
import ConflictModal from "@/components/sftp/ConflictModal.vue";
import RemoteFileEditorModal from "@/components/sftp/RemoteFileEditorModal.vue";
import UpdateModal from "@/components/hosts/UpdateModal.vue";
import MobileAuxBar from "@/components/mobile/MobileAuxBar.vue";
import MobileBottomNav from "@/components/mobile/MobileBottomNav.vue";
import MobileSessionSheet from "@/components/mobile/MobileSessionSheet.vue";
import MobileTopBar, { type MobileView } from "@/components/mobile/MobileTopBar.vue";
import {
  Cable,
  CircleAlert,
  CloudDownload,
  Columns2,
  Command,
  FileDown,
  FolderTree,
  Lock,
  Moon,
  PanelBottom,
  PanelLeft,
  Plus,
  Radio,
  RotateCw,
  Rows2,
  Search,
  ServerCog,
  ShieldCheck,
  Sparkles,
  SquareTerminal,
  Sun,
  Waypoints,
  X,
  Zap,
} from "@lucide/vue";

const appStore = useAppStore();
const hostsStore = useHostsStore();
const sessions = useSessionsStore();
const transfers = useTransfersStore();
const updaterStore = useUpdaterStore();
const { isMobileLayout, isKeyboardOpen, isOffline } = useMobileViewport();
let updateCheckTimer: ReturnType<typeof setTimeout> | null = null;

// Mobile touch layout navigation & sticky terminal modifiers
const mobileView = ref<MobileView>("hosts");
const sidebarMode = ref<"hosts" | "monitor">("hosts");
const mobileSessionSheetOpen = ref(false);
const stickyModifiers = ref<StickyModifierState>({ ctrl: "off", alt: "off" });

const activeTransferCount = computed(
  () => transfers.items.filter((t) => t.status === "running").length,
);

const showVaultBanner = computed(() =>
  Boolean(
    hostsStore.vault?.usingFallback &&
      (!hostsStore.vault.unlocked || hostsStore.vault.legacyKeyDetected),
  ),
);

function selectMobileView(view: MobileView) {
  mobileView.value = view;
  if (view === "hosts") {
    sidebarMode.value = "hosts";
  } else if (view === "monitor") {
    sidebarMode.value = "monitor";
  }
}

function handleToggleMobileCtrl(lock: boolean) {
  stickyModifiers.value = {
    ...stickyModifiers.value,
    ctrl: toggleModifierMode(stickyModifiers.value.ctrl, lock),
  };
}

function handleToggleMobileAlt(lock: boolean) {
  stickyModifiers.value = {
    ...stickyModifiers.value,
    alt: toggleModifierMode(stickyModifiers.value.alt, lock),
  };
}

function handleConsumeModifiers(consumed: { ctrl: boolean; alt: boolean }) {
  if (!consumed.ctrl && !consumed.alt) {
    return;
  }
  stickyModifiers.value = {
    ctrl: consumed.ctrl ? "off" : stickyModifiers.value.ctrl,
    alt: consumed.alt ? "off" : stickyModifiers.value.alt,
  };
}

function handleMobileAuxKey(key: MobileAuxKeyId) {
  const res = encodeAuxKey(key, stickyModifiers.value);
  if (res.consumedCtrl || res.consumedAlt) {
    handleConsumeModifiers({ ctrl: res.consumedCtrl, alt: res.consumedAlt });
  }
  if (res.payload) {
    sendTextToActiveTerminal(res.payload);
  }
}

const isMac =
  typeof navigator !== "undefined" &&
  /Mac|iPhone|iPad/i.test(navigator.userAgent);
const modKey = isMac ? "⌘" : "Ctrl";
const shortcutHints = {
  palette: [modKey, "K"],
  newTab: isMac ? ["⌘", "T"] : ["Ctrl", "Shift", "T"],
  closeTab: isMac ? ["⌘", "W"] : ["Ctrl", "Shift", "W"],
  switchTab: isMac ? ["⌘", "1-9"] : ["Alt", "1-9"],
  commandBar: [modKey, "/"],
  search: [modKey, "F"],
  splitRight: isMac ? ["⌘", "⇧", "D"] : ["Ctrl", "Shift", "D"],
  splitDown: isMac ? ["⌘", "⇧", "E"] : ["Ctrl", "Shift", "E"],
  broadcast: isMac ? ["⌘", "⇧", "B"] : ["Ctrl", "Shift", "B"],
};

const isDarkAppearance = computed(() => {
  if (appStore.appearance === "system") {
    return (
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-color-scheme: dark)").matches
    );
  }
  return appStore.appearance === "dark";
});

function toggleAppearance() {
  appStore.appearance = isDarkAppearance.value ? "light" : "dark";
}

// Android: keep the status / navigation bar strips in the app background colour.
watch(
  isDarkAppearance,
  (dark) => {
    void nextTick(() => syncNativeSystemBars(Boolean(dark)));
  },
  { immediate: true },
);

function stateBadgeVariant(tab: SessionTab): string {
  switch (tab.state) {
    case "connected":
      return "badge-success";
    case "disconnected":
      return "";
    default:
      return "badge-warn";
  }
}

const showSidebar = ref(true);
const showCommandBar = ref(true);
const showFilePanel = ref(true);
const filePanelHeight = ref(320);
const filePanelMaximized = ref(false);
const isResizingFilePanel = ref(false);
const workspaceColRef = ref<HTMLElement | null>(null);
const editingRemoteFile = ref<{ sessionId: string; remotePath: string } | null>(null);

function startResizeFilePanel(event: PointerEvent) {
  const col = workspaceColRef.value;
  if (!col) {
    return;
  }
  filePanelMaximized.value = false;
  isResizingFilePanel.value = true;
  const startY = event.clientY;
  const startHeight = filePanelHeight.value;
  const maxHeight = Math.max(240, Math.round(col.clientHeight * 0.78));

  const onMove = (ev: PointerEvent) => {
    const delta = startY - ev.clientY;
    filePanelHeight.value = Math.min(maxHeight, Math.max(180, startHeight + delta));
  };
  const onUp = () => {
    isResizingFilePanel.value = false;
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
}

function handleOpenRemoteEditor(remotePath: string) {
  const tab = activeTab.value;
  if (!tab || !tab.sessionId || tab.state !== "connected") {
    return;
  }
  editingRemoteFile.value = {
    sessionId: tab.sessionId,
    remotePath,
  };
}

// Modal visibility state
const hostEditorOpen = ref(false);
const editingHost = ref<HostConfig | null>(null);
const defaultGroupIdForNewHost = ref<string | null>(null);
const credentialsOpen = ref(false);
const importExportOpen = ref(false);
const snippetsOpen = ref(false);
const snippetInitialCommand = ref<string | undefined>(undefined);
const settingsOpen = ref(false);
const knownHostsOpen = ref(false);
const vaultOpen = ref(false);
const quickConnectOpen = ref(false);
const portForwardsOpen = ref(false);
const portForwardsTargetHost = ref<HostConfig | null>(null);
const activeForwardCount = ref(0);
const commandPaletteOpen = ref(false);
const closeConfirmDialogRef = ref<HTMLDialogElement | null>(null);
const closingConfirmed = ref(false);
let unlistenWindowClose: (() => void) | null = null;

function adjustTerminalFontSize(delta: number | "reset") {
  const cur = hostsStore.settings;
  const nextSize =
    delta === "reset"
      ? 14
      : Math.min(24, Math.max(11, cur.fontSize + delta));
  if (nextSize === cur.fontSize) {
    return;
  }
  void hostsStore.saveSettings({
    ...cur,
    fontSize: nextSize,
  });
}

async function confirmAndExitWindow() {
  closingConfirmed.value = true;
  closeConfirmDialogRef.value?.close();
  // Gracefully close active SSH sessions before exiting desktop window
  const connected = sessions.tabs.filter((t) => t.sessionId);
  await Promise.allSettled(
    connected.map((t) => sessionDisconnect(t.sessionId!)),
  );
  if (isTauriRuntime()) {
    try {
      await getCurrentWindow().destroy();
    } catch {
      closingConfirmed.value = false;
    }
  }
}

const paletteItems = computed<PaletteItem[]>(() => {
  const items: PaletteItem[] = [];

  for (const tab of sessions.tabs) {
    items.push({
      id: `sess-${tab.tabId}`,
      category: "session",
      title: tab.title,
      subtitle: `${tab.username}@${tab.hostname}:${tab.port}`,
      badge: stateBadgeText(tab),
      keywords: [tab.hostname, tab.username, "tab", "session"],
      run: () => {
        sessions.selectTab(tab.tabId);
        const ws = sessions.findWorkspaceByTabId(tab.tabId);
        if (ws) {
          revealWorkspaceTab(ws.workspaceId);
        }
        if (isMobileLayout.value) {
          mobileView.value = "terminal";
        }
        void nextTick(() => focusActiveTerminal());
      },
    });
  }

  for (const host of hostsStore.hosts) {
    const grp = host.groupId
      ? hostsStore.groups.find((g) => g.id === host.groupId)?.name
      : undefined;
    const envMeta = host.envColor ? HOST_ENV_COLOR_META[host.envColor] : null;
    items.push({
      id: `host-${host.id}`,
      category: "host",
      title: host.name,
      subtitle: `${host.username}@${host.hostname}:${host.port}`,
      badge: envMeta ? envMeta.shortLabel : grp,
      keywords: [...host.tags, host.notes, grp ?? "", host.envColor, envMeta?.label ?? ""],
      run: () => {
        handleConnectSavedHost(host);
      },
    });
  }

  for (const snip of hostsStore.snippets) {
    items.push({
      id: `snip-${snip.id}`,
      category: "snippet",
      title: snip.title,
      subtitle: snip.command,
      keywords: [...snip.tags, "snippet"],
      run: () => {
        handleUseSnippetOrHistory(snip.command);
      },
    });
  }

  items.push(
    {
      id: "act-quick-connect",
      category: "action",
      title: "快速临时连接",
      subtitle: "输入服务器地址快速打开 SSH 会话",
      shortcut: shortcutHints.newTab.join("+"),
      keywords: ["quick", "connect", "ssh", "new"],
      run: () => {
        quickConnectOpen.value = true;
      },
    },
    {
      id: "act-new-host",
      category: "action",
      title: "新建保存主机",
      subtitle: "添加服务器、跳板机与代理配置",
      keywords: ["add", "host", "server"],
      run: () => {
        openNewHostModal(null);
      },
    },
    {
      id: "act-port-forwards",
      category: "action",
      title: "SSH 端口转发工作台（-L / -R / -D）",
      subtitle: "管理本地/远程转发与动态 SOCKS5 隧道",
      keywords: ["tunnel", "forward", "socks5", "port"],
      run: () => {
        openPortForwardsForActiveSession();
      },
    },
    {
      id: "act-settings",
      category: "action",
      title: "终端与补全设置",
      subtitle: "字号、主题、WebGL、安全保险库与移动端偏好",
      keywords: ["settings", "preferences", "theme", "font"],
      run: () => {
        settingsOpen.value = true;
      },
    },
    {
      id: "act-toggle-theme",
      category: "action",
      title: isDarkAppearance.value ? "切换到浅色界面" : "切换到深色界面",
      subtitle: "立即切换 TermPulse 外观主题",
      keywords: ["dark", "light", "appearance", "theme"],
      run: () => {
        toggleAppearance();
      },
    },
    {
      id: "act-known-hosts",
      category: "action",
      title: "管理已知主机指纹（known_hosts）",
      subtitle: "查看或删除已信任的服务器 SHA256 指纹",
      keywords: ["known_hosts", "fingerprint", "security"],
      run: () => {
        knownHostsOpen.value = true;
      },
    },
  );

  const cur = activeTab.value;
  if (cur && cur.state === "connected" && cur.sessionId) {
    const sid = cur.sessionId;
    items.push(
      {
        id: "act-tmux-probe",
        category: "action",
        title: "检测 / 恢复远端 tmux 会话",
        subtitle: `在 ${cur.title} 上重新探测活跃 tmux 会话`,
        keywords: ["tmux", "attach", "restore"],
        run: () => {
          void probeTmuxForTab(cur.tabId, sid, true);
        },
      },
      {
        id: "act-split-right",
        category: "action",
        title: "向右分屏（左右双窗格）",
        shortcut: shortcutHints.splitRight.join("+"),
        keywords: ["split", "pane", "horizontal"],
        run: () => {
          void splitClonePane(cur, "horizontal");
        },
      },
      {
        id: "act-split-down",
        category: "action",
        title: "向下分屏（上下双窗格）",
        shortcut: shortcutHints.splitDown.join("+"),
        keywords: ["split", "pane", "vertical"],
        run: () => {
          void splitClonePane(cur, "vertical");
        },
      },
    );
  }

  return items;
});

const commandBarRef = ref<InstanceType<typeof CommandBar> | null>(null);
const filePanelRef = ref<InstanceType<typeof FilePanel> | null>(null);

const workspaceTabRefs = new Map<string, HTMLButtonElement>();

function setWorkspaceTabRef(workspaceId: string, el: unknown) {
  if (el) {
    workspaceTabRefs.set(workspaceId, el as HTMLButtonElement);
  } else {
    workspaceTabRefs.delete(workspaceId);
  }
}

function revealWorkspaceTab(workspaceId: string) {
  void nextTick(() => {
    workspaceTabRefs.get(workspaceId)?.scrollIntoView({
      block: "nearest",
      inline: "nearest",
    });
  });
}

function selectAndRevealWorkspace(workspaceId: string) {
  sessions.selectWorkspace(workspaceId);
  revealWorkspaceTab(workspaceId);
}

const sessionManager = useSessionManager({
  onVaultLocked: () => {
    vaultOpen.value = true;
  },
  onRevealWorkspace: revealWorkspaceTab,
});

const {
  pendingAuthPrompt,
  tmuxProbingTabId,
  setTerminalRef,
  focusActiveTerminal,
  openSearchInActiveTerminal,
  copyActiveSelection,
  pasteActiveClipboard,
  clearActiveTerminal,
  exportActiveLog,
  sendTextToActiveTerminal,
  writeSystemLineToTab,
  connectSavedHost,
  splitClonePane,
  probeTmuxForTab,
  attachTmuxSession,
  handleAuthPromptSubmit,
  handleQuickConnectSubmit,
  handleReconnectTab,
  handleCloseTab,
  handleCloseWorkspace,
  handleHostKeyDecision,
  handleKbdAuthSubmit,
  handleKbdAuthCancel,
  handleTerminalData,
  handleTerminalResize,
  handleCommandFill,
} = sessionManager;

function handleConnectSavedHost(
  host: HostConfig,
  splitOptions?: { direction: "horizontal" | "vertical"; targetTabId?: string },
) {
  if (isMobileLayout.value) {
    mobileView.value = "terminal";
  }
  void connectSavedHost(host, splitOptions);
}

async function handleMobileQuickConnectSubmit(
  title: string,
  req: Parameters<typeof handleQuickConnectSubmit>[1],
) {
  if (isMobileLayout.value) {
    mobileView.value = "terminal";
  }
  await handleQuickConnectSubmit(title, req);
}

function handleSelectMobileTab(tabId: string) {
  sessions.selectTab(tabId);
  if (mobileView.value === "hosts") {
    mobileView.value = "terminal";
  }
}

// Mobile foreground/background resume probe & weak-network recovery (AC-10)
const isNativeMobileApp = ref(false);
void fetchPlatformInfo().then((info) => {
  isNativeMobileApp.value = info.isMobile;
});

useMobileLifecycle({
  getTabs: () => sessions.tabs,
  shouldAutoProbe: () => hostsStore.settings.mobileAutoProbeOnResume,
  onSessionDropped: (tab, reason) => {
    writeSystemLineToTab(
      tab.tabId,
      `[TermPulse] 检测到连接已断开：${reason}（命令草稿已完整保留，点击重新连接将建立新会话）`,
    );
  },
  onResumeAfterLongBackground: async () => {
    if (hostsStore.vault?.usingFallback) {
      await hostsStore.refreshVaultStatus();
    }
    if (
      !isNativeMobileApp.value ||
      !hostsStore.settings.mobileBiometricUnlock ||
      !hostsStore.vault?.usingFallback ||
      !hostsStore.vault.unlocked
    ) {
      return;
    }
    const verified = await promptBiometricAuth("返回 TermPulse，请验证身份以继续使用凭据");
    if (!verified) {
      const locked = await vaultLock();
      hostsStore.setVaultStatus(locked);
      vaultOpen.value = true;
    }
  },
});

// Clear sticky modifiers when switching sessions or disconnecting so armed Ctrl never leaks
watch(
  () => [sessions.activeTabId, sessions.activeTab?.state] as const,
  () => {
    if (stickyModifiers.value.ctrl !== "off" || stickyModifiers.value.alt !== "off") {
      stickyModifiers.value = { ctrl: "off", alt: "off" };
    }
  },
);

// Sync mobile sidebarMode when switching into mobile layout or closing last tab
watch(isMobileLayout, (mobile) => {
  if (mobile) {
    if (sessions.tabs.length > 0) {
      mobileView.value = "terminal";
    } else {
      mobileView.value = "hosts";
      sidebarMode.value = "hosts";
    }
  }
});

watch(
  () => sessions.tabs.length,
  (len, prev) => {
    if (isMobileLayout.value && prev > 0 && len === 0) {
      mobileView.value = "hosts";
      sidebarMode.value = "hosts";
    }
  },
);

const connectedSessionCount = computed(
  () =>
    sessions.tabs.filter((t) => t.state === "connected" && Boolean(t.sessionId))
      .length,
);

// Android: keep the foreground KeepAlive service in sync with active SSH sessions & user preference.
watch(
  [() => hostsStore.settings.mobileKeepAliveNotification, connectedSessionCount],
  ([enabled, count]) => {
    syncNativeKeepAlive(enabled, count);
  },
  { immediate: true },
);

const sidebarVisible = computed(() =>
  isMobileLayout.value
    ? mobileView.value === "hosts" || mobileView.value === "monitor"
    : showSidebar.value,
);

const activeTab = computed(() => sessions.activeTab);
const activeWorkspace = computed(() => sessions.activeWorkspace);
const activeWorkspacePaneCount = computed(() =>
  activeWorkspace.value
    ? sessions.getWorkspaceTabIds(activeWorkspace.value.workspaceId).length
    : 0,
);

const portForwardsContext = computed(() => {
  const hostOverride = portForwardsTargetHost.value;
  if (hostOverride) {
    const matchedTab = sessions.tabs.find(
      (t) => t.hostId === hostOverride.id && t.state === "connected" && t.sessionId,
    );
    return {
      sessionId: matchedTab?.sessionId ?? null,
      hostId: hostOverride.id,
      targetLabel: `${hostOverride.name} (${hostOverride.username}@${hostOverride.hostname}:${hostOverride.port})`,
      isConnected: Boolean(matchedTab?.sessionId && matchedTab.state === "connected"),
    };
  }
  const tab = activeTab.value;
  return {
    sessionId: tab?.sessionId ?? null,
    hostId: tab?.hostId ?? null,
    targetLabel: tab ? `${tab.username}@${tab.hostname}:${tab.port}` : "",
    isConnected: Boolean(tab?.sessionId && tab.state === "connected"),
  };
});

async function refreshActiveForwardCount() {
  const tab = activeTab.value;
  if (!tab || !tab.sessionId || tab.state !== "connected" || !isTauriRuntime()) {
    activeForwardCount.value = 0;
    return;
  }
  const sid = tab.sessionId;
  try {
    const list = await portForwardListActive(sid);
    if (activeTab.value?.sessionId === sid) {
      activeForwardCount.value = list.length;
    }
  } catch {
    if (activeTab.value?.sessionId === sid) {
      activeForwardCount.value = 0;
    }
  }
}

watch(
  () => [activeTab.value?.sessionId ?? null, activeTab.value?.state ?? null] as const,
  () => {
    void refreshActiveForwardCount();
  },
  { immediate: true },
);

function openPortForwardsForActiveSession(tab?: SessionTab) {
  if (tab) {
    sessions.selectTab(tab.tabId);
  }
  portForwardsTargetHost.value = null;
  portForwardsOpen.value = true;
}

function openPortForwardsForHost(host: HostConfig) {
  portForwardsTargetHost.value = host;
  portForwardsOpen.value = true;
}

function handlePortForwardsActiveCountChange(count: number) {
  if (
    activeTab.value?.sessionId &&
    portForwardsContext.value.sessionId === activeTab.value.sessionId
  ) {
    activeForwardCount.value = count;
  }
}

function workspaceDisplayInfo(ws: WorkspaceGroup) {
  const panes = sessions.getWorkspaceTabs(ws.workspaceId);
  const focused = panes.find((t) => t.tabId === ws.focusedTabId) ?? panes[0];
  const anyConnected = panes.some((t) => t.state === "connected");
  const anyConnecting = panes.some(
    (t) =>
      t.state === "connecting" ||
      t.state === "authenticating" ||
      t.state === "verifying_host_key",
  );
  const state = focused?.state ?? (anyConnected ? "connected" : anyConnecting ? "connecting" : "disconnected");
  const title = focused?.title ?? "会话";
  const tooltip =
    panes.length > 1
      ? `${panes.length} 个分屏窗格：${panes.map((p) => p.title).join(" | ")}`
      : focused
        ? `${focused.username}@${focused.hostname}:${focused.port}`
        : title;
  const envColor =
    focused?.envColor ||
    (panes.some((p) => p.envColor === "prod") ? "prod" : "");
  return {
    title,
    state,
    paneCount: panes.length,
    tooltip,
    broadcastEnabled: ws.broadcastEnabled,
    envColor,
  };
}

function stateBadgeText(tab: SessionTab): string {
  switch (tab.state) {
    case "connecting":
      return "连接中";
    case "verifying_host_key":
      return "核对指纹";
    case "authenticating":
      return "认证中";
    case "connected":
      return tab.isReconnectSession ? "已连接 · 新会话" : "已连接";
    case "disconnected":
      return "已断开";
  }
}

function hasOpenModal(): boolean {
  return Boolean(document.querySelector("dialog[open]"));
}

function handleGlobalShortcut(event: KeyboardEvent) {
  const key = event.key.toLowerCase();

  // Ctrl/Cmd + K opens global Command Palette
  if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && key === "k") {
    event.preventDefault();
    if (commandPaletteOpen.value) {
      commandPaletteOpen.value = false;
    } else if (!hasOpenModal()) {
      commandPaletteOpen.value = true;
    }
    return;
  }

  // Ctrl/Cmd + / toggles and focuses CommandBar
  if ((event.ctrlKey || event.metaKey) && event.key === "/") {
    event.preventDefault();
    if (!showCommandBar.value) {
      showCommandBar.value = true;
    }
    void nextTick(() => commandBarRef.value?.focusInput());
    return;
  }

  if (hasOpenModal()) {
    return;
  }

  // Terminal font zoom: Ctrl/Cmd + = / - / 0
  if ((event.ctrlKey || event.metaKey) && !event.altKey) {
    if (event.key === "=" || event.key === "+") {
      event.preventDefault();
      adjustTerminalFontSize(1);
      return;
    }
    if (event.key === "-") {
      event.preventDefault();
      adjustTerminalFontSize(-1);
      return;
    }
    if (event.key === "0" && !event.shiftKey) {
      event.preventDefault();
      adjustTerminalFontSize("reset");
      return;
    }
  }

  // Split active pane horizontally (left | right): Ctrl/Cmd + Shift + D
  if ((event.ctrlKey || event.metaKey) && event.shiftKey && !event.altKey && key === "d") {
    if (activeTab.value) {
      event.preventDefault();
      void splitClonePane(activeTab.value, "horizontal");
    }
    return;
  }

  // Split active pane vertically (top / bottom): Ctrl/Cmd + Shift + E
  if ((event.ctrlKey || event.metaKey) && event.shiftKey && !event.altKey && key === "e") {
    if (activeTab.value) {
      event.preventDefault();
      void splitClonePane(activeTab.value, "vertical");
    }
    return;
  }

  // Toggle Broadcast Input across split panes: Ctrl/Cmd + Shift + B
  if ((event.ctrlKey || event.metaKey) && event.shiftKey && !event.altKey && key === "b") {
    if (activeWorkspacePaneCount.value > 1) {
      event.preventDefault();
      sessions.toggleBroadcast();
    }
    return;
  }

  // Toggle Zoom on active split pane: Ctrl/Cmd + Shift + Z
  if ((event.ctrlKey || event.metaKey) && event.shiftKey && !event.altKey && key === "z") {
    if (activeWorkspacePaneCount.value > 1 && activeTab.value) {
      event.preventDefault();
      sessions.toggleZoomPane(activeTab.value.tabId);
    }
    return;
  }

  // Navigate between split panes: Alt + Arrow keys
  if (
    event.altKey &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.shiftKey &&
    (event.key === "ArrowLeft" ||
      event.key === "ArrowRight" ||
      event.key === "ArrowUp" ||
      event.key === "ArrowDown")
  ) {
    if (activeWorkspacePaneCount.value > 1) {
      event.preventDefault();
      const dir =
        event.key === "ArrowLeft"
          ? "left"
          : event.key === "ArrowRight"
            ? "right"
            : event.key === "ArrowUp"
              ? "up"
              : "down";
      if (sessions.focusAdjacentPane(dir)) {
        void nextTick(() => focusActiveTerminal());
      }
    }
    return;
  }

  // New Quick Connect tab: macOS Cmd+T or Win/Linux Ctrl+Shift+T
  if (
    (event.metaKey && !event.ctrlKey && !event.shiftKey && key === "t") ||
    (event.ctrlKey && event.shiftKey && !event.metaKey && key === "t")
  ) {
    event.preventDefault();
    quickConnectOpen.value = true;
    return;
  }

  // Close active pane/tab: macOS Cmd+W or Win/Linux Ctrl+Shift+W (never steals bash Ctrl+W)
  if (
    (event.metaKey && !event.ctrlKey && !event.shiftKey && key === "w") ||
    (event.ctrlKey && event.shiftKey && !event.metaKey && key === "w")
  ) {
    if (activeTab.value) {
      event.preventDefault();
      void handleCloseTab(activeTab.value);
    }
    return;
  }

  // Switch workspace tab by index 1..9: macOS Cmd+1..9 or Win/Linux Alt+1..9
  if (
    /^[1-9]$/.test(key) &&
    ((event.metaKey && !event.ctrlKey && !event.altKey) ||
      (event.altKey && !event.ctrlKey && !event.metaKey))
  ) {
    const idx = Number.parseInt(key, 10) - 1;
    const target = sessions.workspaces[idx];
    if (target) {
      event.preventDefault();
      selectAndRevealWorkspace(target.workspaceId);
    }
    return;
  }

  // Previous / Next workspace tab: Ctrl/Cmd + Shift + [ / ]
  if (
    (event.ctrlKey || event.metaKey) &&
    event.shiftKey &&
    (event.key === "[" || event.key === "{" || event.key === "]" || event.key === "}")
  ) {
    if (sessions.workspaces.length > 1 && sessions.activeWorkspaceId) {
      event.preventDefault();
      const idx = sessions.workspaces.findIndex(
        (w) => w.workspaceId === sessions.activeWorkspaceId,
      );
      if (idx !== -1) {
        const delta = event.key === "[" || event.key === "{" ? -1 : 1;
        const nextIdx =
          (idx + delta + sessions.workspaces.length) % sessions.workspaces.length;
        selectAndRevealWorkspace(sessions.workspaces[nextIdx].workspaceId);
      }
    }
  }
}

onMounted(async () => {
  void appStore.initHealth();
  await hostsStore.refreshAll();
  window.addEventListener("keydown", handleGlobalShortcut);
  if (isTauriRuntime()) {
    updateCheckTimer = setTimeout(() => {
      void updaterStore.checkForUpdates({ silent: true });
    }, 3500);

    // Desktop close guard: prompt before closing when active SSH sessions or transfers exist
    try {
      const platform = await fetchPlatformInfo();
      if (!platform.isMobile) {
        unlistenWindowClose = await getCurrentWindow().onCloseRequested((event) => {
          if (closingConfirmed.value) {
            return;
          }
          if (connectedSessionCount.value > 0 || activeTransferCount.value > 0) {
            event.preventDefault();
            const dialog = closeConfirmDialogRef.value;
            if (dialog && !dialog.open) {
              dialog.showModal();
            }
          }
        });
      }
    } catch {
      // Ignore on environments without desktop window close hook
    }
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleGlobalShortcut);
  syncNativeKeepAlive(false, 0);
  unlistenWindowClose?.();
  unlistenWindowClose = null;
  if (updateCheckTimer) {
    clearTimeout(updateCheckTimer);
    updateCheckTimer = null;
  }
});

function handleInsertPathIntoCommandBar(quotedPath: string) {
  const tab = activeTab.value;
  if (!tab) {
    return;
  }
  if (isMobileLayout.value) {
    mobileView.value = "terminal";
  }
  showCommandBar.value = true;
  const prefix = tab.draft.length > 0 && !tab.draft.endsWith(" ") ? `${tab.draft} ` : tab.draft;
  tab.draft = `${prefix}${quotedPath}`;
  void nextTick(() => commandBarRef.value?.focusInput());
}

function handleHomeDirDetected(homeDir: string) {
  const tab = activeTab.value;
  if (!tab) {
    return;
  }
  tab.homeDir = homeDir;
  if (!tab.remoteCwd) {
    tab.remoteCwd = homeDir;
  }
}

function handleOpenSaveSnippet(draftCommand: string) {
  snippetInitialCommand.value = draftCommand;
  snippetsOpen.value = true;
}

function handleUseSnippetOrHistory(command: string) {
  const tab = activeTab.value;
  if (!tab) {
    return;
  }
  if (isMobileLayout.value) {
    mobileView.value = "terminal";
  }
  showCommandBar.value = true;
  tab.draft = command;
  void nextTick(() => commandBarRef.value?.focusInput());
}

async function handleSeedDockerHosts() {
  if (!isTauriRuntime()) {
    return;
  }
  const grp = await hostsStore.saveGroup("本地 Docker 测试环境");
  const cred = await hostsStore.saveCredential({
    name: "Docker 测试密码 (testpass)",
    authType: "password",
    secretValue: "testpass",
  });
  const dev01 = await hostsStore.saveHost({
    groupId: grp.id,
    name: "dev-01 (OpenSSH 9.9)",
    hostname: "127.0.0.1",
    port: 2221,
    username: "testuser",
    credentialId: cred.id,
    historyEnabled: true,
    tags: ["docker", "sftp"],
    notes: "本地主测试靶机：支持密码/密钥、SFTP 与空格路径",
  });
  await hostsStore.saveHost({
    groupId: grp.id,
    name: "nosftp-02 (禁用 SFTP)",
    hostname: "127.0.0.1",
    port: 2222,
    username: "testuser",
    credentialId: cred.id,
    historyEnabled: true,
    tags: ["docker", "nosftp"],
    notes: "验证 SFTP 禁用时文件面板降级且终端正常工作",
  });
  await hostsStore.saveHost({
    groupId: grp.id,
    name: "mitm-03 (指纹轮换靶机)",
    hostname: "127.0.0.1",
    port: 2223,
    username: "testuser",
    credentialId: cred.id,
    historyEnabled: false,
    tags: ["docker", "mitm"],
    notes: "验证 HostKey 变更时在发凭据前硬阻断",
  });
  await hostsStore.saveHost({
    groupId: grp.id,
    name: "internal-via-jump (经 dev-01 跳板)",
    hostname: "ssh-nosftp",
    port: 22,
    username: "testuser",
    credentialId: cred.id,
    jumpHostId: dev01.id,
    historyEnabled: true,
    tags: ["docker", "proxyjump"],
    notes: "演示 ProxyJump：经 dev-01 隧道直达内网容器 ssh-nosftp:22（逐跳核验指纹）",
  });
}

function openNewHostModal(groupId?: string | null) {
  editingHost.value = null;
  defaultGroupIdForNewHost.value = groupId ?? null;
  hostEditorOpen.value = true;
}

function openEditHostModal(host: HostConfig) {
  editingHost.value = host;
  defaultGroupIdForNewHost.value = host.groupId;
  hostEditorOpen.value = true;
}

function handleHostSaved(saved: HostConfig) {
  for (const tab of sessions.tabs) {
    if (tab.hostId === saved.id) {
      tab.title = saved.name;
      tab.historyEnabled = saved.historyEnabled;
      tab.envColor = saved.envColor;
      tab.startupCommand = saved.startupCommand;
      tab.autoReconnect = saved.autoReconnect;
    }
  }
}
</script>

<template>
  <div class="app-shell" :class="{ 'is-mobile': isMobileLayout }">
    <MobileTopBar
      v-if="isMobileLayout"
      :active-view="mobileView"
      :active-tab="activeTab"
      :session-count="sessions.tabs.length"
      :is-offline="isOffline"
      :is-dark="isDarkAppearance"
      :active-forward-count="activeForwardCount"
      :show-vault-badge="showVaultBanner"
      :vault-legacy="Boolean(hostsStore.vault?.legacyKeyDetected)"
      :has-update="updaterStore.hasUpdate"
      :update-version="updaterStore.targetVersion"
      @open-session-sheet="mobileSessionSheetOpen = true"
      @quick-connect="quickConnectOpen = true"
      @reconnect="activeTab && void handleReconnectTab(activeTab)"
      @toggle-appearance="toggleAppearance"
      @open-vault="vaultOpen = true"
      @open-update="updaterStore.openModal()"
      @open-settings="settingsOpen = true"
    />

    <header v-else class="app-topbar">
      <div class="topbar-left">
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :aria-pressed="showSidebar"
          :aria-label="showSidebar ? '隐藏侧边栏' : '显示侧边栏'"
          :title="showSidebar ? '隐藏侧边栏' : '显示侧边栏'"
          @click="showSidebar = !showSidebar"
        >
          <PanelLeft />
        </button>
        <div class="brand">
          <span class="brand-mark" aria-hidden="true">
            <SquareTerminal :stroke-width="2.25" />
          </span>
          <strong class="brand-name">TermPulse</strong>
          <span v-if="appStore.health" class="badge brand-ver">
            v{{ appStore.health.coreVersion }}
          </span>
        </div>
      </div>

      <div
        v-if="activeTab"
        class="topbar-center"
        :class="{ 'is-env-prod': activeTab.envColor === 'prod' }"
        aria-hidden="true"
      >
        <span class="status-dot" :data-state="activeTab.state" />
        <span
          v-if="activeTab.envColor"
          class="badge badge-pill crumb-env-badge"
          :class="`badge-${HOST_ENV_COLOR_META[activeTab.envColor].tone}`"
        >
          {{
            activeTab.envColor === "prod"
              ? "生产环境"
              : HOST_ENV_COLOR_META[activeTab.envColor].shortLabel
          }}
        </span>
        <span class="crumb-host">{{ activeTab.title }}</span>
        <span class="crumb-addr">
          {{ activeTab.username }}@{{ activeTab.hostname }}:{{ activeTab.port }}
        </span>
      </div>

      <div class="topbar-right">
        <button
          v-if="
            hostsStore.vault?.usingFallback &&
            (!hostsStore.vault.unlocked || hostsStore.vault.legacyKeyDetected)
          "
          type="button"
          class="btn btn-sm vault-pill"
          :title="
            hostsStore.vault.legacyKeyDetected
              ? '检测到旧版自动回退保险库，点击设置主密码升级保护'
              : '加密凭据保险库已锁定，点击解锁'
          "
          @click="vaultOpen = true"
        >
          <Lock :size="14" aria-hidden="true" />
          <span>{{ hostsStore.vault.legacyKeyDetected ? "升级保险库" : "解锁保险库" }}</span>
        </button>
        <button
          v-if="updaterStore.hasUpdate"
          type="button"
          class="btn btn-sm update-pill"
          :title="`发现新版本 v${updaterStore.targetVersion}，点击更新`"
          @click="updaterStore.openModal()"
        >
          <CloudDownload :size="14" aria-hidden="true" />
          <span>更新 v{{ updaterStore.targetVersion }}</span>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm palette-trigger-btn"
          :title="`快速切换主机与命令面板 (${shortcutHints.palette.join('+')})`"
          @click="commandPaletteOpen = true"
        >
          <Search :size="14" aria-hidden="true" />
          <span>快速跳转</span>
          <kbd class="kbd">{{ shortcutHints.palette.join("") }}</kbd>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-sm"
          :title="`快速连接 (${shortcutHints.newTab.join('+')})`"
          @click="quickConnectOpen = true"
        >
          <Zap />
          <span>快速连接</span>
        </button>
        <span class="topbar-sep" aria-hidden="true" />
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :aria-pressed="showCommandBar"
          :aria-label="showCommandBar ? '收起命令栏' : '打开命令栏'"
          :title="`${showCommandBar ? '收起命令栏' : '打开命令栏'} (${shortcutHints.commandBar.join('+')})`"
          @click="showCommandBar = !showCommandBar"
        >
          <Command />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :aria-pressed="showFilePanel"
          :aria-label="showFilePanel ? '收起文件面板' : '打开文件面板'"
          :title="showFilePanel ? '收起文件面板' : '打开文件面板'"
          @click="showFilePanel = !showFilePanel"
        >
          <PanelBottom />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :aria-label="isDarkAppearance ? '切换到浅色界面' : '切换到深色界面'"
          :title="isDarkAppearance ? '切换到浅色界面' : '切换到深色界面'"
          @click="toggleAppearance"
        >
          <Sun v-if="isDarkAppearance" />
          <Moon v-else />
        </button>
      </div>
    </header>

    <div class="main-body">
      <HostSidebar
        v-show="sidebarVisible"
        v-model:mode="sidebarMode"
        :visible="sidebarVisible"
        :mobile-mode="isMobileLayout"
        @connect-host="(host) => handleConnectSavedHost(host)"
        @connect-host-split="(host, dir) => handleConnectSavedHost(host, { direction: dir })"
        @new-host="openNewHostModal"
        @edit-host="openEditHostModal"
        @open-port-forwards-for-host="openPortForwardsForHost"
        @quick-connect="quickConnectOpen = true"
        @open-credentials="credentialsOpen = true"
        @open-import-export="importExportOpen = true"
        @open-snippets="snippetInitialCommand = undefined; snippetsOpen = true"
        @open-settings="settingsOpen = true"
        @seed-docker-hosts="handleSeedDockerHosts"
        @fill-command="handleUseSnippetOrHistory"
      />

      <main
        v-show="
          !isMobileLayout || mobileView === 'terminal' || mobileView === 'files'
        "
        ref="workspaceColRef"
        class="workspace-col"
      >
        <!-- Single-row horizontally scrollable workspace tablist (desktop only) -->
        <div
          v-if="!isMobileLayout && sessions.workspaces.length > 0"
          class="tab-strip"
        >
          <div class="tablist" role="tablist" aria-label="SSH 会话标签">
            <div
              v-for="ws in sessions.workspaces"
              :key="ws.workspaceId"
              class="tab-wrap"
              :class="{ 'is-active': ws.workspaceId === sessions.activeWorkspaceId }"
              :data-env="workspaceDisplayInfo(ws).envColor || undefined"
            >
              <button
                :id="`tab-${ws.workspaceId}`"
                :ref="(el) => setWorkspaceTabRef(ws.workspaceId, el)"
                type="button"
                role="tab"
                :aria-selected="ws.workspaceId === sessions.activeWorkspaceId"
                class="tab-btn"
                :title="workspaceDisplayInfo(ws).tooltip"
                @click="selectAndRevealWorkspace(ws.workspaceId)"
              >
                <span
                  class="status-dot"
                  :data-state="workspaceDisplayInfo(ws).state"
                  aria-hidden="true"
                />
                <span
                  v-if="workspaceDisplayInfo(ws).envColor"
                  class="badge tab-env-badge"
                  :class="`badge-${HOST_ENV_COLOR_META[workspaceDisplayInfo(ws).envColor as keyof typeof HOST_ENV_COLOR_META].tone}`"
                >
                  {{ HOST_ENV_COLOR_META[workspaceDisplayInfo(ws).envColor as keyof typeof HOST_ENV_COLOR_META].shortLabel }}
                </span>
                <span class="tab-title">{{ workspaceDisplayInfo(ws).title }}</span>
                <span
                  v-if="workspaceDisplayInfo(ws).paneCount > 1"
                  class="badge tab-split-badge"
                  :class="{ 'badge-warn': workspaceDisplayInfo(ws).broadcastEnabled }"
                >
                  {{ workspaceDisplayInfo(ws).paneCount }} 窗格
                </span>
              </button>
              <button
                type="button"
                class="tab-close"
                :aria-label="`关闭 ${workspaceDisplayInfo(ws).title}`"
                :title="
                  workspaceDisplayInfo(ws).paneCount > 1
                    ? '关闭此工作区的全部窗格'
                    : `关闭 (${shortcutHints.closeTab.join('+')})`
                "
                @click="handleCloseWorkspace(ws.workspaceId)"
              >
                <X :size="13" :stroke-width="2.25" />
              </button>
            </div>
          </div>

          <button
            type="button"
            class="btn btn-ghost btn-icon btn-sm new-tab-btn"
            aria-label="快速新建连接标签"
            :title="`快速新建连接标签 (${shortcutHints.newTab.join('+')})`"
            @click="quickConnectOpen = true"
          >
            <Plus />
          </button>

          <div v-if="activeTab" class="tab-meta" role="status" aria-live="polite">
            <span class="badge badge-pill" :class="stateBadgeVariant(activeTab)">
              {{ stateBadgeText(activeTab) }}
            </span>
            <span
              v-if="activeTab.envColor === 'prod'"
              class="badge badge-pill badge-danger"
              title="生产环境主机，请谨慎执行破坏性命令"
            >
              生产环境
            </span>
            <span
              v-if="activeTab.autoReconnect"
              class="badge badge-pill"
              title="意外断线时按 2s → 4s → 8s 自动重连（最多 3 次）"
            >
              自动重连
            </span>
            <span v-if="activeTab.isAlternateScreen" class="badge badge-pill badge-accent">
              全屏程序
            </span>

            <span class="meta-sep" aria-hidden="true" />

            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              :title="`向右分屏 (${shortcutHints.splitRight.join('+')})`"
              aria-label="向右分屏"
              :disabled="activeWorkspacePaneCount >= MAX_PANES_PER_WORKSPACE"
              @click="splitClonePane(activeTab, 'horizontal')"
            >
              <Columns2 />
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              :title="`向下分屏 (${shortcutHints.splitDown.join('+')})`"
              aria-label="向下分屏"
              :disabled="activeWorkspacePaneCount >= MAX_PANES_PER_WORKSPACE"
              @click="splitClonePane(activeTab, 'vertical')"
            >
              <Rows2 />
            </button>
            <button
              v-if="activeWorkspacePaneCount > 1"
              type="button"
              class="btn btn-sm broadcast-toggle"
              :class="activeWorkspace?.broadcastEnabled ? 'is-on' : 'btn-ghost'"
              :aria-pressed="Boolean(activeWorkspace?.broadcastEnabled)"
              :title="`切换广播输入 (${shortcutHints.broadcast.join('+')})`"
              @click="sessions.toggleBroadcast()"
            >
              <Radio :size="14" aria-hidden="true" />
              <span>{{ activeWorkspace?.broadcastEnabled ? "广播中" : "广播" }}</span>
            </button>

            <button
              v-if="activeTab.state === 'disconnected'"
              type="button"
              class="btn btn-primary btn-sm"
              @click="handleReconnectTab(activeTab)"
            >
              <RotateCw />
              重新连接
            </button>
            <template v-else-if="activeTab.state === 'connected'">
              <button
                type="button"
                class="btn btn-ghost btn-sm pf-trigger-btn"
                :class="{ 'has-active': activeForwardCount > 0 }"
                title="管理当前会话的 SSH 端口转发（-L / -R / -D）"
                @click="openPortForwardsForActiveSession()"
              >
                <Cable />
                <span>端口转发</span>
                <span
                  v-if="activeForwardCount > 0"
                  class="badge badge-success badge-pill pf-count-badge"
                >
                  {{ activeForwardCount }}
                </span>
              </button>
              <button
                type="button"
                class="btn btn-ghost btn-sm"
                :title="`在终端中搜索 (${shortcutHints.search.join('+')})`"
                @click="openSearchInActiveTerminal()"
              >
                <Search />
                搜索
              </button>
            </template>
          </div>
        </div>

        <div
          v-if="activeTab?.errorBanner"
          class="error-banner"
          role="alert"
        >
          <CircleAlert :size="15" />
          <span>{{ activeTab.errorBanner }}</span>
        </div>

        <!-- Empty welcome screen when no tabs are open -->
        <section v-if="sessions.tabs.length === 0" class="welcome-stage">
          <div
            v-if="isMobileLayout && mobileView === 'files'"
            class="welcome mobile-empty-files"
          >
            <div class="welcome-mark" aria-hidden="true">
              <FolderTree :stroke-width="1.75" />
            </div>
            <h1 class="welcome-title">远程文件管理</h1>
            <p class="welcome-lead">
              请先连接一台服务器，连接成功后即可在此浏览、编辑与传输远程 SFTP 文件。
            </p>
            <div class="welcome-actions">
              <button
                type="button"
                class="action-card is-primary"
                @click="selectMobileView('hosts')"
              >
                <span class="action-icon"><ServerCog /></span>
                <span class="action-text">
                  <span class="action-title">前往主机列表</span>
                  <span class="action-desc">选择已保存的服务器建立连接</span>
                </span>
              </button>
              <button
                type="button"
                class="action-card"
                @click="quickConnectOpen = true"
              >
                <span class="action-icon"><Zap /></span>
                <span class="action-text">
                  <span class="action-title">快速临时连接</span>
                  <span class="action-desc">输入地址与账号立即打开 SSH &amp; SFTP</span>
                </span>
              </button>
            </div>
          </div>

          <div v-else class="welcome">
            <div class="welcome-mark" aria-hidden="true">
              <SquareTerminal :stroke-width="1.75" />
            </div>
            <h1 class="welcome-title">欢迎使用 TermPulse</h1>
            <p class="welcome-lead">
              从左侧主机列表选择服务器建立会话，或者直接发起一次快速连接。
            </p>

            <div class="welcome-actions">
              <button
                type="button"
                class="action-card is-primary"
                @click="quickConnectOpen = true"
              >
                <span class="action-icon"><Zap /></span>
                <span class="action-text">
                  <span class="action-title">快速连接</span>
                  <span class="action-desc">输入地址即可打开临时会话</span>
                </span>
                <span class="action-kbd">
                  <kbd v-for="k in shortcutHints.newTab" :key="k" class="kbd">{{ k }}</kbd>
                </span>
              </button>
              <button
                type="button"
                class="action-card"
                @click="openNewHostModal(null)"
              >
                <span class="action-icon"><ServerCog /></span>
                <span class="action-text">
                  <span class="action-title">新建主机</span>
                  <span class="action-desc">保存主机、凭据与跳板机配置</span>
                </span>
              </button>
              <button
                type="button"
                class="action-card"
                @click="importExportOpen = true"
              >
                <span class="action-icon"><FileDown /></span>
                <span class="action-text">
                  <span class="action-title">导入配置</span>
                  <span class="action-desc">从 ~/.ssh/config 批量导入主机</span>
                </span>
              </button>
            </div>

            <ul class="feature-list" aria-label="功能特性">
              <li><ShieldCheck /> 主机密钥指纹校验</li>
              <li><Sparkles /> 三源智能命令补全</li>
              <li><FolderTree /> 双通道 SFTP 文件管理</li>
              <li><Waypoints /> ProxyJump 跳板机</li>
            </ul>

            <dl class="shortcut-list">
              <div>
                <dt>命令栏</dt>
                <dd><kbd v-for="k in shortcutHints.commandBar" :key="k" class="kbd">{{ k }}</kbd></dd>
              </div>
              <div>
                <dt>向右分屏</dt>
                <dd><kbd v-for="k in shortcutHints.splitRight" :key="k" class="kbd">{{ k }}</kbd></dd>
              </div>
              <div>
                <dt>切换标签</dt>
                <dd><kbd v-for="k in shortcutHints.switchTab" :key="k" class="kbd">{{ k }}</kbd></dd>
              </div>
              <div>
                <dt>关闭窗格</dt>
                <dd><kbd v-for="k in shortcutHints.closeTab" :key="k" class="kbd">{{ k }}</kbd></dd>
              </div>
            </dl>
          </div>
        </section>

        <!-- Active split-pane terminal workspace (flat-mounted for zero scrollback loss) -->
        <template v-else>
          <TmuxBanner
            v-if="
              (!isMobileLayout || mobileView === 'terminal') &&
              activeTab &&
              activeTab.state === 'connected' &&
              !activeTab.tmuxBannerDismissed &&
              activeTab.tmuxSessions.length > 0
            "
            :sessions="activeTab.tmuxSessions"
            :loading="tmuxProbingTabId === activeTab.tabId"
            :is-alternate-screen="activeTab.isAlternateScreen"
            @attach="(name) => activeTab && void attachTmuxSession(activeTab, name)"
            @fill-command="(name) => handleUseSnippetOrHistory(buildTmuxAttachCommand(name))"
            @refresh="
              activeTab?.sessionId &&
                void probeTmuxForTab(activeTab.tabId, activeTab.sessionId, true)
            "
            @dismiss="activeTab && (activeTab.tmuxBannerDismissed = true)"
          />

          <SplitWorkspace
            v-show="!isMobileLayout || mobileView === 'terminal'"
            :set-terminal-ref="setTerminalRef"
            :is-mobile="isMobileLayout"
            :workspace-visible="!isMobileLayout || mobileView === 'terminal'"
            :sticky-modifiers="stickyModifiers"
            @terminal-data="handleTerminalData"
            @terminal-resize="handleTerminalResize"
            @split-pane="(tab, dir) => splitClonePane(tab, dir)"
            @close-pane="handleCloseTab"
            @reconnect-pane="handleReconnectTab"
            @open-port-forwards="openPortForwardsForActiveSession"
            @consume-modifiers="handleConsumeModifiers"
          />

          <div
            v-if="
              isMobileLayout &&
              mobileView === 'terminal' &&
              activeTab &&
              activeTab.state === 'disconnected'
            "
            class="mobile-reconnect-bar"
            role="status"
          >
            <div class="mobile-reconnect-text">
              <strong>连接已断开</strong>
              <span>
                {{
                  activeTab.draft.trim()
                    ? "命令草稿已保留，重连后不会自动发送"
                    : "点击重连将建立新会话"
                }}
              </span>
            </div>
            <button
              type="button"
              class="btn btn-primary btn-sm"
              @click="handleReconnectTab(activeTab)"
            >
              <RotateCw aria-hidden="true" />
              重新连接（新会话）
            </button>
          </div>

          <CommandBar
            v-if="showCommandBar && activeTab && (!isMobileLayout || mobileView === 'terminal')"
            ref="commandBarRef"
            v-model:draft="activeTab.draft"
            v-model:skip-history-once="activeTab.skipHistoryOnce"
            :session-id="activeTab.sessionId"
            :host-id="activeTab.hostId"
            :username="activeTab.username"
            :is-connected="activeTab.state === 'connected'"
            :target-label="activeTab.title"
            :is-alternate-screen="activeTab.isAlternateScreen"
            :history-enabled="activeTab.historyEnabled"
            :remote-cwd="activeTab.remoteCwd"
            :os-hint="activeTab.telemetry?.osName ?? null"
            :last-exit-code="activeTab.lastExitCode"
            :last-command-text="activeTab.lastCommandText"
            :mobile="isMobileLayout"
            @fill="handleCommandFill"
            @save-snippet="handleOpenSaveSnippet"
            @open-settings="settingsOpen = true"
            @return-focus="focusActiveTerminal()"
          />

          <MobileAuxBar
            v-if="isMobileLayout && mobileView === 'terminal' && activeTab"
            :ctrl-mode="stickyModifiers.ctrl"
            :alt-mode="stickyModifiers.alt"
            :command-bar-open="showCommandBar"
            :disabled="activeTab.state !== 'connected'"
            @key-press="handleMobileAuxKey"
            @toggle-ctrl="handleToggleMobileCtrl"
            @toggle-alt="handleToggleMobileAlt"
            @toggle-command-bar="showCommandBar = !showCommandBar"
          />

          <template v-if="activeTab && (isMobileLayout || showFilePanel)">
            <div
              v-if="!isMobileLayout"
              class="file-splitter"
              :class="{ dragging: isResizingFilePanel }"
              role="separator"
              aria-orientation="horizontal"
              aria-label="上下拖动调整远程文件面板高度"
              title="上下拖动调整远程文件面板高度（双击放大/还原）"
              @pointerdown.prevent="startResizeFilePanel"
              @dblclick="filePanelMaximized = !filePanelMaximized"
            >
              <span class="splitter-grip" aria-hidden="true" />
            </div>
            <div
              v-show="!isMobileLayout || mobileView === 'files'"
              class="file-panel-slot"
              :class="{ 'is-mobile-page': isMobileLayout }"
              :style="
                isMobileLayout
                  ? undefined
                  : {
                      flexBasis: filePanelMaximized ? '70%' : `${filePanelHeight}px`,
                    }
              "
            >
              <FilePanel
                ref="filePanelRef"
                v-model:current-dir="activeTab.sftpDir"
                v-model:follow-terminal-cwd="activeTab.followTerminalCwd"
                :tab-id="activeTab.tabId"
                :host-scope-key="activeTab.hostId ?? activeTab.hostname"
                :session-id="activeTab.sessionId"
                :is-connected="activeTab.state === 'connected'"
                :remote-cwd="activeTab.remoteCwd"
                :maximized="filePanelMaximized"
                :mobile-standalone="isMobileLayout"
                @home-dir-detected="handleHomeDirDetected"
                @insert-path-to-command="handleInsertPathIntoCommandBar"
                @edit-file="handleOpenRemoteEditor"
                @toggle-maximize="filePanelMaximized = !filePanelMaximized"
                @collapse="showFilePanel = false"
                @back-to-terminal="selectMobileView('terminal')"
              />
            </div>
          </template>
        </template>
      </main>
    </div>

    <MobileBottomNav
      v-if="isMobileLayout && !(isKeyboardOpen && mobileView === 'terminal')"
      :active-view="mobileView"
      :open-session-count="sessions.tabs.length"
      :active-session-connected="activeTab?.state === 'connected'"
      :active-transfer-count="activeTransferCount"
      @select="selectMobileView"
    />

    <!-- Native <dialog> Modals -->
    <HostKeyModal
      :prompt="
        sessions.pendingPrompt
          ? {
              challengeId: sessions.pendingPrompt.challengeId,
              challenge: sessions.pendingPrompt.challenge,
            }
          : null
      "
      @decide="handleHostKeyDecision"
    />

    <HostEditorModal
      :open="hostEditorOpen"
      :editing-host="editingHost"
      :default-group-id="defaultGroupIdForNewHost"
      @close="hostEditorOpen = false"
      @saved="handleHostSaved"
      @open-credentials="credentialsOpen = true"
    />

    <CredentialsModal
      :open="credentialsOpen"
      @close="credentialsOpen = false"
      @open-vault="vaultOpen = true"
    />

    <ImportExportModal
      :open="importExportOpen"
      @close="importExportOpen = false"
    />

    <SnippetsHistoryModal
      :open="snippetsOpen"
      :active-host-id="activeTab?.hostId ?? null"
      :initial-draft-command="snippetInitialCommand"
      @close="snippetsOpen = false"
      @use-command="handleUseSnippetOrHistory"
    />

    <SettingsModal
      :open="settingsOpen"
      @close="settingsOpen = false"
      @open-known-hosts="knownHostsOpen = true"
      @open-vault="vaultOpen = true"
    />

    <KnownHostsModal
      :open="knownHostsOpen"
      @close="knownHostsOpen = false"
    />

    <VaultUnlockModal
      :open="vaultOpen"
      @close="vaultOpen = false"
    />

    <PortForwardsModal
      :open="portForwardsOpen"
      :session-id="portForwardsContext.sessionId"
      :host-id="portForwardsContext.hostId"
      :target-label="portForwardsContext.targetLabel"
      :is-connected="portForwardsContext.isConnected"
      @close="portForwardsOpen = false; portForwardsTargetHost = null; void refreshActiveForwardCount()"
      @active-count-change="handlePortForwardsActiveCountChange"
    />

    <KbdInteractiveModal
      :challenge="sessions.pendingKbdAuthPrompt?.challenge ?? null"
      @submit="handleKbdAuthSubmit"
      @cancel="handleKbdAuthCancel"
    />

    <QuickConnectModal
      :open="quickConnectOpen"
      @close="quickConnectOpen = false"
      @connect="handleMobileQuickConnectSubmit"
    />

    <MobileSessionSheet
      :open="mobileSessionSheetOpen"
      :tabs="sessions.tabs"
      :active-tab-id="sessions.activeTabId"
      :command-bar-open="showCommandBar"
      :active-forward-count="activeForwardCount"
      :is-dark="isDarkAppearance"
      @close="mobileSessionSheetOpen = false"
      @select-tab="handleSelectMobileTab"
      @close-tab="handleCloseTab"
      @reconnect-tab="handleReconnectTab"
      @quick-connect="quickConnectOpen = true"
      @toggle-command-bar="showCommandBar = !showCommandBar"
      @search-terminal="selectMobileView('terminal'); openSearchInActiveTerminal()"
      @open-port-forwards="openPortForwardsForActiveSession()"
      @copy-selection="copyActiveSelection()"
      @paste-clipboard="pasteActiveClipboard()"
      @clear-terminal="clearActiveTerminal()"
      @export-log="exportActiveLog()"
      @toggle-appearance="toggleAppearance"
      @open-settings="settingsOpen = true"
    />

    <ConflictModal
      :conflict="transfers.pendingConflict"
      @resolve="(act) => transfers.resolveConflict(act, () => filePanelRef?.refresh())"
    />

    <AuthPromptModal
      :target="pendingAuthPrompt?.target ?? null"
      @cancel="pendingAuthPrompt = null"
      @submit="handleAuthPromptSubmit"
    />

    <RemoteFileEditorModal
      :session-id="editingRemoteFile?.sessionId ?? null"
      :remote-path="editingRemoteFile?.remotePath ?? null"
      @close="editingRemoteFile = null"
      @saved="() => filePanelRef?.refresh()"
    />

    <CommandPaletteModal
      :open="commandPaletteOpen"
      :items="paletteItems"
      @close="commandPaletteOpen = false"
    />

    <dialog
      ref="closeConfirmDialogRef"
      class="modal-dialog modal-sm"
      aria-labelledby="exit-guard-title"
    >
      <header class="modal-header">
        <div class="modal-header-icon is-warn" aria-hidden="true">
          <CircleAlert />
        </div>
        <div class="modal-heading">
          <h1 id="exit-guard-title" class="modal-title">确认退出 TermPulse？</h1>
          <p class="modal-subtitle">当前仍有活动连接或传输任务</p>
        </div>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          aria-label="取消退出"
          @click="closeConfirmDialogRef?.close()"
        >
          <X />
        </button>
      </header>
      <div class="modal-body">
        <p class="exit-guard-text">
          检测到
          <strong v-if="connectedSessionCount > 0">{{ connectedSessionCount }} 个已连接的 SSH 会话</strong>
          <template v-if="connectedSessionCount > 0 && activeTransferCount > 0">和 </template>
          <strong v-if="activeTransferCount > 0">{{ activeTransferCount }} 个进行中的 SFTP 传输</strong>
          。退出将断开所有会话并中止未完成传输。
        </p>
      </div>
      <div class="modal-actions">
        <button
          type="button"
          class="btn"
          autofocus
          @click="closeConfirmDialogRef?.close()"
        >
          留在这里
        </button>
        <button
          type="button"
          class="btn btn-danger"
          @click="void confirmAndExitWindow()"
        >
          断开并退出
        </button>
      </div>
    </dialog>

    <UpdateModal />
  </div>
</template>

<style scoped>
.app-shell {
  height: 100%;
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--bg-page);
}

/* ---------------- Top bar ---------------- */
.app-topbar {
  position: relative;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: 12px;
  height: var(--topbar-h);
  padding: 0 10px;
  background: var(--bg-page);
  border-bottom: 1px solid var(--border-subtle);
  flex: none;
}

.topbar-left,
.topbar-right {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.topbar-right {
  justify-content: flex-end;
  grid-column: 3;
}

.brand {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-inline-start: 6px;
  min-width: 0;
}

.brand-mark {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: 6px;
  color: #fff;
  background: linear-gradient(135deg, #7c87ff 0%, #5865f2 55%, #3b3fc4 100%);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.25),
    0 1px 3px rgb(40 46 160 / 0.45);
}

.brand-mark :deep(svg) {
  width: 14px;
  height: 14px;
}

.brand-name {
  font-size: var(--fs-lg);
  font-weight: 650;
  letter-spacing: -0.01em;
}

.brand-ver {
  font-family: var(--font-mono);
  font-weight: 500;
}

.topbar-center {
  grid-column: 2;
  display: flex;
  align-items: center;
  gap: 8px;
  max-width: 46vw;
  height: 26px;
  padding: 0 12px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-full);
  background: var(--bg-surface);
  font-size: var(--fs-sm);
  overflow: hidden;
}

.topbar-center.is-env-prod {
  border-color: color-mix(in srgb, var(--danger) 55%, var(--border-subtle));
  background: color-mix(in srgb, var(--danger-bg) 55%, var(--bg-surface));
}

.crumb-env-badge {
  height: 18px;
  padding: 0 7px;
  font-size: 10px;
  font-weight: 700;
  flex: none;
}

.crumb-host {
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.crumb-addr {
  color: var(--text-faint);
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.palette-trigger-btn {
  gap: 6px;
  border: 1px solid var(--border-subtle);
  background: var(--bg-surface);
}

.palette-trigger-btn:hover {
  border-color: var(--border-color);
  background: var(--bg-hover);
}

.exit-guard-text {
  margin: 0;
  font-size: var(--fs-md);
  line-height: 1.55;
  color: var(--text-secondary);
}

.exit-guard-text strong {
  color: var(--text-primary);
}

.topbar-sep {
  width: 1px;
  height: 16px;
  margin: 0 4px;
  background: var(--border-color);
}

/* ---------------- Layout ---------------- */
.main-body {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
}

.workspace-col {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--bg-surface);
}

/* ---------------- Tabs ---------------- */
.tab-strip {
  display: flex;
  align-items: center;
  gap: 6px;
  height: var(--tabstrip-h);
  padding: 0 8px;
  background: var(--bg-page);
  border-bottom: 1px solid var(--border-subtle);
  flex: none;
}

.tablist {
  display: flex;
  align-items: center;
  gap: 2px;
  overflow-x: auto;
  flex: 0 1 auto;
  min-width: 0;
  height: 100%;
  scrollbar-width: none;
}

.tab-wrap {
  position: relative;
  display: flex;
  align-items: center;
  flex: none;
  height: 28px;
  padding-inline-end: 4px;
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  color: var(--text-muted);
  transition:
    background-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.tab-wrap:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}

.tab-wrap[data-env="prod"] {
  box-shadow: inset 0 2px 0 var(--danger);
}

.tab-wrap[data-env="staging"] {
  box-shadow: inset 0 2px 0 var(--warn);
}

.tab-wrap[data-env="dev"] {
  box-shadow: inset 0 2px 0 var(--success);
}

.tab-wrap[data-env="test"] {
  box-shadow: inset 0 2px 0 var(--accent);
}

.tab-wrap.is-active[data-env="prod"] {
  border-color: color-mix(in srgb, var(--danger) 50%, var(--border-color));
  box-shadow: inset 0 2px 0 var(--danger), var(--shadow-sm);
}

.tab-env-badge {
  height: 15px;
  padding: 0 4px;
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.03em;
  flex: none;
}

.tab-wrap.is-active {
  background: var(--bg-elevated);
  border-color: var(--border-color);
  color: var(--text-primary);
  box-shadow: var(--shadow-sm), var(--shadow-inset-hi);
}

.tab-btn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 100%;
  padding: 0 4px 0 11px;
  border: 0;
  border-radius: inherit;
  background: transparent;
  color: inherit;
  font: inherit;
  font-size: var(--fs-sm);
  font-weight: 500;
  cursor: pointer;
}

.tab-btn:focus-visible {
  outline-offset: -2px;
}

.tab-btn .status-dot {
  width: 7px;
  height: 7px;
}

.tab-title {
  max-width: 168px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tab-close {
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  padding: 0;
  border: 0;
  border-radius: var(--radius-xs);
  background: transparent;
  color: var(--text-faint);
  cursor: pointer;
  opacity: 0;
  transition:
    opacity var(--dur-fast) var(--ease-out),
    background-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.tab-wrap:hover .tab-close,
.tab-wrap.is-active .tab-close,
.tab-close:focus-visible {
  opacity: 1;
}

.tab-close:hover {
  background: var(--bg-active);
  color: var(--text-primary);
}

.new-tab-btn {
  flex: none;
}

.tab-meta {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: none;
  margin-inline-start: auto;
  padding-inline-start: 8px;
}

.pf-trigger-btn.has-active {
  color: var(--success);
}

.pf-count-badge {
  min-width: 18px;
  height: 16px;
  padding: 0 5px;
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
}

/* ---------------- Error banner ---------------- */
.error-banner {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 14px;
  font-size: var(--fs-sm);
  background: var(--danger-bg);
  color: var(--danger);
  border-bottom: 1px solid var(--danger-border);
  flex: none;
}

.error-banner > svg {
  flex: none;
}

/* ---------------- Welcome ---------------- */
.welcome-stage {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  display: grid;
  place-items: center;
  padding: 32px 24px;
  overflow: auto;
  isolation: isolate;
  background:
    radial-gradient(
      60% 50% at 50% 0%,
      color-mix(in srgb, var(--accent-solid) 14%, transparent) 0%,
      transparent 70%
    ),
    var(--bg-surface);
}

.welcome-stage::before {
  content: "";
  position: absolute;
  inset: 0;
  z-index: -1;
  background-image:
    linear-gradient(var(--border-subtle) 1px, transparent 1px),
    linear-gradient(90deg, var(--border-subtle) 1px, transparent 1px);
  background-size: 32px 32px;
  mask-image: radial-gradient(70% 60% at 50% 20%, #000 0%, transparent 75%);
  opacity: 0.7;
  pointer-events: none;
}

.welcome {
  width: min(600px, 100%);
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
}

.welcome-mark {
  display: grid;
  place-items: center;
  width: 56px;
  height: 56px;
  margin-bottom: 18px;
  border-radius: 16px;
  color: #fff;
  background: linear-gradient(135deg, #8b95ff 0%, #5865f2 50%, #3a3dbf 100%);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.3),
    0 12px 32px -8px rgb(88 101 242 / 0.6),
    0 0 0 1px rgb(255 255 255 / 0.06);
}

.welcome-mark :deep(svg) {
  width: 28px;
  height: 28px;
}

.welcome-title {
  margin: 0;
  font-size: var(--fs-3xl);
  font-weight: 650;
  letter-spacing: -0.02em;
  line-height: 1.2;
}

.welcome-lead {
  margin: 10px 0 26px;
  max-width: 440px;
  font-size: var(--fs-lg);
  color: var(--text-muted);
  text-wrap: balance;
}

.welcome-actions {
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.action-card {
  display: flex;
  align-items: center;
  gap: 14px;
  width: 100%;
  padding: 12px 14px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-lg);
  background: var(--bg-elevated);
  color: var(--text-primary);
  font: inherit;
  text-align: start;
  cursor: pointer;
  box-shadow: var(--shadow-xs), var(--shadow-inset-hi);
  transition:
    border-color var(--dur-fast) var(--ease-out),
    background-color var(--dur-fast) var(--ease-out),
    transform var(--dur-fast) var(--ease-out);
}

.action-card:hover {
  border-color: var(--border-strong);
  background: color-mix(in srgb, var(--text-primary) 4%, var(--bg-elevated));
}

.action-card:active {
  transform: translateY(0.5px);
}

.action-card.is-primary {
  border-color: color-mix(in srgb, var(--accent) 40%, var(--border-color));
  background: linear-gradient(
    180deg,
    color-mix(in srgb, var(--accent-solid) 14%, var(--bg-elevated)),
    var(--bg-elevated)
  );
}

.action-card.is-primary:hover {
  border-color: color-mix(in srgb, var(--accent) 65%, var(--border-color));
}

.action-icon {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  flex: none;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  color: var(--text-secondary);
}

.action-card.is-primary .action-icon {
  border-color: transparent;
  background: var(--accent-solid);
  color: var(--accent-contrast);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.2);
}

.action-icon :deep(svg) {
  width: 18px;
  height: 18px;
}

.action-text {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.action-title {
  font-size: var(--fs-lg);
  font-weight: 600;
}

.action-desc {
  font-size: var(--fs-sm);
  color: var(--text-muted);
}

.action-kbd {
  display: flex;
  gap: 3px;
  flex: none;
}

.feature-list {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 6px 18px;
  margin: 24px 0 0;
  padding: 0;
  list-style: none;
  font-size: var(--fs-sm);
  color: var(--text-muted);
}

.feature-list li {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.feature-list :deep(svg) {
  width: 14px;
  height: 14px;
  color: var(--accent);
}

.shortcut-list {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 8px 22px;
  margin: 18px 0 0;
  padding-top: 18px;
  border-top: 1px solid var(--border-subtle);
  width: 100%;
}

.shortcut-list > div {
  display: flex;
  align-items: center;
  gap: 8px;
}

.shortcut-list dt {
  font-size: var(--fs-sm);
  color: var(--text-faint);
}

.shortcut-list dd {
  display: flex;
  gap: 3px;
  margin: 0;
}

/* ---------------- Terminal & panels ---------------- */
.terminal-stack {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  background: var(--bg-terminal);
}

.terminal-panel {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 0;
  display: flex;
}

.file-splitter {
  position: relative;
  flex: 0 0 1px;
  background: var(--border-color);
  cursor: ns-resize;
  user-select: none;
  touch-action: none;
  z-index: 2;
}

/* Larger invisible hit area */
.file-splitter::before {
  content: "";
  position: absolute;
  inset: -4px 0;
}

.file-splitter::after {
  content: "";
  position: absolute;
  inset: -1px 0;
  background: var(--accent-solid);
  opacity: 0;
  transition: opacity var(--dur) var(--ease-out);
}

.file-splitter:hover::after,
.file-splitter.dragging::after {
  opacity: 1;
}

.splitter-grip {
  position: absolute;
  top: 50%;
  left: 50%;
  z-index: 1;
  width: 36px;
  height: 4px;
  border-radius: var(--radius-full);
  background: var(--border-strong);
  transform: translate(-50%, -50%);
  opacity: 0;
  transition: opacity var(--dur) var(--ease-out);
}

.file-splitter:hover .splitter-grip,
.file-splitter.dragging .splitter-grip {
  opacity: 1;
  background: var(--accent-solid);
}

.file-panel-slot {
  flex: 0 0 320px;
  min-height: 180px;
  max-height: 78%;
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.update-pill {
  border-color: transparent;
  background: var(--accent-soft);
  color: var(--accent);
}

.update-pill:hover {
  background: var(--accent-soft-strong);
}

.vault-pill {
  border-color: color-mix(in srgb, var(--warn) 38%, transparent);
  background: var(--warn-bg);
  color: var(--warn);
}

.vault-pill:hover {
  border-color: color-mix(in srgb, var(--warn) 55%, transparent);
}

.tab-split-badge {
  margin-inline-start: 4px;
  font-variant-numeric: tabular-nums;
}

.meta-sep {
  width: 1px;
  height: 16px;
  margin: 0 2px;
  background: var(--border-subtle);
}

.broadcast-toggle.is-on {
  border-color: color-mix(in srgb, var(--warn) 48%, transparent);
  background: var(--warn-bg);
  color: var(--warn);
}

.file-panel-slot.is-mobile-page {
  flex: 1 1 auto;
  min-height: 0;
  max-height: none;
}

.app-shell.is-mobile .welcome-stage {
  padding: 20px 16px;
}

.app-shell.is-mobile .welcome-title {
  font-size: var(--fs-2xl);
}

.app-shell.is-mobile .welcome-lead {
  font-size: var(--fs-md);
  margin: 8px 0 20px;
}

.app-shell.is-mobile .action-kbd,
.app-shell.is-mobile .shortcut-list {
  display: none;
}

.mobile-reconnect-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px max(10px, var(--safe-right)) 8px max(12px, var(--safe-left));
  border-top: 1px solid color-mix(in srgb, var(--warn) 38%, var(--border-color));
  background: color-mix(in srgb, var(--warn-bg) 75%, var(--bg-surface));
  flex: none;
}

.mobile-reconnect-text {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.mobile-reconnect-text strong {
  color: var(--warn);
  font-size: var(--fs-sm);
}

.mobile-reconnect-bar .btn {
  flex: none;
}

@media (max-width: 1080px) {
  .topbar-center {
    display: none;
  }
}
</style>
