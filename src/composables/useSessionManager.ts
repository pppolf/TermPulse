import { nextTick, ref } from "vue";
import { completionRecordHistory } from "@/api/completion";
import { isTauriRuntime } from "@/api/health";
import {
  encodeTerminalInput,
  formatIpcError,
  sessionAck,
  sessionAuthReply,
  sessionConnect,
  sessionDisconnect,
  sessionHostKeyDecision,
  sessionInput,
  sessionResize,
} from "@/api/session";
import type {
  AuthPromptResult,
  AuthPromptTarget,
} from "@/components/hosts/AuthPromptModal.vue";
import type TerminalView from "@/components/terminal/TerminalView.vue";
import { useHostsStore } from "@/stores/hosts";
import {
  MAX_PANES_PER_WORKSPACE,
  useSessionsStore,
  type SessionTab,
} from "@/stores/sessions";
import type { HostConfig } from "@/types/host";
import type {
  AuthType,
  ConnectRequest,
  ErrorPayload,
  HostKeyDecision,
  TerminalEvent,
} from "@/types/session";
import type { SplitDirection } from "@/utils/paneTree";

export interface PendingAuthPromptState {
  target: AuthPromptTarget;
  savedHost: HostConfig | null;
  splitOptions?: {
    direction: SplitDirection;
    targetTabId: string;
  };
}

export function useSessionManager(options: {
  onVaultLocked: () => void;
  onRevealWorkspace?: (workspaceId: string) => void;
}) {
  const hostsStore = useHostsStore();
  const sessions = useSessionsStore();

  const terminalRefs = new Map<string, InstanceType<typeof TerminalView>>();
  const pendingAuthPrompt = ref<PendingAuthPromptState | null>(null);

  function setTerminalRef(tabId: string, el: unknown) {
    if (el) {
      terminalRefs.set(tabId, el as InstanceType<typeof TerminalView>);
    } else {
      terminalRefs.delete(tabId);
    }
  }

  function focusActiveTerminal() {
    const active = sessions.activeTab;
    if (active) {
      terminalRefs.get(active.tabId)?.focus();
    }
  }

  function openSearchInActiveTerminal() {
    const active = sessions.activeTab;
    if (active) {
      terminalRefs.get(active.tabId)?.openSearch();
    }
  }

  function copyActiveSelection() {
    const active = sessions.activeTab;
    if (active) {
      void terminalRefs.get(active.tabId)?.copySelection(false);
    }
  }

  function pasteActiveClipboard() {
    const active = sessions.activeTab;
    if (active) {
      void terminalRefs.get(active.tabId)?.pasteFromClipboard();
    }
  }

  function clearActiveTerminal() {
    const active = sessions.activeTab;
    if (active) {
      terminalRefs.get(active.tabId)?.clear();
    }
  }

  function exportActiveLog() {
    const active = sessions.activeTab;
    if (active) {
      void terminalRefs.get(active.tabId)?.exportTerminalLog();
    }
  }

  function sendTextToActiveTerminal(text: string) {
    const active = sessions.activeTab;
    if (!active || !text) {
      return;
    }
    handleTerminalData(active, text);
  }

  function writeSystemLineToTab(tabId: string, line: string) {
    terminalRefs.get(tabId)?.writeSystemLine(line);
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
        case "auth_prompt": {
          sessions.pendingKbdAuthPrompt = {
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
      if (sessions.pendingKbdAuthPrompt?.tabId === currentTab.tabId) {
        sessions.pendingKbdAuthPrompt = null;
      }
      currentTab.state = "disconnected";
      currentTab.sessionId = null;
      const msg = formatIpcError(err);
      currentTab.errorBanner = msg;
      term?.writeSystemLine(`[TermPulse] 连接失败：${msg}`);

      const payload = err as Partial<ErrorPayload> | undefined;
      if (payload?.code === "VAULT_LOCKED") {
        options.onVaultLocked();
      } else if (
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

  function revealTabWorkspace(tabId: string) {
    const ws = sessions.findWorkspaceByTabId(tabId);
    if (ws) {
      options.onRevealWorkspace?.(ws.workspaceId);
    }
  }

  async function connectSavedHost(
    host: HostConfig,
    splitOptions?: { direction: SplitDirection; targetTabId?: string },
  ) {
    const cred = hostsStore.findCredentialById(host.credentialId);
    const resolvedTargetTabId = splitOptions?.targetTabId ?? sessions.activeTabId ?? undefined;
    if (!cred) {
      pendingAuthPrompt.value = {
        savedHost: host,
        splitOptions:
          splitOptions && resolvedTargetTabId
            ? { direction: splitOptions.direction, targetTabId: resolvedTargetTabId }
            : undefined,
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

    const authType: AuthType =
      cred.authType === "private_key"
        ? "private_key"
        : cred.authType === "agent"
          ? "agent"
          : cred.authType === "keyboard_interactive"
            ? "keyboard_interactive"
            : "password";
    const createParams = {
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
    };

    let tab: SessionTab | null;
    if (splitOptions && resolvedTargetTabId) {
      tab = sessions.createSplitPane(
        resolvedTargetTabId,
        splitOptions.direction,
        createParams,
      );
      if (!tab) {
        if (sessions.activeTab) {
          sessions.activeTab.errorBanner = `单个工作区最多支持 ${MAX_PANES_PER_WORKSPACE} 个分屏窗格。`;
        }
        return;
      }
    } else {
      tab = sessions.createTab(createParams);
    }

    revealTabWorkspace(tab.tabId);
    await launchConnection(tab, false);
  }

  async function splitClonePane(
    sourceTab: SessionTab,
    direction: SplitDirection,
  ) {
    const cloned = sessions.createSplitPane(sourceTab.tabId, direction, {
      title: sourceTab.title,
      hostId: sourceTab.hostId,
      historyEnabled: sourceTab.historyEnabled,
      connectRequest: { ...sourceTab.connectRequest },
    });
    if (!cloned) {
      sourceTab.errorBanner = `单个工作区最多支持 ${MAX_PANES_PER_WORKSPACE} 个分屏窗格。`;
      return;
    }
    revealTabWorkspace(cloned.tabId);
    await launchConnection(cloned, false);
  }

  async function handleAuthPromptSubmit(result: AuthPromptResult) {
    const pending = pendingAuthPrompt.value;
    pendingAuthPrompt.value = null;
    if (!pending) {
      return;
    }
    const { target, savedHost, splitOptions } = pending;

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

    const createParams = {
      title: target.title,
      hostId: savedHost?.id ?? null,
      historyEnabled: savedHost?.historyEnabled ?? false,
      connectRequest: nextReq,
    };

    const tab = splitOptions
      ? sessions.createSplitPane(
          splitOptions.targetTabId,
          splitOptions.direction,
          createParams,
        )
      : sessions.createTab(createParams);
    if (!tab) {
      return;
    }
    revealTabWorkspace(tab.tabId);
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
    revealTabWorkspace(tab.tabId);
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

  async function handleCloseWorkspace(workspaceId: string) {
    const wsTabs = sessions.getWorkspaceTabs(workspaceId);
    for (const tab of wsTabs) {
      if (tab.sessionId) {
        try {
          await sessionDisconnect(tab.sessionId);
        } catch {
          // ignore close errors
        }
      }
    }
    sessions.removeWorkspace(workspaceId);
  }

  async function handleHostKeyDecision(
    challengeId: string,
    decision: HostKeyDecision,
  ) {
    sessions.pendingPrompt = null;
    try {
      await sessionHostKeyDecision(challengeId, decision);
    } catch (err) {
      if (sessions.activeTab) {
        sessions.activeTab.errorBanner = formatIpcError(err);
      }
    }
  }

  async function handleKbdAuthSubmit(answers: string[]) {
    const pending = sessions.pendingKbdAuthPrompt;
    sessions.pendingKbdAuthPrompt = null;
    if (!pending) {
      return;
    }
    try {
      await sessionAuthReply(pending.challengeId, answers);
    } catch (err) {
      if (sessions.activeTab) {
        sessions.activeTab.errorBanner = formatIpcError(err);
      }
    }
  }

  async function handleKbdAuthCancel() {
    const pending = sessions.pendingKbdAuthPrompt;
    sessions.pendingKbdAuthPrompt = null;
    if (!pending) {
      return;
    }
    try {
      await sessionAuthReply(pending.challengeId, null);
    } catch {
      // ignore expired challenge on cancel
    }
  }

  function handleTerminalData(tab: SessionTab, text: string) {
    const { targets } = sessions.getInputTargetTabs(tab.tabId);
    if (targets.length === 0) {
      return;
    }
    const bytes = encodeTerminalInput(text);
    for (const target of targets) {
      if (target.sessionId) {
        void sessionInput(target.sessionId, bytes);
      }
    }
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

  async function handleCommandFill(
    commandText: string,
    directExecute: boolean,
  ) {
    const tab = sessions.activeTab;
    if (!tab || !tab.sessionId || tab.state !== "connected") {
      return;
    }

    const { targets } = sessions.getInputTargetTabs(tab.tabId);
    const payload = directExecute ? `${commandText}\r` : commandText;
    const bytes = encodeTerminalInput(payload);

    for (const target of targets) {
      if (!target.sessionId) {
        continue;
      }
      await sessionInput(target.sessionId, bytes);
      if (
        target.hostId &&
        target.historyEnabled &&
        !target.skipHistoryOnce &&
        isTauriRuntime()
      ) {
        void completionRecordHistory(target.hostId, target.username, commandText);
      }
    }

    tab.draft = "";
    tab.skipHistoryOnce = false;
    terminalRefs.get(tab.tabId)?.focus();
  }

  return {
    terminalRefs,
    pendingAuthPrompt,
    setTerminalRef,
    focusActiveTerminal,
    openSearchInActiveTerminal,
    copyActiveSelection,
    pasteActiveClipboard,
    clearActiveTerminal,
    exportActiveLog,
    sendTextToActiveTerminal,
    writeSystemLineToTab,
    launchConnection,
    connectSavedHost,
    splitClonePane,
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
  };
}
