<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { completionRecordHistory } from "@/api/completion";
import { isTauriRuntime } from "@/api/health";
import {
  encodeTerminalInput,
  formatIpcError,
  sessionAck,
  sessionConnect,
  sessionDisconnect,
  sessionHostKeyDecision,
  sessionInput,
  sessionResize,
} from "@/api/session";
import { useAppStore } from "@/stores/app";
import { useHostsStore } from "@/stores/hosts";
import { useSessionsStore, type SessionTab } from "@/stores/sessions";
import { useTransfersStore } from "@/stores/transfers";
import { useUpdaterStore } from "@/stores/updater";
import type { HostConfig } from "@/types/host";
import type {
  ConnectRequest,
  ErrorPayload,
  HostKeyDecision,
  TerminalEvent,
} from "@/types/session";

import HostSidebar from "@/components/hosts/HostSidebar.vue";
import HostEditorModal from "@/components/hosts/HostEditorModal.vue";
import CredentialsModal from "@/components/hosts/CredentialsModal.vue";
import ImportExportModal from "@/components/hosts/ImportExportModal.vue";
import SnippetsHistoryModal from "@/components/hosts/SnippetsHistoryModal.vue";
import SettingsModal from "@/components/hosts/SettingsModal.vue";
import QuickConnectModal from "@/components/hosts/QuickConnectModal.vue";
import HostKeyModal from "@/components/hosts/HostKeyModal.vue";
import AuthPromptModal, {
  type AuthPromptResult,
  type AuthPromptTarget,
} from "@/components/hosts/AuthPromptModal.vue";
import TerminalView from "@/components/terminal/TerminalView.vue";
import CommandBar from "@/components/terminal/CommandBar.vue";
import FilePanel from "@/components/sftp/FilePanel.vue";
import ConflictModal from "@/components/sftp/ConflictModal.vue";
import RemoteFileEditorModal from "@/components/sftp/RemoteFileEditorModal.vue";
import UpdateModal from "@/components/hosts/UpdateModal.vue";
import {
  CircleAlert,
  CloudDownload,
  Command,
  FileDown,
  FolderTree,
  Moon,
  PanelBottom,
  PanelLeft,
  Plus,
  RotateCw,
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
let updateCheckTimer: ReturnType<typeof setTimeout> | null = null;

const isMac =
  typeof navigator !== "undefined" &&
  /Mac|iPhone|iPad/i.test(navigator.userAgent);
const modKey = isMac ? "⌘" : "Ctrl";
const shortcutHints = {
  newTab: isMac ? ["⌘", "T"] : ["Ctrl", "Shift", "T"],
  closeTab: isMac ? ["⌘", "W"] : ["Ctrl", "Shift", "W"],
  switchTab: isMac ? ["⌘", "1-9"] : ["Alt", "1-9"],
  commandBar: [modKey, "/"],
  search: [modKey, "F"],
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
const quickConnectOpen = ref(false);
const pendingAuthPrompt = ref<{
  target: AuthPromptTarget;
  savedHost: HostConfig | null;
} | null>(null);

const commandBarRef = ref<InstanceType<typeof CommandBar> | null>(null);
const filePanelRef = ref<InstanceType<typeof FilePanel> | null>(null);

// Per-tab TerminalView component instances (kept mounted via v-show for zero scrollback loss)
const terminalRefs = new Map<string, InstanceType<typeof TerminalView>>();
const tabButtonRefs = new Map<string, HTMLButtonElement>();

function setTerminalRef(tabId: string, el: unknown) {
  if (el) {
    terminalRefs.set(tabId, el as InstanceType<typeof TerminalView>);
  } else {
    terminalRefs.delete(tabId);
  }
}

function setTabButtonRef(tabId: string, el: unknown) {
  if (el) {
    tabButtonRefs.set(tabId, el as HTMLButtonElement);
  } else {
    tabButtonRefs.delete(tabId);
  }
}

const activeTab = computed(() => sessions.activeTab);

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

  // New Quick Connect tab: macOS Cmd+T or Win/Linux Ctrl+Shift+T
  if (
    (event.metaKey && !event.ctrlKey && !event.shiftKey && key === "t") ||
    (event.ctrlKey && event.shiftKey && !event.metaKey && key === "t")
  ) {
    event.preventDefault();
    quickConnectOpen.value = true;
    return;
  }

  // Close active tab: macOS Cmd+W or Win/Linux Ctrl+Shift+W (never steals bash Ctrl+W)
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

  // Switch tab by index 1..9: macOS Cmd+1..9 or Win/Linux Alt+1..9
  if (
    /^[1-9]$/.test(key) &&
    ((event.metaKey && !event.ctrlKey && !event.altKey) ||
      (event.altKey && !event.ctrlKey && !event.metaKey))
  ) {
    const idx = Number.parseInt(key, 10) - 1;
    const target = sessions.tabs[idx];
    if (target) {
      event.preventDefault();
      selectAndRevealTab(target.tabId);
    }
    return;
  }

  // Previous / Next tab: Ctrl/Cmd + Shift + [ / ]
  if (
    (event.ctrlKey || event.metaKey) &&
    event.shiftKey &&
    (event.key === "[" || event.key === "{" || event.key === "]" || event.key === "}")
  ) {
    if (sessions.tabs.length > 1 && sessions.activeTabId) {
      event.preventDefault();
      const idx = sessions.tabs.findIndex(
        (t) => t.tabId === sessions.activeTabId,
      );
      if (idx !== -1) {
        const delta = event.key === "[" || event.key === "{" ? -1 : 1;
        const nextIdx =
          (idx + delta + sessions.tabs.length) % sessions.tabs.length;
        selectAndRevealTab(sessions.tabs[nextIdx].tabId);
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
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleGlobalShortcut);
  if (updateCheckTimer) {
    clearTimeout(updateCheckTimer);
    updateCheckTimer = null;
  }
});

function selectAndRevealTab(tabId: string) {
  sessions.selectTab(tabId);
  void nextTick(() => {
    tabButtonRefs.get(tabId)?.scrollIntoView({
      block: "nearest",
      inline: "nearest",
    });
  });
}

async function launchConnection(tab: SessionTab, isReconnect = false) {
  const liveTab = sessions.getTab(tab.tabId) ?? tab;
  if (!isTauriRuntime()) {
    liveTab.errorBanner =
      "当前处于浏览器预览模式，请通过 pnpm tauri dev 启动桌面端测试 SSH 连接。";
    return;
  }

  liveTab.errorBanner = null;
  liveTab.isReconnectSession = isReconnect;
  liveTab.state = "connecting";
  liveTab.sessionId = null;

  await nextTick();
  const term = terminalRefs.get(liveTab.tabId);
  const size = term?.getSize() ?? { cols: 80, rows: 24 };
  if (!isReconnect) {
    term?.clear();
  }
  const jumpHost = liveTab.connectRequest.jumpHostId
    ? hostsStore.findHostById(liveTab.connectRequest.jumpHostId)
    : undefined;
  const viaNote = jumpHost ? ` via ${jumpHost.name}` : "";
  term?.writeSystemLine(
    `[TermPulse] ${isReconnect ? "重新连接（新会话）" : "正在连接"} ${liveTab.username}@${liveTab.hostname}:${liveTab.port}${viaNote} (${size.cols}x${size.rows})…`,
  );

  const onEvent = (event: TerminalEvent) => {
    const targetTab = sessions.getTab(liveTab.tabId);
    if (!targetTab) {
      return;
    }
    const targetTerm = terminalRefs.get(liveTab.tabId);

    switch (event.type) {
      case "output": {
        const bytes = new Uint8Array(event.data);
        targetTerm?.writeChunk(bytes, () => {
          void sessionAck(event.sessionId, bytes.length);
        });
        break;
      }
      case "state_changed": {
        targetTab.state = event.state;
        if (event.state === "connected" && event.sessionId) {
          targetTab.sessionId = event.sessionId;
        }
        if (event.reason) {
          targetTab.errorBanner = event.reason;
        }
        if (event.state === "connected") {
          targetTab.errorBanner = null;
          if (sessions.activeTabId === targetTab.tabId) {
            targetTerm?.focus();
          }
        }
        break;
      }
      case "host_key_prompt": {
        sessions.pendingPrompt = {
          tabId: targetTab.tabId,
          challengeId: event.challengeId,
          challenge: event.challenge,
        };
        break;
      }
      case "closed": {
        targetTab.state = "disconnected";
        targetTab.sessionId = null;
        targetTab.isAlternateScreen = false;
        const codeInfo =
          event.exitStatus !== null ? ` (exit=${event.exitStatus})` : "";
        targetTerm?.writeSystemLine(`[TermPulse] 会话已关闭${codeInfo}`);
        break;
      }
    }
  };

  try {
    const res = await sessionConnect(
      {
        ...liveTab.connectRequest,
        cols: size.cols,
        rows: size.rows,
      },
      onEvent,
    );
    const currentTab = sessions.getTab(liveTab.tabId) ?? liveTab;
    currentTab.sessionId = res.sessionId;
    currentTab.state = "connected";
    if (sessions.activeTabId === currentTab.tabId) {
      term?.focus();
    }
  } catch (err) {
    const currentTab = sessions.getTab(liveTab.tabId) ?? liveTab;
    if (sessions.pendingPrompt?.tabId === currentTab.tabId) {
      sessions.pendingPrompt = null;
    }
    currentTab.state = "disconnected";
    currentTab.sessionId = null;
    const msg = formatIpcError(err);
    currentTab.errorBanner = msg;
    term?.writeSystemLine(`[TermPulse] 连接失败：${msg}`);

    const payload = err as Partial<ErrorPayload> | undefined;
    if (
      payload?.code === "AUTH_FAILED" ||
      payload?.code === "KEY_DECODE_FAILED"
    ) {
      const savedHost = currentTab.hostId
        ? hostsStore.findHostById(currentTab.hostId) ?? null
        : null;
      pendingAuthPrompt.value = {
        savedHost,
        target: {
          hostId: currentTab.hostId,
          tabId: currentTab.tabId,
          title: currentTab.title,
          hostname: currentTab.hostname,
          port: currentTab.port,
          username: currentTab.username,
          reason:
            payload.code === "KEY_DECODE_FAILED"
              ? "私钥解析或口令验证失败，请重新输入私钥/口令或改用密码登录。"
              : "服务器拒绝了当前凭据，请重新输入密码或更换认证方式。",
          canRemember: Boolean(savedHost && isTauriRuntime()),
        },
      };
    }
  }
}

async function handleConnectSavedHost(host: HostConfig) {
  const cred = hostsStore.findCredentialById(host.credentialId);
  if (!cred) {
    pendingAuthPrompt.value = {
      savedHost: host,
      target: {
        hostId: host.id,
        tabId: null,
        title: host.name,
        hostname: host.hostname,
        port: host.port,
        username: host.username,
        reason: null,
        canRemember: isTauriRuntime(),
      },
    };
    return;
  }

  const authType =
    cred.authType === "private_key"
      ? "private_key"
      : cred.authType === "agent"
        ? "agent"
        : "password";
  const tab = sessions.createTab({
    title: host.name,
    hostId: host.id,
    historyEnabled: host.historyEnabled,
    connectRequest: {
      hostId: host.id,
      credentialId: host.credentialId ?? undefined,
      jumpHostId: host.jumpHostId ?? undefined,
      hostname: host.hostname,
      port: host.port,
      username: host.username,
      authType,
      keepaliveSec: host.keepaliveSec,
    },
  });
  selectAndRevealTab(tab.tabId);
  await launchConnection(tab, false);
}

async function handleAuthPromptSubmit(result: AuthPromptResult) {
  const pending = pendingAuthPrompt.value;
  pendingAuthPrompt.value = null;
  if (!pending) {
    return;
  }
  const { target, savedHost } = pending;

  let boundCredentialId: string | undefined;
  if (result.remember && savedHost && isTauriRuntime()) {
    try {
      const existingCred = savedHost.credentialId
        ? hostsStore.findCredentialById(savedHost.credentialId)
        : undefined;
      const isShared =
        existingCred !== undefined &&
        hostsStore.hosts.filter((h) => h.credentialId === existingCred.id).length > 1;
      const updateId =
        existingCred &&
        existingCred.authType === result.authType &&
        !isShared
          ? existingCred.id
          : null;

      const cred = await hostsStore.saveCredential({
        id: updateId,
        name: updateId
          ? existingCred!.name
          : `${savedHost.name} (${savedHost.username}@${savedHost.hostname})`,
        authType: result.authType,
        secretValue:
          result.authType === "password"
            ? result.password ?? null
            : result.authType === "private_key"
              ? result.privateKeyPem ?? null
              : null,
        passphrase:
          result.authType === "private_key" ? result.passphrase ?? null : null,
      });
      boundCredentialId = cred.id;
      await hostsStore.saveHost({
        id: savedHost.id,
        groupId: savedHost.groupId,
        name: savedHost.name,
        hostname: savedHost.hostname,
        port: savedHost.port,
        username: savedHost.username,
        credentialId: cred.id,
        jumpHostId: savedHost.jumpHostId,
        keepaliveSec: savedHost.keepaliveSec,
        historyEnabled: savedHost.historyEnabled,
        tags: savedHost.tags,
        notes: savedHost.notes,
      });
    } catch {
      // Fall back to in-memory credentials if saving fails
      boundCredentialId = undefined;
    }
  }

  const nextReq: ConnectRequest = {
    hostId: savedHost?.id ?? target.hostId ?? undefined,
    credentialId: boundCredentialId,
    jumpHostId: savedHost?.jumpHostId ?? undefined,
    hostname: target.hostname,
    port: target.port,
    username: target.username,
    authType: result.authType,
    password:
      !boundCredentialId && result.authType === "password"
        ? result.password
        : undefined,
    privateKeyPem:
      !boundCredentialId && result.authType === "private_key"
        ? result.privateKeyPem
        : undefined,
    passphrase:
      !boundCredentialId && result.authType === "private_key"
        ? result.passphrase
        : undefined,
    keepaliveSec: savedHost?.keepaliveSec,
  };

  if (target.tabId) {
    const existingTab = sessions.getTab(target.tabId);
    if (existingTab) {
      existingTab.connectRequest = nextReq;
      await launchConnection(existingTab, false);
      return;
    }
  }

  const tab = sessions.createTab({
    title: target.title,
    hostId: savedHost?.id ?? null,
    historyEnabled: savedHost?.historyEnabled ?? false,
    connectRequest: nextReq,
  });
  selectAndRevealTab(tab.tabId);
  await launchConnection(tab, false);
}

async function handleQuickConnectSubmit(title: string, req: ConnectRequest) {
  const tab = sessions.createTab({
    title,
    hostId: req.hostId ?? null,
    historyEnabled: Boolean(
      req.hostId && hostsStore.settings.defaultHistoryEnabled,
    ),
    connectRequest: req,
  });
  selectAndRevealTab(tab.tabId);
  await launchConnection(tab, false);
}

async function handleReconnectTab(tab: SessionTab) {
  if (tab.sessionId) {
    try {
      await sessionDisconnect(tab.sessionId);
    } catch {
      // ignore disconnect errors before reconnect
    }
    tab.sessionId = null;
  }
  await launchConnection(tab, true);
}

async function handleCloseTab(tab: SessionTab) {
  if (tab.sessionId) {
    try {
      await sessionDisconnect(tab.sessionId);
    } catch {
      // ignore close errors
    }
  }
  sessions.removeTab(tab.tabId);
}

async function handleHostKeyDecision(
  challengeId: string,
  decision: HostKeyDecision,
) {
  sessions.pendingPrompt = null;
  try {
    await sessionHostKeyDecision(challengeId, decision);
  } catch (err) {
    if (activeTab.value) {
      activeTab.value.errorBanner = formatIpcError(err);
    }
  }
}

function handleTerminalData(tab: SessionTab, text: string) {
  if (!tab.sessionId || tab.state !== "connected") {
    return;
  }
  void sessionInput(tab.sessionId, encodeTerminalInput(text));
}

function handleTerminalResize(
  tab: SessionTab,
  size: { cols: number; rows: number },
) {
  if (!tab.sessionId || tab.state !== "connected") {
    return;
  }
  void sessionResize(tab.sessionId, size.cols, size.rows);
}

function handleCommandFill(commandText: string, directExecute: boolean) {
  const tab = activeTab.value;
  if (!tab || !tab.sessionId || tab.state !== "connected") {
    return;
  }
  const payload = directExecute ? `${commandText}\r` : commandText;
  void sessionInput(tab.sessionId, encodeTerminalInput(payload));

  // Record history only for hosts with historyEnabled and when skipHistoryOnce is unchecked
  if (
    tab.hostId &&
    tab.historyEnabled &&
    !tab.skipHistoryOnce &&
    isTauriRuntime()
  ) {
    void completionRecordHistory(tab.hostId, tab.username, commandText);
  }
  tab.skipHistoryOnce = false;
  terminalRefs.get(tab.tabId)?.focus();
}

function handleInsertPathIntoCommandBar(quotedPath: string) {
  const tab = activeTab.value;
  if (!tab) {
    return;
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
</script>

<template>
  <div class="app-shell">
    <header class="app-topbar">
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

      <div v-if="activeTab" class="topbar-center" aria-hidden="true">
        <span class="status-dot" :data-state="activeTab.state" />
        <span class="crumb-host">{{ activeTab.title }}</span>
        <span class="crumb-addr">
          {{ activeTab.username }}@{{ activeTab.hostname }}:{{ activeTab.port }}
        </span>
      </div>

      <div class="topbar-right">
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
        v-show="showSidebar"
        @connect-host="handleConnectSavedHost"
        @new-host="openNewHostModal"
        @edit-host="openEditHostModal"
        @quick-connect="quickConnectOpen = true"
        @open-credentials="credentialsOpen = true"
        @open-import-export="importExportOpen = true"
        @open-snippets="snippetInitialCommand = undefined; snippetsOpen = true"
        @open-settings="settingsOpen = true"
        @seed-docker-hosts="handleSeedDockerHosts"
        @fill-command="handleUseSnippetOrHistory"
      />

      <main ref="workspaceColRef" class="workspace-col">
        <!-- Single-row horizontally scrollable tablist -->
        <div v-if="sessions.tabs.length > 0" class="tab-strip">
          <div class="tablist" role="tablist" aria-label="SSH 会话标签">
            <div
              v-for="tab in sessions.tabs"
              :key="tab.tabId"
              class="tab-wrap"
              :class="{ 'is-active': tab.tabId === sessions.activeTabId }"
            >
              <button
                :id="`tab-${tab.tabId}`"
                :ref="(el) => setTabButtonRef(tab.tabId, el)"
                type="button"
                role="tab"
                :aria-selected="tab.tabId === sessions.activeTabId"
                class="tab-btn"
                :title="`${tab.username}@${tab.hostname}:${tab.port}`"
                @click="selectAndRevealTab(tab.tabId)"
              >
                <span class="status-dot" :data-state="tab.state" aria-hidden="true" />
                <span class="tab-title">{{ tab.title }}</span>
              </button>
              <button
                type="button"
                class="tab-close"
                :aria-label="`关闭 ${tab.title}`"
                :title="`关闭 (${shortcutHints.closeTab.join('+')})`"
                @click="handleCloseTab(tab)"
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
            <span v-if="activeTab.isAlternateScreen" class="badge badge-pill badge-accent">
              全屏程序
            </span>
            <button
              v-if="activeTab.state === 'disconnected'"
              type="button"
              class="btn btn-primary btn-sm"
              @click="handleReconnectTab(activeTab)"
            >
              <RotateCw />
              重新连接
            </button>
            <button
              v-else-if="activeTab.state === 'connected'"
              type="button"
              class="btn btn-ghost btn-sm"
              :title="`在终端中搜索 (${shortcutHints.search.join('+')})`"
              @click="terminalRefs.get(activeTab.tabId)?.openSearch()"
            >
              <Search />
              搜索
            </button>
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
          <div class="welcome">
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
                <dt>切换标签</dt>
                <dd><kbd v-for="k in shortcutHints.switchTab" :key="k" class="kbd">{{ k }}</kbd></dd>
              </div>
              <div>
                <dt>关闭标签</dt>
                <dd><kbd v-for="k in shortcutHints.closeTab" :key="k" class="kbd">{{ k }}</kbd></dd>
              </div>
            </dl>
          </div>
        </section>

        <!-- Active multi-tab terminal stack (v-show preserves full xterm scrollback per tab) -->
        <template v-else>
          <div class="terminal-stack">
            <div
              v-for="tab in sessions.tabs"
              v-show="tab.tabId === sessions.activeTabId"
              :key="tab.tabId"
              role="tabpanel"
              :aria-labelledby="`tab-${tab.tabId}`"
              class="terminal-panel"
            >
              <TerminalView
                :ref="(el) => setTerminalRef(tab.tabId, el)"
                :visible="tab.tabId === sessions.activeTabId"
                :font-size="hostsStore.settings.fontSize"
                :scrollback="hostsStore.settings.scrollback"
                :theme-id="hostsStore.settings.terminalTheme"
                :enable-webgl="hostsStore.settings.enableWebgl"
                :enable-inline-popup="hostsStore.settings.enableInlinePopup"
                :session-id="tab.sessionId"
                :host-id="tab.hostId"
                :username="tab.username"
                :target-label="tab.title"
                :is-connected="tab.state === 'connected'"
                :home-dir="tab.homeDir"
                :remote-cwd="tab.remoteCwd"
                @data="(text) => handleTerminalData(tab, text)"
                @resize="(size) => handleTerminalResize(tab, size)"
                @alternate-screen-change="(v) => (tab.isAlternateScreen = v)"
                @cwd-change="(cwd) => (tab.remoteCwd = cwd)"
              />
            </div>
          </div>

          <CommandBar
            v-if="showCommandBar && activeTab"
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
            @fill="handleCommandFill"
            @save-snippet="handleOpenSaveSnippet"
            @return-focus="terminalRefs.get(activeTab.tabId)?.focus()"
          />

          <template v-if="showFilePanel && activeTab">
            <div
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
              class="file-panel-slot"
              :style="{
                flexBasis: filePanelMaximized ? '70%' : `${filePanelHeight}px`,
              }"
            >
              <FilePanel
                ref="filePanelRef"
                v-model:current-dir="activeTab.sftpDir"
                v-model:follow-terminal-cwd="activeTab.followTerminalCwd"
                :tab-id="activeTab.tabId"
                :session-id="activeTab.sessionId"
                :is-connected="activeTab.state === 'connected'"
                :remote-cwd="activeTab.remoteCwd"
                :maximized="filePanelMaximized"
                @home-dir-detected="handleHomeDirDetected"
                @insert-path-to-command="handleInsertPathIntoCommandBar"
                @edit-file="handleOpenRemoteEditor"
                @toggle-maximize="filePanelMaximized = !filePanelMaximized"
                @collapse="showFilePanel = false"
              />
            </div>
          </template>
        </template>
      </main>
    </div>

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
      @open-credentials="credentialsOpen = true"
    />

    <CredentialsModal
      :open="credentialsOpen"
      @close="credentialsOpen = false"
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

    <SettingsModal :open="settingsOpen" @close="settingsOpen = false" />

    <QuickConnectModal
      :open="quickConnectOpen"
      @close="quickConnectOpen = false"
      @connect="handleQuickConnectSubmit"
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

@media (max-width: 1080px) {
  .topbar-center {
    display: none;
  }
}
</style>
