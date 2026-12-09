<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  ArrowLeft,
  ArrowLeftRight,
  ArrowRight,
  Cable,
  Check,
  CircleAlert,
  Copy,
  Globe,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Save,
  Square,
  Trash2,
  X,
} from "@lucide/vue";
import { isTauriRuntime } from "@/api/health";
import {
  getPortForwardErrorHint,
  portForwardListActive,
  portForwardRuleDelete,
  portForwardRuleList,
  portForwardRuleUpsert,
  portForwardStart,
  portForwardStop,
} from "@/api/forwards";
import { formatIpcError } from "@/api/session";
import { useI18n } from "@/i18n";
import type {
  ActivePortForwardInfo,
  PortForwardKind,
  PortForwardRule,
} from "@/types/host";
import { formatBytes } from "@/utils/sftpFormat";

const props = defineProps<{
  open: boolean;
  sessionId: string | null;
  hostId: string | null;
  targetLabel: string;
  isConnected: boolean;
}>();

const emit = defineEmits<{
  close: [];
  activeCountChange: [count: number];
}>();

const { t } = useI18n();
const dialogRef = ref<HTMLDialogElement | null>(null);
const activeForwards = ref<ActivePortForwardInfo[]>([]);
const savedRules = ref<PortForwardRule[]>([]);
const loading = ref(false);
const busyKey = ref<string | null>(null);
const errorText = ref<string | null>(null);
const errorHint = ref<string | null>(null);

// Form state (create / edit rule or start ad-hoc tunnel)
const editingRuleId = ref<string | null>(null);
const formKind = ref<PortForwardKind>("local");
const formName = ref("");
const formBindHost = ref("127.0.0.1");
const formBindPort = ref("13306");
const formTargetHost = ref("127.0.0.1");
const formTargetPort = ref("3306");
const formAutoStart = ref(false);

let pollTimer: ReturnType<typeof setInterval> | null = null;
let refreshSeq = 0;

// Copy-button feedback state (Invoker Commands + CommandEvent feature-detected click fallback)
const copyTimers = new WeakMap<HTMLButtonElement, ReturnType<typeof setTimeout>>();
let lastCopyAnnouncement = "";

const canControlLive = computed(
  () => Boolean(props.sessionId && props.isConnected && isTauriRuntime()),
);

const canPersistRules = computed(() => Boolean(props.hostId && isTauriRuntime()));

const activeByRuleId = computed(() => {
  const map = new Map<string, ActivePortForwardInfo>();
  for (const item of activeForwards.value) {
    if (item.ruleId) {
      map.set(item.ruleId, item);
    }
  }
  return map;
});

const kindHint = computed(() => {
  switch (formKind.value) {
    case "local":
      return t("pf.hintLocal");
    case "remote":
      return t("pf.hintRemote");
    case "dynamic":
      return t("pf.hintDynamic");
  }
});

watch(formKind, (next, prev) => {
  if (editingRuleId.value) {
    return;
  }
  if (next === "dynamic" && (formBindPort.value === "13306" || formBindPort.value === "8080")) {
    formBindPort.value = "1080";
  } else if (next === "remote" && (formBindPort.value === "13306" || formBindPort.value === "1080")) {
    formBindPort.value = "8080";
    if (formTargetPort.value === "3306") {
      formTargetPort.value = "3000";
    }
  } else if (next === "local" && (prev === "dynamic" || formBindPort.value === "1080")) {
    formBindPort.value = "13306";
    if (!formTargetPort.value || formTargetPort.value === "0") {
      formTargetPort.value = "3306";
    }
  }
});

function kindShortLabel(kind: PortForwardKind): string {
  switch (kind) {
    case "local":
      return t("pf.kindShortLocal");
    case "remote":
      return t("pf.kindShortRemote");
    case "dynamic":
      return t("pf.kindShortDynamic");
  }
}

function kindBadgeClass(kind: PortForwardKind): string {
  switch (kind) {
    case "local":
      return "badge-accent";
    case "remote":
      return "badge-warn";
    case "dynamic":
      return "badge-success";
  }
}

function endpointText(item: Pick<ActivePortForwardInfo, "kind" | "bindHost" | "bindPort">): string {
  const host = item.bindHost.includes(":") ? `[${item.bindHost}]` : item.bindHost;
  if (item.kind === "dynamic") {
    return `socks5://${host}:${item.bindPort}`;
  }
  return `${host}:${item.bindPort}`;
}

function targetText(item: Pick<ActivePortForwardInfo, "targetHost" | "targetPort">): string {
  const host = item.targetHost.includes(":") ? `[${item.targetHost}]` : item.targetHost;
  return `${host}:${item.targetPort}`;
}

function endpointDomId(forwardId: string): string {
  return `pf-endpoint-${forwardId}`;
}

function reportCopyResult(button: HTMLButtonElement, ok: boolean) {
  const tip = button.nextElementSibling;
  const existing = copyTimers.get(button);
  if (existing) {
    clearTimeout(existing);
  }
  button.removeAttribute("data-copied");
  button.removeAttribute("data-failed");

  let message = ok ? t("pf.copied") : t("pf.copyFailed");
  if (message === lastCopyAnnouncement) {
    message += "\u00A0";
  }
  lastCopyAnnouncement = message;

  if (tip instanceof HTMLElement) {
    tip.textContent = "";
  }
  void button.offsetWidth;
  button.setAttribute(ok ? "data-copied" : "data-failed", "");
  requestAnimationFrame(() => {
    if (tip instanceof HTMLElement) {
      tip.textContent = message;
    }
  });

  copyTimers.set(
    button,
    setTimeout(() => {
      button.removeAttribute("data-copied");
      button.removeAttribute("data-failed");
      if (tip instanceof HTMLElement) {
        tip.textContent = "";
      }
    }, 2000),
  );
}

async function copyEndpointFromTarget(button: HTMLButtonElement, target: HTMLElement) {
  const text = target.innerText.trim();
  if (!text) {
    return;
  }
  try {
    await navigator.clipboard.writeText(text);
    reportCopyResult(button, true);
  } catch {
    reportCopyResult(button, false);
  }
}

function handleCommandEvent(event: Event) {
  const cmdEvent = event as Event & { command?: string; source?: EventTarget | null };
  if (cmdEvent.command !== "--copy") {
    return;
  }
  if (
    cmdEvent.source instanceof HTMLButtonElement &&
    event.target instanceof HTMLElement &&
    dialogRef.value?.contains(cmdEvent.source)
  ) {
    void copyEndpointFromTarget(cmdEvent.source, event.target);
  }
}

function handleFallbackCopyClick(event: MouseEvent) {
  if (event.defaultPrevented || !(event.target instanceof Element)) {
    return;
  }
  const button = event.target.closest('button[command="--copy"]');
  if (!(button instanceof HTMLButtonElement) || !dialogRef.value?.contains(button)) {
    return;
  }
  const targetId = button.getAttribute("commandfor");
  if (!targetId) {
    return;
  }
  const target = document.getElementById(targetId);
  if (target) {
    void copyEndpointFromTarget(button, target);
  }
}

const supportsCommandEvent = typeof window !== "undefined" && "CommandEvent" in window;

onMounted(() => {
  if (supportsCommandEvent) {
    document.addEventListener("command", handleCommandEvent, true);
  } else {
    document.addEventListener("click", handleFallbackCopyClick);
  }
});

onBeforeUnmount(() => {
  stopPolling();
  if (supportsCommandEvent) {
    document.removeEventListener("command", handleCommandEvent, true);
  } else {
    document.removeEventListener("click", handleFallbackCopyClick);
  }
});

function stopPolling() {
  if (pollTimer) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
}

function startPolling() {
  stopPolling();
  if (!props.open || !canControlLive.value) {
    return;
  }
  pollTimer = setInterval(() => {
    void refreshActiveOnly();
  }, 2000);
}

async function refreshActiveOnly() {
  if (!props.sessionId || !props.isConnected || !isTauriRuntime()) {
    activeForwards.value = [];
    emit("activeCountChange", 0);
    return;
  }
  const sid = props.sessionId;
  try {
    const list = await portForwardListActive(sid);
    if (props.sessionId === sid) {
      activeForwards.value = list;
      emit("activeCountChange", list.length);
    }
  } catch {
    // Ignore transient polling failures if session just closed
  }
}

function setError(message: string | null, hint: string | null = null) {
  errorText.value = message;
  errorHint.value = message ? hint : null;
}

function setIpcError(err: unknown, kind?: PortForwardKind, prefix?: string) {
  const detail = formatIpcError(err);
  errorText.value = prefix ? `${prefix}${detail}` : detail;
  errorHint.value = getPortForwardErrorHint(detail, kind);
}

async function refreshAll(options?: { preserveError?: boolean }) {
  if (!isTauriRuntime()) {
    return;
  }
  const seq = ++refreshSeq;
  loading.value = true;
  if (!options?.preserveError) {
    setError(null);
  }
  try {
    const tasks: Promise<void>[] = [];
    if (props.sessionId && props.isConnected) {
      const sid = props.sessionId;
      tasks.push(
        portForwardListActive(sid).then((list) => {
          if (seq === refreshSeq && props.sessionId === sid) {
            activeForwards.value = list;
            emit("activeCountChange", list.length);
          }
        }),
      );
    } else {
      activeForwards.value = [];
      emit("activeCountChange", 0);
    }

    if (props.hostId) {
      const hid = props.hostId;
      tasks.push(
        portForwardRuleList(hid).then((rules) => {
          if (seq === refreshSeq && props.hostId === hid) {
            savedRules.value = rules;
          }
        }),
      );
    } else {
      savedRules.value = [];
    }

    await Promise.all(tasks);
  } catch (err) {
    if (seq === refreshSeq && !options?.preserveError) {
      setIpcError(err);
    }
  } finally {
    if (seq === refreshSeq) {
      loading.value = false;
    }
  }
}

function resetForm() {
  editingRuleId.value = null;
  formKind.value = "local";
  formName.value = "";
  formBindHost.value = "127.0.0.1";
  formBindPort.value = "13306";
  formTargetHost.value = "127.0.0.1";
  formTargetPort.value = "3306";
  formAutoStart.value = false;
}

function startEditRule(rule: PortForwardRule) {
  setError(null);
  editingRuleId.value = rule.id;
  formKind.value = rule.kind;
  formName.value = rule.name;
  formBindHost.value = rule.bindHost;
  formBindPort.value = String(rule.bindPort);
  formTargetHost.value = rule.targetHost || "127.0.0.1";
  formTargetPort.value = rule.targetPort > 0 ? String(rule.targetPort) : "";
  formAutoStart.value = rule.autoStart;
}

function parseAllowZeroPort(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^\d{1,5}$/.test(trimmed)) {
    return null;
  }
  const n = Number.parseInt(trimmed, 10);
  if (!Number.isInteger(n) || n < 0 || n > 65535) {
    return null;
  }
  return n;
}

function validateForm(): {
  name: string;
  kind: PortForwardKind;
  bindHost: string;
  bindPort: number;
  targetHost: string;
  targetPort: number;
} | null {
  setError(null);
  const bindPort = parseAllowZeroPort(formBindPort.value);
  if (bindPort === null) {
    setError(t("pf.errBindPort"));
    return null;
  }
  const bindHost = formBindHost.value.trim() || "127.0.0.1";

  let targetHost = "";
  let targetPort = 0;
  if (formKind.value !== "dynamic") {
    targetHost = formTargetHost.value.trim();
    const parsedTargetPort = parseAllowZeroPort(formTargetPort.value);
    if (!targetHost) {
      setError(t("pf.errTargetHost"));
      return null;
    }
    if (parsedTargetPort === null || parsedTargetPort < 1) {
      setError(t("pf.errTargetPort"));
      return null;
    }
    targetPort = parsedTargetPort;
  }

  const autoLabel =
    formKind.value === "dynamic"
      ? `SOCKS5 :${bindPort || "auto"}`
      : `${formKind.value === "local" ? "L" : "R"} :${bindPort || "auto"} → ${targetHost}:${targetPort}`;

  return {
    name: formName.value.trim() || autoLabel,
    kind: formKind.value,
    bindHost,
    bindPort,
    targetHost,
    targetPort,
  };
}

async function handleSaveRule(andStart: boolean) {
  if (!props.hostId) {
    return;
  }
  const validated = validateForm();
  if (!validated) {
    return;
  }
  busyKey.value = "form";
  let savedRule: PortForwardRule | null = null;
  try {
    const saved = await portForwardRuleUpsert({
      id: editingRuleId.value,
      hostId: props.hostId,
      name: validated.name,
      kind: validated.kind,
      bindHost: validated.bindHost,
      bindPort: validated.bindPort,
      targetHost: validated.targetHost,
      targetPort: validated.targetPort,
      autoStart: formAutoStart.value,
    });
    savedRule = saved;
    editingRuleId.value = saved.id;

    if (andStart && props.sessionId && props.isConnected) {
      // Avoid duplicate running instance for the same rule
      const running = activeByRuleId.value.get(saved.id);
      if (running) {
        await portForwardStop(props.sessionId, running.forwardId);
      }
      await portForwardStart(props.sessionId, {
        ruleId: saved.id,
        name: saved.name,
        kind: saved.kind,
        bindHost: saved.bindHost,
        bindPort: saved.bindPort,
        targetHost: saved.targetHost,
        targetPort: saved.targetPort,
      });
    }

    resetForm();
    await refreshAll();
  } catch (err) {
    if (savedRule) {
      setIpcError(err, validated.kind, t("pf.errSavedStartFailed"));
      await refreshAll({ preserveError: true });
    } else {
      setIpcError(err, validated.kind);
    }
  } finally {
    busyKey.value = null;
  }
}

async function handleStartTemporary() {
  if (!props.sessionId || !props.isConnected) {
    setError(t("pf.errNoActiveSession"));
    return;
  }
  const validated = validateForm();
  if (!validated) {
    return;
  }
  busyKey.value = "form";
  try {
    await portForwardStart(props.sessionId, {
      ruleId: null,
      name: validated.name,
      kind: validated.kind,
      bindHost: validated.bindHost,
      bindPort: validated.bindPort,
      targetHost: validated.targetHost,
      targetPort: validated.targetPort,
    });
    resetForm();
    await refreshAll();
  } catch (err) {
    setIpcError(err, validated.kind);
  } finally {
    busyKey.value = null;
  }
}

async function handleStartSavedRule(rule: PortForwardRule) {
  if (!props.sessionId || !props.isConnected) {
    return;
  }
  setError(null);
  busyKey.value = `rule:${rule.id}`;
  try {
    await portForwardStart(props.sessionId, {
      ruleId: rule.id,
      name: rule.name,
      kind: rule.kind,
      bindHost: rule.bindHost,
      bindPort: rule.bindPort,
      targetHost: rule.targetHost,
      targetPort: rule.targetPort,
    });
    await refreshActiveOnly();
  } catch (err) {
    setIpcError(err, rule.kind);
  } finally {
    busyKey.value = null;
  }
}

async function handleStopForward(forwardId: string) {
  if (!props.sessionId) {
    return;
  }
  setError(null);
  busyKey.value = `stop:${forwardId}`;
  try {
    await portForwardStop(props.sessionId, forwardId);
    await refreshActiveOnly();
  } catch (err) {
    setIpcError(err);
  } finally {
    busyKey.value = null;
  }
}

async function handleDeleteRule(rule: PortForwardRule) {
  setError(null);
  busyKey.value = `del:${rule.id}`;
  try {
    const running = activeByRuleId.value.get(rule.id);
    if (running && props.sessionId && props.isConnected) {
      await portForwardStop(props.sessionId, running.forwardId);
    }
    await portForwardRuleDelete(rule.id);
    if (editingRuleId.value === rule.id) {
      resetForm();
    }
    await refreshAll();
  } catch (err) {
    setIpcError(err);
  } finally {
    busyKey.value = null;
  }
}

watch(
  () => [props.open, props.sessionId, props.hostId, props.isConnected] as const,
  async ([isOpen]) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen) {
      setError(null);
      resetForm();
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
      await refreshAll();
      startPolling();
    } else {
      stopPolling();
      if (dialog.open) {
        dialog.close("");
      }
    }
  },
);

function handleDialogClose() {
  stopPolling();
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  emit("close");
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-lg pf-dialog"
    aria-labelledby="pf-modal-title"
    @close="handleDialogClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true">
        <Cable />
      </div>
      <div class="modal-heading">
        <h1 id="pf-modal-title" class="modal-title">{{ t("pf.title") }}</h1>
        <p class="modal-subtitle">
          <span class="mono-inline">{{ props.targetLabel || t("pf.currentSession") }}</span>
          <span
            v-if="canControlLive"
            class="badge badge-pill"
            :class="activeForwards.length > 0 ? 'badge-success' : ''"
          >
            {{ t("pf.activeCount", { count: activeForwards.length }) }}
          </span>
          <span v-else class="badge badge-pill badge-warn">{{ t("pf.offlineBadge") }}</span>
        </p>
      </div>
      <div class="header-tools">
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :title="t('pf.refreshTitle')"
          :aria-label="t('pf.refreshAria')"
          :disabled="loading"
          @click="refreshAll()"
        >
          <RefreshCw :class="{ 'is-spinning': loading }" />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          :title="t('common.close')"
          :aria-label="t('common.close')"
          @click="emit('close')"
        >
          <X />
        </button>
      </div>
    </header>

    <div class="modal-body pf-body">
      <div v-if="errorText" class="err-msg pf-alert" role="alert">
        <CircleAlert aria-hidden="true" />
        <div class="pf-alert-copy">
          <p class="pf-alert-main">{{ errorText }}</p>
          <p v-if="errorHint" class="pf-alert-hint">{{ errorHint }}</p>
        </div>
      </div>

      <!-- Section 1: Active live tunnels -->
      <section v-if="canControlLive" class="pf-section" aria-labelledby="pf-sec-active">
        <div class="pf-section-head">
          <h2 id="pf-sec-active" class="section-title">{{ t("pf.secActive") }}</h2>
          <span class="pf-section-meta">{{ t("pf.pollHint") }}</span>
        </div>

        <div v-if="activeForwards.length === 0" class="pf-empty">
          {{ t("pf.noActive") }}
        </div>

        <ul v-else class="pf-list">
          <li
            v-for="fwd in activeForwards"
            :key="fwd.forwardId"
            class="pf-card is-active"
            :class="{ 'has-error': Boolean(fwd.lastError) }"
          >
            <div class="pf-card-main">
              <div class="pf-card-title-row">
                <span class="badge badge-pill" :class="kindBadgeClass(fwd.kind)">
                  {{ kindShortLabel(fwd.kind) }}
                </span>
                <strong class="pf-card-name">{{ fwd.name }}</strong>
                <span v-if="!fwd.ruleId" class="badge pf-temp-badge">{{ t("pf.tempBadge") }}</span>
              </div>

              <div class="pf-route-row">
                <span class="pf-endpoint-group">
                  <span class="pf-role-tag">
                    {{ fwd.kind === "remote" ? t("pf.remoteListen") : t("pf.localListen") }}
                  </span>
                  <code :id="endpointDomId(fwd.forwardId)" class="pf-code">
                    {{ endpointText(fwd) }}
                  </code>
                  <span class="copy-wrap">
                    <button
                      type="button"
                      class="btn btn-ghost btn-icon btn-sm copy-button"
                      command="--copy"
                      :commandfor="endpointDomId(fwd.forwardId)"
                      :aria-label="t('pf.copyAddrAria', { addr: endpointText(fwd) })"
                      :title="t('pf.copyAddrTitle')"
                    >
                      <Check class="icon-check" aria-hidden="true" />
                      <Copy class="icon-copy" aria-hidden="true" />
                    </button>
                    <span class="copy-tip" role="status"></span>
                  </span>
                </span>

                <ArrowRight class="pf-arrow" aria-hidden="true" />

                <span v-if="fwd.kind === 'dynamic'" class="pf-dynamic-dest">
                  <Globe aria-hidden="true" />
                  {{ t("pf.dynamicDest") }}
                </span>
                <span v-else class="pf-endpoint-group">
                  <span class="pf-role-tag">
                    {{ fwd.kind === "remote" ? t("pf.localTarget") : t("pf.remoteTarget") }}
                  </span>
                  <code class="pf-code">{{ targetText(fwd) }}</code>
                </span>
              </div>

              <div class="pf-stats-row">
                <span>{{ t("pf.statActive") }} <strong>{{ fwd.activeConnections }}</strong></span>
                <span class="pf-dot" aria-hidden="true">·</span>
                <span>{{ t("pf.statTotal") }} <strong>{{ fwd.totalConnections }}</strong></span>
                <template v-if="fwd.failedConnections > 0">
                  <span class="pf-dot" aria-hidden="true">·</span>
                  <span class="pf-stat-failed">
                    {{ t("pf.statFailed") }} <strong>{{ fwd.failedConnections }}</strong>
                  </span>
                </template>
                <span class="pf-dot" aria-hidden="true">·</span>
                <span>{{ t("pf.statTx") }} <strong>{{ formatBytes(fwd.bytesTx) }}</strong></span>
                <span class="pf-dot" aria-hidden="true">·</span>
                <span>{{ t("pf.statRx") }} <strong>{{ formatBytes(fwd.bytesRx) }}</strong></span>
              </div>

              <div v-if="fwd.lastError" class="pf-last-error" aria-live="polite">
                <CircleAlert aria-hidden="true" />
                <div class="pf-last-error-copy">
                  <p class="pf-last-error-main">{{ t("pf.lastError", { error: fwd.lastError }) }}</p>
                  <p
                    v-if="getPortForwardErrorHint(fwd.lastError, fwd.kind)"
                    class="pf-last-error-hint"
                  >
                    {{ getPortForwardErrorHint(fwd.lastError, fwd.kind) }}
                  </p>
                </div>
              </div>
            </div>

            <div class="pf-card-actions">
              <button
                type="button"
                class="btn btn-danger btn-sm"
                :disabled="busyKey === `stop:${fwd.forwardId}`"
                @click="handleStopForward(fwd.forwardId)"
              >
                <Square />
                {{ t("pf.stop") }}
              </button>
            </div>
          </li>
        </ul>
      </section>

      <!-- Section 2: Saved persistent rules for this host -->
      <section v-if="canPersistRules" class="pf-section" aria-labelledby="pf-sec-saved">
        <div class="pf-section-head">
          <h2 id="pf-sec-saved" class="section-title">{{ t("pf.secSaved") }}</h2>
          <span class="pf-section-meta">{{ t("pf.ruleCount", { count: savedRules.length }) }}</span>
        </div>

        <div v-if="savedRules.length === 0" class="pf-empty">
          {{ t("pf.noSaved") }}
        </div>

        <ul v-else class="pf-list">
          <li
            v-for="rule in savedRules"
            :key="rule.id"
            class="pf-card"
            :class="{ 'is-editing': editingRuleId === rule.id }"
          >
            <div class="pf-card-main">
              <div class="pf-card-title-row">
                <span class="badge badge-pill" :class="kindBadgeClass(rule.kind)">
                  {{ kindShortLabel(rule.kind) }}
                </span>
                <strong class="pf-card-name">{{ rule.name }}</strong>
                <span v-if="rule.autoStart" class="badge badge-accent badge-pill">{{ t("pf.autoStartBadge") }}</span>
                <span v-if="activeByRuleId.has(rule.id)" class="badge badge-success badge-pill">
                  {{ t("pf.runningBadge") }}
                </span>
              </div>

              <div class="pf-route-row">
                <code class="pf-code">{{ endpointText(rule) }}</code>
                <ArrowRight class="pf-arrow" aria-hidden="true" />
                <span v-if="rule.kind === 'dynamic'" class="pf-dynamic-dest">
                  <Globe aria-hidden="true" />
                  {{ t("pf.dynamicSocksEgress") }}
                </span>
                <code v-else class="pf-code">{{ targetText(rule) }}</code>
              </div>
            </div>

            <div class="pf-card-actions">
              <template v-if="canControlLive">
                <button
                  v-if="activeByRuleId.has(rule.id)"
                  type="button"
                  class="btn btn-sm"
                  :disabled="busyKey === `stop:${activeByRuleId.get(rule.id)?.forwardId}`"
                  @click="handleStopForward(activeByRuleId.get(rule.id)!.forwardId)"
                >
                  <Square />
                  {{ t("pf.stop") }}
                </button>
                <button
                  v-else
                  type="button"
                  class="btn btn-primary btn-sm"
                  :disabled="busyKey === `rule:${rule.id}`"
                  @click="handleStartSavedRule(rule)"
                >
                  <Play />
                  {{ t("pf.start") }}
                </button>
              </template>
              <button
                type="button"
                class="btn btn-ghost btn-icon btn-sm"
                :title="t('pf.editRule')"
                :aria-label="t('pf.editRule')"
                @click="startEditRule(rule)"
              >
                <Pencil />
              </button>
              <button
                type="button"
                class="btn btn-ghost btn-icon btn-sm danger-icon"
                :title="t('pf.deleteRule')"
                :aria-label="t('pf.deleteRule')"
                :disabled="busyKey === `del:${rule.id}`"
                @click="handleDeleteRule(rule)"
              >
                <Trash2 />
              </button>
            </div>
          </li>
        </ul>
      </section>

      <!-- Section 3: Create / Edit / Start Tunnel Form -->
      <section class="pf-section pf-form-section" aria-labelledby="pf-sec-form">
        <div class="pf-section-head">
          <h2 id="pf-sec-form" class="section-title">
            {{ editingRuleId ? t("pf.secEditRule") : t("pf.secNewTunnel") }}
          </h2>
          <button
            v-if="editingRuleId"
            type="button"
            class="btn btn-ghost btn-sm"
            @click="resetForm()"
          >
            {{ t("pf.cancelEdit") }}
          </button>
        </div>

        <form class="pf-form" @submit.prevent="canPersistRules ? handleSaveRule(canControlLive) : handleStartTemporary()">
          <div class="segmented segmented-block pf-kind-segmented" role="radiogroup" :aria-label="t('pf.modeAria')">
            <input
              id="pf-kind-local"
              v-model="formKind"
              type="radio"
              name="pf_kind"
              value="local"
            />
            <label for="pf-kind-local">
              <ArrowRight />
              <span class="pf-kind-text">{{ t("pf.kindLocal") }} <span class="pf-kind-flag">(-L)</span></span>
            </label>

            <input
              id="pf-kind-remote"
              v-model="formKind"
              type="radio"
              name="pf_kind"
              value="remote"
            />
            <label for="pf-kind-remote">
              <ArrowLeft />
              <span class="pf-kind-text">{{ t("pf.kindRemote") }} <span class="pf-kind-flag">(-R)</span></span>
            </label>

            <input
              id="pf-kind-dynamic"
              v-model="formKind"
              type="radio"
              name="pf_kind"
              value="dynamic"
            />
            <label for="pf-kind-dynamic">
              <ArrowLeftRight />
              <span class="pf-kind-text">{{ t("pf.kindDynamic") }} <span class="pf-kind-flag">(-D)</span></span>
            </label>
          </div>

          <p class="pf-kind-hint">{{ kindHint }}</p>

          <div class="field">
            <label for="pf-name">{{ t("pf.nameLabel") }} <span class="opt">{{ t("pf.nameHint") }}</span></label>
            <input
              id="pf-name"
              v-model="formName"
              type="text"
              name="pf_name"
              autofocus
              :placeholder="
                formKind === 'dynamic'
                  ? t('pf.namePlaceholderDynamic')
                  : formKind === 'remote'
                    ? t('pf.namePlaceholderRemote')
                    : t('pf.namePlaceholderLocal')
              "
            />
          </div>

          <div class="pf-grid-pair">
            <div class="pf-endpoint-box">
              <span class="pf-box-title">
                {{ formKind === "remote" ? t("pf.remoteListenBox") : t("pf.localListenBox") }}
              </span>
              <div class="pf-addr-grid">
                <div class="field">
                  <label for="pf-bind-host">{{ t("pf.bindIp") }}</label>
                  <input
                    id="pf-bind-host"
                    v-model="formBindHost"
                    class="mono"
                    name="pf_bind_host"
                    type="text"
                    autocorrect="off"
                    autocapitalize="none"
                    spellcheck="false"
                    placeholder="127.0.0.1"
                  />
                </div>
                <div class="field">
                  <label for="pf-bind-port">{{ t("pf.bindPort") }}</label>
                  <input
                    id="pf-bind-port"
                    v-model="formBindPort"
                    class="mono num"
                    name="pf_bind_port"
                    type="text"
                    inputmode="numeric"
                    :placeholder="t('pf.bindPortPlaceholder')"
                    required
                  />
                </div>
              </div>
            </div>

            <div v-if="formKind !== 'dynamic'" class="pf-endpoint-box">
              <span class="pf-box-title">
                {{ formKind === "remote" ? t("pf.localTargetBox") : t("pf.remoteTargetBox") }}
              </span>
              <div class="pf-addr-grid">
                <div class="field">
                  <label for="pf-target-host">{{ t("pf.targetHost") }}</label>
                  <input
                    id="pf-target-host"
                    v-model="formTargetHost"
                    class="mono"
                    name="pf_target_host"
                    type="text"
                    autocorrect="off"
                    autocapitalize="none"
                    spellcheck="false"
                    placeholder="127.0.0.1"
                    required
                  />
                </div>
                <div class="field">
                  <label for="pf-target-port">{{ t("pf.targetPort") }}</label>
                  <input
                    id="pf-target-port"
                    v-model="formTargetPort"
                    class="mono num"
                    name="pf_target_port"
                    type="text"
                    inputmode="numeric"
                    placeholder="3306"
                    required
                  />
                </div>
              </div>
            </div>
          </div>

          <div v-if="canPersistRules" class="check-row">
            <input
              id="pf-autostart"
              v-model="formAutoStart"
              type="checkbox"
              name="pf_autostart"
            />
            <label for="pf-autostart">
              {{ t("pf.autoStartLabel") }}
              <small>{{ t("pf.autoStartHint") }}</small>
            </label>
          </div>

          <footer class="pf-form-actions">
            <template v-if="editingRuleId && canPersistRules">
              <button
                type="submit"
                class="btn btn-primary"
                :disabled="busyKey === 'form'"
              >
                <Save />
                {{
                  canControlLive
                    ? activeByRuleId.has(editingRuleId)
                      ? t("pf.saveAndRestart")
                      : t("pf.saveAndStart")
                    : t("pf.saveChanges")
                }}
              </button>
              <button
                v-if="canControlLive"
                type="button"
                class="btn"
                :disabled="busyKey === 'form'"
                @click="handleSaveRule(false)"
              >
                {{ t("pf.saveOnly") }}
              </button>
            </template>

            <template v-else-if="canPersistRules">
              <button
                v-if="canControlLive"
                type="button"
                class="btn"
                :disabled="busyKey === 'form'"
                @click="handleStartTemporary()"
              >
                <Play />
                {{ t("pf.startTemp") }}
              </button>
              <button
                type="button"
                class="btn"
                :class="{ 'btn-primary': !canControlLive }"
                :disabled="busyKey === 'form'"
                @click="handleSaveRule(false)"
              >
                <Save />
                {{ t("pf.saveRule") }}
              </button>
              <button
                v-if="canControlLive"
                type="submit"
                class="btn btn-primary"
                :disabled="busyKey === 'form'"
              >
                <Plus />
                {{ t("pf.saveAndStart") }}
              </button>
            </template>

            <template v-else>
              <button
                type="submit"
                class="btn btn-primary"
                :disabled="!canControlLive || busyKey === 'form'"
              >
                <Play />
                {{ t("pf.startNow") }}
              </button>
            </template>
          </footer>
        </form>
      </section>
    </div>
  </dialog>
</template>

<style scoped>
.pf-dialog {
  max-height: min(86vh, 840px);
}

.header-tools {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-inline-start: auto;
}

.is-spinning {
  animation: pf-spin 0.9s linear infinite;
}

@keyframes pf-spin {
  to {
    transform: rotate(360deg);
  }
}

.mono-inline {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}

.modal-subtitle {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.pf-body {
  display: flex;
  flex-direction: column;
  gap: 18px;
  overflow-y: auto;
}

.pf-section {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.pf-section + .pf-section {
  padding-top: 16px;
  border-top: 1px solid var(--border-subtle);
}

.pf-section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.pf-section-meta {
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

.pf-empty {
  padding: 12px 14px;
  border: 1px dashed var(--border-color);
  border-radius: var(--radius-md);
  font-size: var(--fs-sm);
  color: var(--text-faint);
  background: var(--bg-sunken);
}

.pf-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.pf-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-elevated);
}

.pf-alert {
  padding: 10px 12px;
  border: 1px solid var(--danger-border);
  border-radius: var(--radius-md);
  background: var(--danger-bg);
}

.pf-alert > svg {
  width: 15px;
  height: 15px;
  flex: none;
  margin-top: 2px;
}

.pf-alert-copy {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.pf-alert-main,
.pf-alert-hint {
  margin: 0;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.pf-alert-hint {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.pf-card.is-active {
  border-color: color-mix(in oklab, var(--success) 38%, var(--border-color));
}

.pf-card.is-active.has-error {
  border-color: color-mix(in oklab, var(--danger) 48%, var(--border-color));
}

.pf-card.is-editing {
  border-color: var(--accent);
  background: color-mix(in oklab, var(--accent-soft) 45%, var(--bg-elevated));
}

.pf-card-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.pf-card-title-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}

.pf-card-name {
  font-size: var(--fs-md);
  font-weight: 600;
  color: var(--text-primary);
}

.pf-temp-badge {
  font-size: var(--fs-2xs);
}

.pf-route-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  font-size: var(--fs-sm);
}

.pf-endpoint-group {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}

.pf-role-tag {
  font-size: var(--fs-2xs);
  color: var(--text-faint);
}

.pf-code {
  padding: 2px 6px;
  border-radius: var(--radius-sm);
  background: var(--bg-sunken);
  border: 1px solid var(--border-subtle);
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-primary);
  font-variant-numeric: tabular-nums;
}

.pf-arrow {
  width: 13px;
  height: 13px;
  color: var(--text-faint);
  flex: none;
}

.pf-dynamic-dest {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: var(--fs-xs);
  color: var(--success);
}

.pf-dynamic-dest > svg {
  width: 13px;
  height: 13px;
}

.pf-stats-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  font-size: var(--fs-xs);
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.pf-stats-row strong {
  font-family: var(--font-mono);
  font-weight: 600;
  color: var(--text-secondary);
}

.pf-dot {
  color: var(--text-faint);
}

.pf-stat-failed,
.pf-stat-failed strong {
  color: var(--danger);
}

.pf-last-error {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin-top: 2px;
  padding: 6px 8px;
  border: 1px solid var(--danger-border);
  border-radius: var(--radius-sm);
  background: var(--danger-bg);
  color: var(--danger);
  font-size: var(--fs-xs);
  line-height: 1.45;
}

.pf-last-error > svg {
  width: 13px;
  height: 13px;
  flex: none;
  margin-top: 2px;
}

.pf-last-error-copy {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.pf-last-error-main,
.pf-last-error-hint {
  margin: 0;
  overflow-wrap: anywhere;
}

.pf-last-error-main {
  font-family: var(--font-mono);
}

.pf-last-error-hint {
  color: var(--text-secondary);
}

.pf-card-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}

.danger-icon:hover {
  color: var(--danger);
  background: var(--danger-bg);
}

/* Copy button + accessible live-region feedback bubble (opacity-only toggle) */
.copy-wrap {
  position: relative;
  display: inline-flex;
  align-items: center;
}

.copy-button {
  min-inline-size: 24px;
  min-block-size: 24px;
  padding: 3px;
}

.copy-button .icon-check {
  display: none;
  color: var(--success);
}

.copy-button[data-copied] .icon-copy {
  display: none;
}

.copy-button[data-copied] .icon-check {
  display: block;
}

.copy-tip {
  position: absolute;
  inset-block-end: calc(100% + 4px);
  inset-inline-start: 50%;
  transform: translateX(-50%) translateY(2px);
  padding: 2px 6px;
  border-radius: var(--radius-sm);
  background: var(--bg-overlay, #18181b);
  color: var(--text-primary);
  border: 1px solid var(--border-color);
  font-size: var(--fs-2xs);
  white-space: nowrap;
  pointer-events: none;
  opacity: 0;
  transition: opacity 0.16s ease, transform 0.16s ease;
}

.copy-button[data-copied] + .copy-tip,
.copy-button[data-failed] + .copy-tip {
  opacity: 1;
  transform: translateX(-50%) translateY(0);
}

.copy-button[data-failed] + .copy-tip {
  color: var(--danger);
  border-color: var(--danger);
}

@media (prefers-reduced-motion: reduce) {
  .is-spinning {
    animation: none;
  }
  .copy-tip {
    transform: translateX(-50%);
    transition: opacity 0.12s linear;
  }
  .copy-button[data-copied] + .copy-tip,
  .copy-button[data-failed] + .copy-tip {
    transform: translateX(-50%);
  }
}

/* Create/Edit form */
.pf-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.pf-kind-hint {
  margin: -4px 0 0;
  font-size: var(--fs-xs);
  color: var(--text-muted);
  line-height: 1.45;
}

.pf-grid-pair {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  gap: 12px;
}

.pf-endpoint-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 12px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
}

.pf-box-title {
  font-size: var(--fs-xs);
  font-weight: 600;
  color: var(--text-secondary);
}

.pf-addr-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 96px;
  gap: 10px;
}

.opt {
  color: var(--text-faint);
  font-size: var(--fs-xs);
  font-weight: 400;
}

.num {
  font-variant-numeric: tabular-nums;
}

.pf-form-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding-top: 4px;
}

.pf-kind-flag {
  white-space: nowrap;
}

/* Long hostnames / endpoints must wrap instead of widening the dialog */
.mono-inline,
.pf-code,
.pf-card-name {
  overflow-wrap: anywhere;
}

.pf-code,
.pf-endpoint-group {
  min-width: 0;
  max-width: 100%;
}

@media (max-width: 768px) {
  .header-tools {
    flex: none;
  }

  .header-tools > .modal-close {
    margin: 0;
  }

  .pf-section-head {
    flex-wrap: wrap;
  }

  /* Card: info on top, actions on their own row (right-aligned) */
  .pf-card {
    flex-wrap: wrap;
  }

  .pf-card-main {
    flex: 1 1 100%;
  }

  .pf-card-actions {
    margin-left: auto;
  }

  .pf-endpoint-group {
    flex-wrap: wrap;
  }

  .pf-grid-pair {
    grid-template-columns: minmax(0, 1fr);
  }

  .pf-form-actions {
    flex-wrap: wrap;
  }

  .pf-form-actions > .btn {
    flex: 1 1 auto;
  }
}

@media (max-width: 480px) {
  .pf-kind-segmented > label > svg {
    display: none;
  }

  .pf-addr-grid {
    grid-template-columns: minmax(0, 1fr) 88px;
  }
}

@media (pointer: coarse) {
  .copy-button {
    min-inline-size: 36px;
    min-block-size: 36px;
  }
}
</style>
