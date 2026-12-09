import { nextTick, ref } from "vue";
import { completionRecordHistory } from "@/api/completion";
import { isTauriRuntime } from "@/api/health";
import {
  buildTmuxAttachCommand,
  encodeTerminalInput,
  formatIpcError,
  sessionAck,
  sessionAuthReply,
  sessionConnect,
  sessionDisconnect,
  sessionHostKeyDecision,
  sessionInput,
  sessionListTmux,
  sessionResize,
} from "@/api/session";
import type {
  AuthPromptResult,
  AuthPromptTarget,
} from "@/components/hosts/AuthPromptModal.vue";
import type TerminalView from "@/components/terminal/TerminalView.vue";
import { t } from "@/i18n";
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

export const AUTO_RECONNECT_MAX_ATTEMPTS = 3;
export const AUTO_RECONNECT_BASE_DELAY_MS = 2000;
export const STARTUP_COMMAND_DELAY_MS = 450;

const NON_RETRYABLE_RECONNECT_CODES = new Set([
  "VAULT_LOCKED",
  "AUTH_FAILED",
  "KEY_DECODE_FAILED",
  "HOST_KEY_CHANGED",
  "HOST_KEY_REJECTED",
  "INVALID_ARGUMENT",
]);

/**
 * Computes exponential backoff delay (2s -> 4s -> 8s) for automatic reconnect attempts.
 * Returns null once attempts >= maxAttempts.
 */
export function computeAutoReconnectDelayMs(
  attemptIndex: number,
  maxAttempts = AUTO_RECONNECT_MAX_ATTEMPTS,
  baseDelayMs = AUTO_RECONNECT_BASE_DELAY_MS,
): number | null {
  if (attemptIndex < 0 || attemptIndex >= maxAttempts) {
    return null;
  }
  return baseDelayMs * 2 ** attemptIndex;
}

/**
 * Decides whether a closed session event should trigger automatic reconnect.
 * Skips user-initiated disconnects and clean shell exits (exitStatus === 0).
 */
export function shouldScheduleAutoReconnect(params: {
  autoReconnect: boolean;
  manualDisconnect: boolean;
  exitStatus: number | null;
  attemptsSoFar: number;
  maxAttempts?: number;
}): boolean {
  if (!params.autoReconnect || params.manualDisconnect) {
    return false;
  }
  if (params.exitStatus === 0) {
    return false;
  }
  return params.attemptsSoFar < (params.maxAttempts ?? AUTO_RECONNECT_MAX_ATTEMPTS);
}

export function isRetryableReconnectErrorCode(code: string | undefined): boolean {
  if (!code) {
    return true;
  }
  return !NON_RETRYABLE_RECONNECT_CODES.has(code);
}

export function buildHostCredentialUpdatePayload(
  savedHost: HostConfig,
  credentialId: string,
) {
  return {
    id: savedHost.id,
    groupId: savedHost.groupId,
    name: savedHost.name,
    hostname: savedHost.hostname,
    port: savedHost.port,
    username: savedHost.username,
    credentialId,
    jumpHostId: savedHost.jumpHostId,
    proxyJson: savedHost.proxyJson,
    keepaliveSec: savedHost.keepaliveSec,
    historyEnabled: savedHost.historyEnabled,
    tags: [...savedHost.tags],
    notes: savedHost.notes,
    startupCommand: savedHost.startupCommand,
    envColor: savedHost.envColor,
    autoReconnect: savedHost.autoReconnect,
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
  const connectionEpoch = new Map<string, number>();
  const manualDisconnectTabIds = new Set<string>();
  const startupCommandTimers = new Map<string, ReturnType<typeof setTimeout>>();
  const autoReconnectState = new Map<
    string,
    { timer: ReturnType<typeof setTimeout> | null; attempts: number }
  >();

  function cancelStartupCommand(tabId: string) {
    const timer = startupCommandTimers.get(tabId);
    if (timer !== undefined) {
      clearTimeout(timer);
      startupCommandTimers.delete(tabId);
    }
  }

  function cancelAutoReconnect(tabId: string) {
    const entry = autoReconnectState.get(tabId);
    if (entry?.timer) {
      clearTimeout(entry.timer);
    }
    autoReconnectState.delete(tabId);
  }

  function scheduleStartupCommand(
    tabId: string,
    sessionId: string,
    epoch: number,
    startupCmd: string,
  ) {
    cancelStartupCommand(tabId);
    const timer = setTimeout(() => {
      startupCommandTimers.delete(tabId);
      const live = sessions.getTab(tabId);
      if (
        !live ||
        live.sessionId !== sessionId ||
        live.state !== "connected" ||
        live.isAlternateScreen ||
        connectionEpoch.get(tabId) !== epoch
      ) {
        return;
      }
      terminalRefs
        .get(tabId)
        ?.writeSystemLine(t("session.startupExecuted", { command: startupCmd }));
      void sessionInput(sessionId, encodeTerminalInput(`${startupCmd}\r`)).catch(
        () => {},
      );
    }, STARTUP_COMMAND_DELAY_MS);
    startupCommandTimers.set(tabId, timer);
  }

  function scheduleAutoReconnect(tabId: string) {
    const prev = autoReconnectState.get(tabId);
    if (prev?.timer) {
      clearTimeout(prev.timer);
    }
    const attemptIndex = prev?.attempts ?? 0;
    const delayMs = computeAutoReconnectDelayMs(attemptIndex);
    if (delayMs === null) {
      autoReconnectState.delete(tabId);
      const tab = sessions.getTab(tabId);
      if (tab) {
        tab.errorBanner = t("session.autoReconnectExhausted", {
          max: AUTO_RECONNECT_MAX_ATTEMPTS,
        });
      }
      return;
    }

    const attemptNumber = attemptIndex + 1;
    const delaySec = Math.round(delayMs / 1000);
    const tab = sessions.getTab(tabId);
    if (tab) {
      tab.errorBanner = t("session.autoReconnectBanner", {
        delay: delaySec,
        attempt: attemptNumber,
        max: AUTO_RECONNECT_MAX_ATTEMPTS,
      });
    }
    terminalRefs
      .get(tabId)
      ?.writeSystemLine(
        t("session.autoReconnectLog", {
          delay: delaySec,
          attempt: attemptNumber,
          max: AUTO_RECONNECT_MAX_ATTEMPTS,
        }),
      );

    const timer = setTimeout(() => {
      const current = autoReconnectState.get(tabId);
      if (current) {
        current.timer = null;
      }
      const live = sessions.getTab(tabId);
      if (
        !live ||
        live.state !== "disconnected" ||
        !live.autoReconnect ||
        manualDisconnectTabIds.has(tabId)
      ) {
        return;
      }
      void launchConnection(live, true, true);
    }, delayMs);

    autoReconnectState.set(tabId, { timer, attempts: attemptNumber });
  }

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

  async function launchConnection(
    tab: SessionTab,
    isReconnect = false,
    isAutoReconnectAttempt = false,
  ) {
    const liveTab = sessions.getTab(tab.tabId) ?? tab;
    if (!isTauriRuntime()) {
      liveTab.errorBanner = t("session.previewModeBanner");
      return;
    }

    const epoch = (connectionEpoch.get(liveTab.tabId) ?? 0) + 1;
    connectionEpoch.set(liveTab.tabId, epoch);
    cancelStartupCommand(liveTab.tabId);
    if (!isAutoReconnectAttempt) {
      cancelAutoReconnect(liveTab.tabId);
    }

    liveTab.errorBanner = null;
    liveTab.isReconnectSession = isReconnect;
    liveTab.state = "connecting";
    liveTab.sessionId = null;
    liveTab.tmuxAvailable = false;
    liveTab.tmuxSessions = [];
    liveTab.tmuxBannerDismissed = false;
    liveTab.telemetryHistory = [];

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
      t(isReconnect ? "session.reconnectingLog" : "session.connectingLog", {
        user: liveTab.username,
        host: liveTab.hostname,
        port: liveTab.port,
        via: viaNote,
        cols: size.cols,
        rows: size.rows,
      }),
    );

    const onEvent = (event: TerminalEvent) => {
      if (connectionEpoch.get(liveTab.tabId) !== epoch) {
        return;
      }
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
          cancelStartupCommand(targetTab.tabId);
          targetTab.state = "disconnected";
          targetTab.sessionId = null;
          targetTab.isAlternateScreen = false;
          const codeInfo =
            event.exitStatus !== null ? ` (exit=${event.exitStatus})` : "";
          targetTerm?.writeSystemLine(t("session.closedLog", { codeInfo }));
          const attemptsSoFar =
            autoReconnectState.get(targetTab.tabId)?.attempts ?? 0;
          if (
            shouldScheduleAutoReconnect({
              autoReconnect: targetTab.autoReconnect,
              manualDisconnect: manualDisconnectTabIds.has(targetTab.tabId),
              exitStatus: event.exitStatus,
              attemptsSoFar,
            })
          ) {
            scheduleAutoReconnect(targetTab.tabId);
          }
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
      const currentTab = sessions.getTab(liveTab.tabId);
      if (!currentTab || connectionEpoch.get(liveTab.tabId) !== epoch) {
        void sessionDisconnect(res.sessionId).catch(() => {});
        return;
      }
      cancelAutoReconnect(currentTab.tabId);
      currentTab.sessionId = res.sessionId;
      currentTab.state = "connected";
      currentTab.errorBanner = null;
      if (sessions.activeTabId === currentTab.tabId) {
        term?.focus();
      }
      void probeTmuxForTab(currentTab.tabId, res.sessionId, false);
      const startupCmd = currentTab.startupCommand.trim();
      if (startupCmd) {
        scheduleStartupCommand(currentTab.tabId, res.sessionId, epoch, startupCmd);
      }
    } catch (err) {
      if (connectionEpoch.get(liveTab.tabId) !== epoch) {
        return;
      }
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
      term?.writeSystemLine(t("session.failedLog", { message: msg }));

      const payload = err as Partial<ErrorPayload> | undefined;
      if (
        isAutoReconnectAttempt &&
        currentTab.autoReconnect &&
        !manualDisconnectTabIds.has(currentTab.tabId) &&
        isRetryableReconnectErrorCode(payload?.code)
      ) {
        scheduleAutoReconnect(currentTab.tabId);
        return;
      }
      cancelAutoReconnect(currentTab.tabId);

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
                ? t("session.keyDecodeFailed")
                : t("session.authRejected"),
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
      envColor: host.envColor,
      startupCommand: host.startupCommand,
      autoReconnect: host.autoReconnect,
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
          sessions.activeTab.errorBanner = t("session.maxPanesBanner", {
            max: MAX_PANES_PER_WORKSPACE,
          });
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
      envColor: sourceTab.envColor,
      startupCommand: sourceTab.startupCommand,
      autoReconnect: sourceTab.autoReconnect,
      connectRequest: { ...sourceTab.connectRequest },
    });
    if (!cloned) {
      sourceTab.errorBanner = t("session.maxPanesBanner", {
        max: MAX_PANES_PER_WORKSPACE,
      });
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
        await hostsStore.saveHost(
          buildHostCredentialUpdatePayload(savedHost, cred.id),
        );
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
      envColor: savedHost?.envColor ?? "",
      startupCommand: savedHost?.startupCommand ?? "",
      autoReconnect: savedHost?.autoReconnect ?? false,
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
    cancelAutoReconnect(tab.tabId);
    cancelStartupCommand(tab.tabId);
    manualDisconnectTabIds.add(tab.tabId);
    if (tab.sessionId) {
      try {
        await sessionDisconnect(tab.sessionId);
      } catch {
        // ignore disconnect errors before reconnect
      }
      tab.sessionId = null;
    }
    manualDisconnectTabIds.delete(tab.tabId);
    await launchConnection(tab, true);
  }

  async function handleCloseTab(tab: SessionTab) {
    cancelAutoReconnect(tab.tabId);
    cancelStartupCommand(tab.tabId);
    manualDisconnectTabIds.add(tab.tabId);
    if (tab.sessionId) {
      try {
        await sessionDisconnect(tab.sessionId);
      } catch {
        // ignore close errors
      }
    }
    sessions.removeTab(tab.tabId);
    manualDisconnectTabIds.delete(tab.tabId);
    connectionEpoch.delete(tab.tabId);
  }

  async function handleCloseWorkspace(workspaceId: string) {
    const wsTabs = sessions.getWorkspaceTabs(workspaceId);
    for (const tab of wsTabs) {
      cancelAutoReconnect(tab.tabId);
      cancelStartupCommand(tab.tabId);
      manualDisconnectTabIds.add(tab.tabId);
      if (tab.sessionId) {
        try {
          await sessionDisconnect(tab.sessionId);
        } catch {
          // ignore close errors
        }
      }
    }
    sessions.removeWorkspace(workspaceId);
    for (const tab of wsTabs) {
      manualDisconnectTabIds.delete(tab.tabId);
      connectionEpoch.delete(tab.tabId);
    }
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

  const tmuxProbingTabId = ref<string | null>(null);

  async function probeTmuxForTab(
    tabId: string,
    sessionId: string,
    revealIfFound = true,
  ) {
    if (!isTauriRuntime()) {
      return;
    }
    tmuxProbingTabId.value = tabId;
    try {
      const res = await sessionListTmux(sessionId);
      const target = sessions.getTab(tabId);
      if (!target || target.sessionId !== sessionId || target.state !== "connected") {
        return;
      }
      target.tmuxAvailable = res.available;
      target.tmuxSessions = res.sessions;
      if (revealIfFound && res.sessions.length > 0) {
        target.tmuxBannerDismissed = false;
      }
    } catch {
      // Ignore transient probe errors; tmux detection is strictly best-effort
    } finally {
      if (tmuxProbingTabId.value === tabId) {
        tmuxProbingTabId.value = null;
      }
    }
  }

  async function attachTmuxSession(tab: SessionTab, sessionName: string) {
    if (!tab.sessionId || tab.state !== "connected" || tab.isAlternateScreen) {
      return;
    }
    const cmd = buildTmuxAttachCommand(sessionName);
    await sessionInput(tab.sessionId, encodeTerminalInput(`${cmd}\r`));
    tab.tmuxBannerDismissed = true;
    terminalRefs.get(tab.tabId)?.focus();
  }

  return {
    terminalRefs,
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
    launchConnection,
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
  };
}
