<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { isTauriRuntime } from "@/api/health";
import { parseProxyConfig } from "@/api/forwards";
import { formatIpcError, sessionTelemetry } from "@/api/session";
import ContextMenu, { type ContextMenuEntry } from "@/components/common/ContextMenu.vue";
import ServerMonitorPanel from "@/components/hosts/ServerMonitorPanel.vue";
import { useHostsStore } from "@/stores/hosts";
import { useSessionsStore } from "@/stores/sessions";
import {
  HOST_ENV_COLOR_META,
  type HostConfig,
  type HostGroup,
} from "@/types/host";
import type { SplitDirection } from "@/utils/paneTree";
import { appendTelemetryHistory } from "@/utils/sparkline";
import { shouldPollServerTelemetry } from "@/utils/telemetryPolling";
import {
  Activity,
  ArrowDownUp,
  Cable,
  ChevronRight,
  Columns2,
  Container,
  FileDown,
  FolderPlus,
  Globe,
  History,
  KeyRound,
  MoreVertical,
  Pencil,
  Plus,
  Rows2,
  Search as SearchIcon,
  Server,
  Settings,
  SquareTerminal,
  Trash2,
  Waypoints,
  X,
  Zap,
} from "@lucide/vue";

const props = withDefaults(
  defineProps<{
    mobileMode?: boolean;
    visible?: boolean;
    mode?: "hosts" | "monitor";
  }>(),
  {
    mobileMode: false,
    visible: true,
    mode: undefined,
  },
);

const emit = defineEmits<{
  "update:mode": [mode: "hosts" | "monitor"];
  connectHost: [host: HostConfig];
  connectHostSplit: [host: HostConfig, direction: SplitDirection];
  newHost: [groupId?: string | null];
  editHost: [host: HostConfig];
  openPortForwardsForHost: [host: HostConfig];
  quickConnect: [];
  openCredentials: [];
  openImportExport: [];
  openSnippets: [];
  openSettings: [];
  seedDockerHosts: [];
  fillCommand: [command: string];
}>();

const hostsStore = useHostsStore();
const sessionsStore = useSessionsStore();
const hostMenuRef = ref<InstanceType<typeof ContextMenu> | null>(null);
const internalMode = ref<"hosts" | "monitor">("hosts");
const sidebarMode = computed<"hosts" | "monitor">({
  get: () => props.mode ?? internalMode.value,
  set: (val) => {
    internalMode.value = val;
    emit("update:mode", val);
  },
});
const collapsedGroups = ref<Record<string, boolean>>({});
const newGroupName = ref("");
const addingGroup = ref(false);

const monitorLoading = ref(false);
const monitorPaused = ref(false);
const isDocumentVisible = ref(
  typeof document === "undefined" ? true : document.visibilityState !== "hidden",
);
let telemetryReqSeq = 0;
let pollTimer: ReturnType<typeof setTimeout> | null = null;

function handleDocumentVisibilityChange() {
  if (typeof document !== "undefined") {
    isDocumentVisible.value = document.visibilityState !== "hidden";
  }
}

const activeTab = computed(() => sessionsStore.activeTab);
const shouldPollTelemetry = computed(() =>
  shouldPollServerTelemetry({
    sessionId: activeTab.value?.sessionId ?? null,
    sessionState: activeTab.value?.state ?? null,
    sidebarVisible: props.visible,
    sidebarMode: sidebarMode.value,
    documentVisible: isDocumentVisible.value,
    paused: monitorPaused.value,
  }),
);

function openHostContextMenu(event: MouseEvent, host: HostConfig) {
  event.preventDefault();
  event.stopPropagation();
  const hasActivePane = Boolean(sessionsStore.activeTabId);
  const items: ContextMenuEntry[] = [
    {
      id: "open-tab",
      label: "在新标签中连接",
      icon: SquareTerminal,
      onSelect: () => emit("connectHost", host),
    },
    {
      id: "split-right",
      label: "向右分屏连接（左右）",
      icon: Columns2,
      disabled: !hasActivePane,
      onSelect: () => emit("connectHostSplit", host, "horizontal"),
    },
    {
      id: "split-down",
      label: "向下分屏连接（上下）",
      icon: Rows2,
      disabled: !hasActivePane,
      onSelect: () => emit("connectHostSplit", host, "vertical"),
    },
    { type: "separator", id: "sep-host-manage" },
    {
      id: "port-forwards",
      label: "端口转发规则…",
      icon: Cable,
      onSelect: () => emit("openPortForwardsForHost", host),
    },
    {
      id: "edit-host",
      label: "编辑主机配置",
      icon: Pencil,
      onSelect: () => emit("editHost", host),
    },
    {
      id: "delete-host",
      label: "删除主机",
      icon: Trash2,
      danger: true,
      onSelect: () => handleDeleteHost(host),
    },
  ];
  void hostMenuRef.value?.openAt(
    event.clientX,
    event.clientY,
    items,
    event.currentTarget as HTMLElement | null,
  );
}
const isConnected = computed(
  () => Boolean(activeTab.value?.sessionId && activeTab.value.state === "connected"),
);

function clearPollTimer() {
  if (pollTimer) {
    clearTimeout(pollTimer);
    pollTimer = null;
  }
}

async function pollActiveTelemetry(scheduleNext = true) {
  clearPollTimer();
  const tab = activeTab.value;
  if (
    !tab ||
    !tab.sessionId ||
    tab.state !== "connected" ||
    !isTauriRuntime()
  ) {
    return;
  }

  const sid = tab.sessionId;
  const tabId = tab.tabId;
  const seq = ++telemetryReqSeq;
  const hadPreviousSample = Boolean(tab.telemetry);
  monitorLoading.value = true;

  try {
    const data = await sessionTelemetry(sid);
    if (seq !== telemetryReqSeq) {
      return;
    }
    const target = sessionsStore.getTab(tabId);
    if (target && target.sessionId === sid) {
      target.telemetry = data;
      target.telemetryHistory = appendTelemetryHistory(
        target.telemetryHistory,
        data,
      );
      target.telemetryError = null;
    }
  } catch (err) {
    if (seq === telemetryReqSeq) {
      const target = sessionsStore.getTab(tabId);
      if (target && target.sessionId === sid) {
        target.telemetryError = formatIpcError(err);
      }
    }
  } finally {
    if (seq === telemetryReqSeq) {
      monitorLoading.value = false;
    }
    if (
      scheduleNext &&
      shouldPollTelemetry.value &&
      seq === telemetryReqSeq &&
      activeTab.value?.sessionId === sid &&
      activeTab.value?.state === "connected"
    ) {
      // Take a fast 1.2s follow-up sample right after connect so CPU% & Net rate populate quickly
      const delayMs = hadPreviousSample ? 3000 : 1200;
      pollTimer = setTimeout(() => {
        void pollActiveTelemetry(true);
      }, delayMs);
    }
  }
}

const seenConnectedSessionIds = new Set<string>();

watch(
  () =>
    [
      activeTab.value?.sessionId ?? null,
      activeTab.value?.state ?? null,
      sessionsStore.tabs.length,
    ] as const,
  ([sid, state, tabCount]) => {
    if (sid && state === "connected") {
      // Automatically surface live server metrics & services when a new connection succeeds on desktop
      if (!seenConnectedSessionIds.has(sid)) {
        seenConnectedSessionIds.add(sid);
        if (!props.mobileMode) {
          sidebarMode.value = "monitor";
        }
      }
    } else if (tabCount === 0 && !props.mobileMode) {
      sidebarMode.value = "hosts";
    }
  },
  { immediate: true },
);

watch(
  () =>
    [
      activeTab.value?.tabId ?? null,
      activeTab.value?.sessionId ?? null,
      shouldPollTelemetry.value,
    ] as const,
  ([, , active]) => {
    clearPollTimer();
    telemetryReqSeq += 1;
    if (active) {
      void pollActiveTelemetry(true);
    } else {
      monitorLoading.value = false;
    }
  },
  { immediate: true },
);

onMounted(() => {
  if (typeof document !== "undefined") {
    document.addEventListener("visibilitychange", handleDocumentVisibilityChange);
  }
});

onBeforeUnmount(() => {
  clearPollTimer();
  telemetryReqSeq += 1;
  if (typeof document !== "undefined") {
    document.removeEventListener("visibilitychange", handleDocumentVisibilityChange);
  }
});

function toggleMonitorPause() {
  monitorPaused.value = !monitorPaused.value;
}

function handleTablistKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
    event.preventDefault();
    sidebarMode.value = sidebarMode.value === "hosts" ? "monitor" : "hosts";
  }
}

const ungroupedHosts = computed(() =>
  hostsStore.filteredHosts.filter((h) => !h.groupId),
);

function hostsInGroup(groupId: string): HostConfig[] {
  return hostsStore.filteredHosts.filter((h) => h.groupId === groupId);
}

function toggleGroup(id: string) {
  collapsedGroups.value[id] = !collapsedGroups.value[id];
}

async function submitNewGroup() {
  const name = newGroupName.value.trim();
  if (!name) {
    return;
  }
  await hostsStore.saveGroup(name);
  newGroupName.value = "";
  addingGroup.value = false;
}

async function handleDeleteGroup(group: HostGroup) {
  await hostsStore.removeGroup(group.id);
}

async function handleDeleteHost(host: HostConfig) {
  await hostsStore.removeHost(host.id);
}

// ---- Presentational helpers ----
function hostHue(host: HostConfig): number {
  let hash = 0;
  const key = host.name || host.hostname;
  for (let i = 0; i < key.length; i += 1) {
    hash = (hash * 31 + key.charCodeAt(i)) >>> 0;
  }
  return hash % 360;
}

function hostInitial(host: HostConfig): string {
  const name = (host.name || host.hostname).trim();
  return name ? Array.from(name)[0].toUpperCase() : "?";
}

function hostSessionState(hostId: string): string | null {
  const tabs = sessionsStore.tabs.filter((t) => t.hostId === hostId);
  if (tabs.length === 0) {
    return null;
  }
  if (tabs.some((t) => t.state === "connected")) {
    return "connected";
  }
  if (tabs.some((t) => t.state !== "disconnected")) {
    return "connecting";
  }
  return null;
}

function hostProxyInfo(host: HostConfig): { label: string; title: string } | null {
  const proxy = parseProxyConfig(host.proxyJson);
  if (!proxy) {
    return null;
  }
  const kindLabel = proxy.kind === "socks5" ? "SOCKS5" : "HTTP";
  return {
    label: "代理",
    title: `${kindLabel} 代理：${proxy.host}:${proxy.port}`,
  };
}

function meterLevel(value: number): string | undefined {
  if (value >= 90) {
    return "danger";
  }
  if (value >= 70) {
    return "warn";
  }
  return undefined;
}
</script>

<template>
  <aside
    class="host-sidebar"
    :class="{ 'is-mobile': props.mobileMode }"
    aria-label="主机与服务器监控侧边栏"
  >
    <div v-if="!props.mobileMode" class="sidebar-top">
      <div
        class="segmented segmented-block sidebar-tabs"
        role="tablist"
        aria-label="侧边栏视图"
        @keydown="handleTablistKeydown"
      >
        <button
          id="side-tab-hosts"
          type="button"
          role="tab"
          aria-controls="side-panel-hosts"
          :aria-selected="sidebarMode === 'hosts'"
          :tabindex="sidebarMode === 'hosts' ? 0 : -1"
          class="side-tab"
          @click="sidebarMode = 'hosts'"
        >
          <Server />
          主机列表
        </button>
        <button
          id="side-tab-monitor"
          type="button"
          role="tab"
          aria-controls="side-panel-monitor"
          :aria-selected="sidebarMode === 'monitor'"
          :tabindex="sidebarMode === 'monitor' ? 0 : -1"
          class="side-tab"
          @click="sidebarMode = 'monitor'"
        >
          <Activity />
          实时监控
          <span
            v-if="isConnected"
            class="live-dot"
            aria-hidden="true"
          />
        </button>
      </div>
    </div>

    <div
      v-if="sidebarMode === 'hosts'"
      id="side-panel-hosts"
      role="tabpanel"
      aria-labelledby="side-tab-hosts"
      class="sidebar-panel"
    >
      <div class="sidebar-header">
        <h2 class="section-title">
          主机
          <span class="header-count">{{ hostsStore.hosts.length }}</span>
        </h2>
        <div class="header-actions">
          <button
            type="button"
            class="btn btn-ghost btn-icon btn-sm"
            title="新建主机"
            aria-label="新建主机"
            @click="emit('newHost', null)"
          >
            <Plus />
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-icon btn-sm"
            title="新建分组"
            aria-label="新建分组"
            :aria-pressed="addingGroup"
            @click="addingGroup = !addingGroup"
          >
            <FolderPlus />
          </button>
        </div>
      </div>

      <search class="search-wrap">
        <label for="host-search-input" class="visually-hidden">搜索主机</label>
        <div class="input-icon-wrap">
          <SearchIcon />
          <input
            id="host-search-input"
            v-model="hostsStore.searchQuery"
            type="search"
            name="host_search"
            placeholder="搜索主机、IP、账号或标签…"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
          />
        </div>
      </search>

      <form
        v-if="addingGroup"
        class="inline-group-form"
        @submit.prevent="submitNewGroup"
      >
        <label for="new-group-name" class="visually-hidden">分组名称</label>
        <input
          id="new-group-name"
          v-model="newGroupName"
          type="text"
          placeholder="分组名（如 生产环境）"
          required
        />
        <button type="submit" class="btn btn-primary btn-sm">保存</button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          aria-label="取消新建分组"
          title="取消"
          @click="addingGroup = false"
        >
          <X />
        </button>
      </form>

      <div class="tree-scroll">
        <!-- Empty state when user has no saved hosts yet -->
        <div
          v-if="hostsStore.hosts.length === 0 && hostsStore.groups.length === 0"
          class="empty-state sidebar-empty"
        >
          <span class="empty-icon"><Server /></span>
          <p class="empty-title">还没有保存的主机</p>
          <p class="empty-sub">保存常用服务器，一键建立 SSH 会话</p>
          <div class="empty-actions">
            <button type="button" class="btn btn-primary btn-block" @click="emit('newHost', null)">
              <Plus />
              新建第一台主机
            </button>
            <button type="button" class="btn btn-block" @click="emit('quickConnect')">
              <Zap />
              快速临时连接
            </button>
            <button type="button" class="btn btn-block" @click="emit('openImportExport')">
              <FileDown />
              导入 ~/.ssh/config
            </button>
            <button type="button" class="btn btn-ghost btn-block btn-sm" @click="emit('seedDockerHosts')">
              <Container />
              添加本地 Docker 测试靶机
            </button>
          </div>
        </div>

        <!-- Grouped hosts -->
        <section
          v-for="group in hostsStore.groups"
          :key="group.id"
          class="group-section"
        >
          <div class="group-header">
            <button
              type="button"
              class="group-toggle"
              :aria-expanded="!collapsedGroups[group.id]"
              @click="toggleGroup(group.id)"
            >
              <ChevronRight class="caret" :size="14" :stroke-width="2.25" />
              <span class="group-name">{{ group.name }}</span>
              <span class="group-count">{{ hostsInGroup(group.id).length }}</span>
            </button>
            <div class="row-ops">
              <button
                type="button"
                class="op-btn"
                title="在此分组新建主机"
                aria-label="在此分组新建主机"
                @click="emit('newHost', group.id)"
              >
                <Plus :size="14" />
              </button>
              <button
                type="button"
                class="op-btn danger"
                title="删除分组（主机将移至未分组）"
                aria-label="删除分组"
                @click="handleDeleteGroup(group)"
              >
                <Trash2 :size="14" />
              </button>
            </div>
          </div>

          <ul v-show="!collapsedGroups[group.id]" class="host-list">
            <li
              v-for="host in hostsInGroup(group.id)"
              :key="host.id"
              class="host-row"
              @contextmenu="openHostContextMenu($event, host)"
            >
              <button
                type="button"
                class="host-main-btn"
                :title="`连接 ${host.username}@${host.hostname}:${host.port}`"
                @click="emit('connectHost', host)"
              >
                <span
                  class="host-avatar"
                  :style="{ '--avatar-hue': hostHue(host) }"
                  aria-hidden="true"
                >
                  {{ hostInitial(host) }}
                  <span
                    v-if="hostSessionState(host.id)"
                    class="status-dot avatar-dot"
                    :data-state="hostSessionState(host.id)"
                  />
                </span>
                <span class="host-text">
                  <span class="host-title">
                    <span class="host-name">{{ host.name }}</span>
                    <span
                      v-if="host.envColor"
                      class="badge env-badge"
                      :class="`badge-${HOST_ENV_COLOR_META[host.envColor].tone}`"
                      :title="HOST_ENV_COLOR_META[host.envColor].label"
                    >
                      {{ HOST_ENV_COLOR_META[host.envColor].shortLabel }}
                    </span>
                    <span
                      v-if="host.jumpHostId"
                      class="badge jump-badge"
                      :title="`跳板机：${hostsStore.findHostById(host.jumpHostId)?.name ?? host.jumpHostId}`"
                    >
                      <Waypoints />
                      跳板
                    </span>
                    <span
                      v-if="hostProxyInfo(host)"
                      class="badge proxy-badge"
                      :title="hostProxyInfo(host)?.title"
                    >
                      <Globe />
                      {{ hostProxyInfo(host)?.label }}
                    </span>
                  </span>
                  <span class="host-sub">
                    {{ host.username }}@{{ host.hostname }}:{{ host.port }}
                  </span>
                </span>
              </button>
              <div class="row-ops">
                <button
                  v-if="props.mobileMode"
                  type="button"
                  class="op-btn op-btn-more"
                  title="主机操作菜单"
                  :aria-label="`${host.name} 更多操作`"
                  @click="openHostContextMenu($event, host)"
                >
                  <MoreVertical :size="16" />
                </button>
                <template v-else>
                  <button
                    type="button"
                    class="op-btn"
                    title="编辑主机"
                    aria-label="编辑主机"
                    @click="emit('editHost', host)"
                  >
                    <Pencil :size="13" />
                  </button>
                  <button
                    type="button"
                    class="op-btn danger"
                    title="删除主机"
                    aria-label="删除主机"
                    @click="handleDeleteHost(host)"
                  >
                    <Trash2 :size="13" />
                  </button>
                </template>
              </div>
            </li>
            <li v-if="hostsInGroup(group.id).length === 0" class="group-empty">
              暂无主机
            </li>
          </ul>
        </section>

        <!-- Ungrouped hosts -->
        <section v-if="ungroupedHosts.length > 0" class="group-section">
          <div class="group-header ungrouped-label">
            <span class="group-name">未分组</span>
            <span class="group-count">{{ ungroupedHosts.length }}</span>
          </div>
          <ul class="host-list">
            <li
              v-for="host in ungroupedHosts"
              :key="host.id"
              class="host-row"
              @contextmenu="openHostContextMenu($event, host)"
            >
              <button
                type="button"
                class="host-main-btn"
                :title="`连接 ${host.username}@${host.hostname}:${host.port}`"
                @click="emit('connectHost', host)"
              >
                <span
                  class="host-avatar"
                  :style="{ '--avatar-hue': hostHue(host) }"
                  aria-hidden="true"
                >
                  {{ hostInitial(host) }}
                  <span
                    v-if="hostSessionState(host.id)"
                    class="status-dot avatar-dot"
                    :data-state="hostSessionState(host.id)"
                  />
                </span>
                <span class="host-text">
                  <span class="host-title">
                    <span class="host-name">{{ host.name }}</span>
                    <span
                      v-if="host.envColor"
                      class="badge env-badge"
                      :class="`badge-${HOST_ENV_COLOR_META[host.envColor].tone}`"
                      :title="HOST_ENV_COLOR_META[host.envColor].label"
                    >
                      {{ HOST_ENV_COLOR_META[host.envColor].shortLabel }}
                    </span>
                    <span
                      v-if="host.jumpHostId"
                      class="badge jump-badge"
                      :title="`跳板机：${hostsStore.findHostById(host.jumpHostId)?.name ?? host.jumpHostId}`"
                    >
                      <Waypoints />
                      跳板
                    </span>
                    <span
                      v-if="hostProxyInfo(host)"
                      class="badge proxy-badge"
                      :title="hostProxyInfo(host)?.title"
                    >
                      <Globe />
                      {{ hostProxyInfo(host)?.label }}
                    </span>
                  </span>
                  <span class="host-sub">
                    {{ host.username }}@{{ host.hostname }}:{{ host.port }}
                  </span>
                </span>
              </button>
              <div class="row-ops">
                <button
                  v-if="props.mobileMode"
                  type="button"
                  class="op-btn op-btn-more"
                  title="主机操作菜单"
                  :aria-label="`${host.name} 更多操作`"
                  @click="openHostContextMenu($event, host)"
                >
                  <MoreVertical :size="16" />
                </button>
                <template v-else>
                  <button
                    type="button"
                    class="op-btn"
                    title="编辑主机"
                    aria-label="编辑主机"
                    @click="emit('editHost', host)"
                  >
                    <Pencil :size="13" />
                  </button>
                  <button
                    type="button"
                    class="op-btn danger"
                    title="删除主机"
                    aria-label="删除主机"
                    @click="handleDeleteHost(host)"
                  >
                    <Trash2 :size="13" />
                  </button>
                </template>
              </div>
            </li>
          </ul>
        </section>

        <p
          v-if="hostsStore.searchQuery.trim() && hostsStore.filteredHosts.length === 0 && hostsStore.hosts.length > 0"
          class="no-match"
        >
          没有匹配 “{{ hostsStore.searchQuery.trim() }}” 的主机
        </p>
      </div>

      <!-- Compact live performance peek strip while viewing host tree -->
      <button
        v-if="isConnected && activeTab?.telemetry"
        type="button"
        class="mini-telemetry"
        title="点击切换至完整服务器性能与后台服务监控"
        @click="sidebarMode = 'monitor'"
      >
        <span class="mini-head">
          <span class="status-dot" data-state="connected" aria-hidden="true" />
          <span class="mini-host">{{ activeTab.title }}</span>
          <span class="mini-more">
            {{ activeTab.telemetry.services.length }} 服务
            <ChevronRight :size="12" />
          </span>
        </span>
        <span class="mini-metrics">
          <span class="mini-metric">
            <span class="mini-label">CPU</span>
            <strong>
              {{
                activeTab.telemetry.cpuPercent !== null
                  ? `${activeTab.telemetry.cpuPercent.toFixed(0)}%`
                  : "—"
              }}
            </strong>
            <span
              class="meter"
              :data-level="meterLevel(activeTab.telemetry.cpuPercent ?? 0)"
              :style="{ '--value': `${activeTab.telemetry.cpuPercent ?? 0}%` }"
            />
          </span>
          <span class="mini-metric">
            <span class="mini-label">内存</span>
            <strong>{{ activeTab.telemetry.memPercent.toFixed(0) }}%</strong>
            <span
              class="meter"
              :data-level="meterLevel(activeTab.telemetry.memPercent)"
              :style="{ '--value': `${activeTab.telemetry.memPercent}%` }"
            />
          </span>
          <span v-if="activeTab.telemetry.disks[0]" class="mini-metric">
            <span class="mini-label">磁盘</span>
            <strong>{{ activeTab.telemetry.disks[0].usedPercent.toFixed(0) }}%</strong>
            <span
              class="meter"
              :data-level="meterLevel(activeTab.telemetry.disks[0].usedPercent)"
              :style="{ '--value': `${activeTab.telemetry.disks[0].usedPercent}%` }"
            />
          </span>
        </span>
      </button>
    </div>

    <div
      v-else
      id="side-panel-monitor"
      role="tabpanel"
      aria-labelledby="side-tab-monitor"
      class="sidebar-panel"
    >
      <ServerMonitorPanel
        :connected="isConnected"
        :host-title="activeTab?.title ?? null"
        :host-address="activeTab?.hostname ?? null"
        :host-port="activeTab?.port ?? null"
        :telemetry="activeTab?.telemetry ?? null"
        :history="activeTab?.telemetryHistory ?? []"
        :error="activeTab?.telemetryError ?? null"
        :loading="monitorLoading"
        :paused="monitorPaused"
        @refresh="pollActiveTelemetry(!monitorPaused)"
        @toggle-pause="toggleMonitorPause"
        @fill-command="(cmd) => emit('fillCommand', cmd)"
      />
    </div>

    <footer class="sidebar-footer">
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        title="快速连接"
        aria-label="快速连接"
        @click="emit('quickConnect')"
      >
        <Zap />
      </button>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm foot-cred"
        :title="`凭据库 (${hostsStore.credentials.length})`"
        :aria-label="`凭据库，共 ${hostsStore.credentials.length} 条`"
        @click="emit('openCredentials')"
      >
        <KeyRound />
        <span v-if="hostsStore.credentials.length > 0" class="foot-count">
          {{ hostsStore.credentials.length }}
        </span>
      </button>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        title="收藏 / 历史命令"
        aria-label="收藏与历史命令"
        @click="emit('openSnippets')"
      >
        <History />
      </button>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        title="导入 / 导出"
        aria-label="导入与导出"
        @click="emit('openImportExport')"
      >
        <ArrowDownUp />
      </button>
      <span class="foot-spacer" />
      <button
        type="button"
        class="btn btn-ghost btn-sm"
        title="设置"
        @click="emit('openSettings')"
      >
        <Settings />
        设置
      </button>
    </footer>

    <ContextMenu ref="hostMenuRef" aria-label="主机快捷操作菜单" />
  </aside>
</template>

<style scoped>
.host-sidebar {
  width: 280px;
  flex: 0 0 280px;
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--bg-surface);
  border-inline-end: 1px solid var(--border-subtle);
}

.sidebar-top {
  padding: 10px 10px 6px;
}

.sidebar-tabs .side-tab {
  min-height: 26px;
}

.live-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--success);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--success) 25%, transparent);
}

.sidebar-panel {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

/* ---------- Header / search ---------- */
.sidebar-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 8px 4px 14px;
}

.sidebar-header .section-title {
  display: flex;
  align-items: center;
  gap: 6px;
}

.header-count {
  font-family: var(--font-mono);
  font-weight: 500;
  letter-spacing: 0;
}

.header-actions {
  display: flex;
  gap: 2px;
}

.search-wrap {
  padding: 2px 10px 8px;
}

.search-wrap input {
  min-height: 28px;
  background: var(--bg-sunken);
  font-size: var(--fs-sm);
}

.inline-group-form {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 0 10px 8px;
}

.inline-group-form input {
  flex: 1;
  min-height: var(--control-h-sm);
  font-size: var(--fs-sm);
}

/* ---------- Tree ---------- */
.tree-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding: 2px 6px 10px;
}

.sidebar-empty {
  padding: 28px 10px 16px;
}

.empty-title {
  color: var(--text-primary);
  font-weight: 600;
}

.empty-sub {
  font-size: var(--fs-sm);
  color: var(--text-faint);
}

.empty-actions {
  display: flex;
  flex-direction: column;
  gap: 6px;
  width: 100%;
  margin-top: 14px;
}

.group-section + .group-section {
  margin-top: 6px;
}

.group-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 28px;
  padding: 0 4px 0 6px;
  border-radius: var(--radius-sm);
}

.group-header:hover {
  background: var(--bg-hover);
}

.ungrouped-label {
  gap: 6px;
  justify-content: flex-start;
  padding-inline-start: 10px;
  color: var(--text-muted);
  font-size: var(--fs-sm);
  font-weight: 600;
}

.ungrouped-label:hover {
  background: transparent;
}

.group-toggle {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  height: 100%;
  padding: 0;
  background: transparent;
  border: 0;
  color: var(--text-secondary);
  font: inherit;
  font-size: var(--fs-sm);
  font-weight: 600;
  text-align: start;
  cursor: pointer;
}

.caret {
  flex: none;
  color: var(--text-faint);
  transition: transform var(--dur) var(--ease-out);
}

.group-toggle[aria-expanded="true"] .caret {
  transform: rotate(90deg);
}

.group-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.group-count {
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-weight: 500;
  color: var(--text-faint);
}

.row-ops {
  display: flex;
  gap: 1px;
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease-out);
}

.group-header:hover .row-ops,
.host-row:hover .row-ops,
.row-ops:focus-within {
  opacity: 1;
}

.op-btn {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-faint);
  cursor: pointer;
  transition:
    background-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.op-btn:hover {
  background: var(--bg-active);
  color: var(--text-primary);
}

.op-btn.danger:hover {
  background: var(--danger-bg);
  color: var(--danger);
}

.host-list {
  list-style: none;
  margin: 2px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.group-section .group-header + .host-list {
  padding-inline-start: 6px;
}

.group-empty {
  padding: 4px 10px 6px 30px;
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

.host-row {
  display: flex;
  align-items: center;
  gap: 2px;
  border-radius: var(--radius-md);
  padding-inline-end: 4px;
  transition: background-color var(--dur-fast) var(--ease-out);
}

.host-row:hover {
  background: var(--bg-hover);
}

.host-main-btn {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 6px 6px 8px;
  background: transparent;
  border: 0;
  border-radius: var(--radius-md);
  text-align: start;
  color: var(--text-primary);
  font: inherit;
  cursor: pointer;
}

.host-main-btn:focus-visible {
  outline-offset: -2px;
}

.host-avatar {
  --avatar-hue: 230;
  position: relative;
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  flex: none;
  border-radius: var(--radius-md);
  background: oklch(var(--avatar-l) var(--avatar-c) var(--avatar-hue) / 0.16);
  color: oklch(var(--avatar-l) var(--avatar-c) var(--avatar-hue));
  box-shadow: inset 0 0 0 1px oklch(var(--avatar-l) var(--avatar-c) var(--avatar-hue) / 0.22);
  font-size: var(--fs-sm);
  font-weight: 700;
  line-height: 1;
}

.avatar-dot {
  position: absolute;
  right: -2px;
  bottom: -2px;
  width: 9px;
  height: 9px;
  border: 2px solid var(--bg-surface);
  box-shadow: none;
}

.host-text {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.host-title {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.host-name {
  font-size: var(--fs-md);
  font-weight: 550;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.jump-badge {
  height: 16px;
  padding: 0 5px;
  border-color: transparent;
  background: var(--accent-soft);
  color: var(--accent);
}

.env-badge {
  height: 16px;
  padding: 0 5px;
  font-size: 10px;
  font-weight: 650;
  letter-spacing: 0.03em;
  flex: none;
}

.proxy-badge {
  height: 16px;
  padding: 0 5px;
  border-color: transparent;
  background: var(--info-bg, var(--bg-active));
  color: var(--info, var(--text-secondary));
}

.host-sub {
  font-size: var(--fs-xs);
  color: var(--text-faint);
  font-family: var(--font-mono);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.no-match {
  margin: 16px 8px;
  text-align: center;
  font-size: var(--fs-sm);
  color: var(--text-faint);
}

/* ---------- Mini telemetry ---------- */
.mini-telemetry {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 0 8px 8px;
  padding: 9px 10px 10px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-elevated);
  color: var(--text-muted);
  font: inherit;
  text-align: start;
  cursor: pointer;
  transition:
    border-color var(--dur-fast) var(--ease-out),
    background-color var(--dur-fast) var(--ease-out);
}

.mini-telemetry:hover {
  border-color: var(--border-strong);
}

.mini-head {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: var(--fs-xs);
}

.mini-host {
  flex: 1;
  min-width: 0;
  color: var(--text-secondary);
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mini-more {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  color: var(--accent);
  font-weight: 500;
}

.mini-metrics {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}

.mini-metric {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: baseline;
  row-gap: 4px;
}

.mini-label {
  font-size: var(--fs-2xs);
  color: var(--text-faint);
}

.mini-metric strong {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--text-primary);
}

.mini-metric .meter {
  grid-column: 1 / -1;
  height: 4px;
}

/* ---------- Footer ---------- */
.sidebar-footer {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 6px 8px;
  border-top: 1px solid var(--border-subtle);
}

.foot-spacer {
  flex: 1;
}

.foot-cred {
  position: relative;
}

.foot-count {
  position: absolute;
  top: -2px;
  right: -3px;
  min-width: 14px;
  height: 14px;
  padding: 0 3px;
  border-radius: var(--radius-full);
  background: var(--accent-solid);
  color: var(--accent-contrast);
  font-family: var(--font-mono);
  font-size: 9px;
  font-weight: 600;
  line-height: 14px;
  text-align: center;
}

/* ---------- Mobile full-screen hosts / monitor adaptation ---------- */
.host-sidebar.is-mobile {
  width: 100%;
  flex: 1 1 auto;
  border-inline-end: 0;
}

.host-sidebar.is-mobile .sidebar-header {
  padding: 10px 10px 6px 14px;
}

.host-sidebar.is-mobile .search-wrap {
  padding: 2px 12px 10px;
}

.host-sidebar.is-mobile .search-wrap input {
  min-height: 40px;
  font-size: 16px;
}

.host-sidebar.is-mobile .tree-scroll {
  padding: 2px 10px 14px;
}

.host-sidebar.is-mobile .group-header {
  height: auto;
  min-height: 38px;
}

.host-sidebar.is-mobile .group-toggle {
  min-height: 38px;
  padding-block: 6px;
}

/* Phones cannot hover for the title tooltip: let long names / addresses wrap instead of clipping */
.host-sidebar.is-mobile .group-name {
  white-space: normal;
  overflow-wrap: anywhere;
}

.host-sidebar.is-mobile .host-title {
  flex-wrap: wrap;
  row-gap: 2px;
}

.host-sidebar.is-mobile .host-name {
  white-space: normal;
  overflow-wrap: anywhere;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
}

.host-sidebar.is-mobile .host-sub {
  white-space: normal;
  overflow-wrap: anywhere;
}

.host-sidebar.is-mobile .inline-group-form {
  padding: 0 12px 10px;
  gap: 6px;
}

.host-sidebar.is-mobile .inline-group-form input {
  min-width: 0;
  min-height: 40px;
  font-size: 16px;
}

.host-sidebar.is-mobile .mini-telemetry {
  margin: 0 10px 10px;
}

/* Landscape phones (short viewport): header + search + live strip + footer left the host tree
   only a sliver, so the hosts panel scrolls as one column instead. */
@media (pointer: coarse) and (max-height: 540px) {
  .host-sidebar.is-mobile #side-panel-hosts {
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .host-sidebar.is-mobile #side-panel-hosts .tree-scroll {
    flex: none;
    overflow: visible;
  }

  .host-sidebar.is-mobile #side-panel-hosts .mini-telemetry {
    flex: none;
  }
}

.host-sidebar.is-mobile .host-main-btn {
  min-height: 54px;
  padding: 8px 6px 8px 10px;
  gap: 12px;
}

.host-sidebar.is-mobile .host-avatar {
  width: 36px;
  height: 36px;
  font-size: var(--fs-md);
}

.host-sidebar.is-mobile .host-name {
  font-size: var(--fs-lg);
}

.host-sidebar.is-mobile .row-ops {
  opacity: 1;
}

.host-sidebar.is-mobile .op-btn {
  width: 38px;
  height: 38px;
}

.host-sidebar.is-mobile .sidebar-footer {
  padding: 8px 12px;
  gap: 6px;
}

@media (hover: none), (pointer: coarse) {
  .row-ops {
    opacity: 1;
  }

  .op-btn {
    width: 36px;
    height: 36px;
  }
}
</style>
