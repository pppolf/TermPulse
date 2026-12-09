<script setup lang="ts">
import { computed, ref } from "vue";
import {
  Columns2,
  Maximize2,
  Minimize2,
  Radio,
  RotateCw,
  Rows2,
  X,
} from "@lucide/vue";
import TerminalView from "@/components/terminal/TerminalView.vue";
import { useI18n } from "@/i18n";
import { useHostsStore } from "@/stores/hosts";
import { getHostEnvColorLabel, HOST_ENV_COLOR_META } from "@/types/host";
import {
  MAX_PANES_PER_WORKSPACE,
  useSessionsStore,
  type SessionTab,
} from "@/stores/sessions";
import {
  computePaneRects,
  computeSplitters,
  type PaneRect,
  type SplitDirection,
  type SplitterBar,
} from "@/utils/paneTree";
import type { StickyModifierState } from "@/utils/mobileKeys";

const props = withDefaults(
  defineProps<{
    setTerminalRef: (tabId: string, el: unknown) => void;
    isMobile?: boolean;
    workspaceVisible?: boolean;
    stickyModifiers?: StickyModifierState;
  }>(),
  {
    isMobile: false,
    workspaceVisible: true,
    stickyModifiers: () => ({ ctrl: "off", alt: "off" }),
  },
);

const emit = defineEmits<{
  terminalData: [tab: SessionTab, text: string];
  terminalResize: [tab: SessionTab, size: { cols: number; rows: number }];
  splitPane: [tab: SessionTab, direction: SplitDirection];
  closePane: [tab: SessionTab];
  reconnectPane: [tab: SessionTab];
  openPortForwards: [tab: SessionTab];
  consumeModifiers: [consumed: { ctrl: boolean; alt: boolean }];
}>();

const { t } = useI18n();
const hostsStore = useHostsStore();
const sessions = useSessionsStore();

const stageRef = ref<HTMLElement | null>(null);
const draggingSplitId = ref<string | null>(null);

const activeWorkspace = computed(() => sessions.activeWorkspace);

const layout = computed(() => {
  const ws = activeWorkspace.value;
  if (!ws) {
    return {
      rects: new Map<string, PaneRect>(),
      splitters: [] as SplitterBar[],
      paneCount: 0,
      zoomed: false,
    };
  }
  const allRects = computePaneRects(ws.root);
  const paneCount = allRects.length;

  // On phone screens, render the focused pane full-bleed for touch readability
  // while keeping sibling panes mounted (v-show) with zero scrollback loss.
  if (props.isMobile) {
    const focusId = allRects.some((r) => r.tabId === ws.focusedTabId)
      ? ws.focusedTabId
      : allRects[0]?.tabId;
    const singleMap = new Map<string, PaneRect>();
    if (focusId) {
      singleMap.set(focusId, {
        tabId: focusId,
        left: 0,
        top: 0,
        width: 100,
        height: 100,
      });
    }
    return {
      rects: singleMap,
      splitters: [] as SplitterBar[],
      paneCount: 1,
      zoomed: false,
    };
  }

  if (ws.zoomedTabId && allRects.some((r) => r.tabId === ws.zoomedTabId)) {
    const zoomedMap = new Map<string, PaneRect>([
      [
        ws.zoomedTabId,
        { tabId: ws.zoomedTabId, left: 0, top: 0, width: 100, height: 100 },
      ],
    ]);
    return {
      rects: zoomedMap,
      splitters: [] as SplitterBar[],
      paneCount,
      zoomed: true,
    };
  }

  const map = new Map<string, PaneRect>();
  for (const r of allRects) {
    map.set(r.tabId, r);
  }
  return {
    rects: map,
    splitters: computeSplitters(ws.root),
    paneCount,
    zoomed: false,
  };
});

const broadcastSummary = computed(() => {
  const ws = activeWorkspace.value;
  if (!ws || !ws.broadcastEnabled || layout.value.paneCount <= 1) {
    return null;
  }
  const sourceId = sessions.activeTabId ?? ws.focusedTabId;
  const { targets, skippedAlternateCount } = sessions.getInputTargetTabs(sourceId);
  return {
    activeCount: targets.length,
    totalCount: layout.value.paneCount,
    skippedAlternateCount,
  };
});

function startDragSplitter(bar: SplitterBar, event: PointerEvent) {
  const stage = stageRef.value;
  const ws = activeWorkspace.value;
  if (!stage || !ws) {
    return;
  }
  event.preventDefault();
  draggingSplitId.value = bar.splitId;
  const wsId = ws.workspaceId;

  const onMove = (ev: PointerEvent) => {
    const rect = stage.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) {
      return;
    }
    if (bar.direction === "horizontal") {
      const pctX = ((ev.clientX - rect.left) / rect.width) * 100;
      const ratio = (pctX - bar.containerLeft) / Math.max(1, bar.containerWidth);
      sessions.updateWorkspaceSplitRatio(wsId, bar.splitId, ratio);
    } else {
      const pctY = ((ev.clientY - rect.top) / rect.height) * 100;
      const ratio = (pctY - bar.containerTop) / Math.max(1, bar.containerHeight);
      sessions.updateWorkspaceSplitRatio(wsId, bar.splitId, ratio);
    }
  };

  const onUp = () => {
    draggingSplitId.value = null;
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
  };

  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
}

function resetSplitterRatio(bar: SplitterBar) {
  const ws = activeWorkspace.value;
  if (ws) {
    sessions.updateWorkspaceSplitRatio(ws.workspaceId, bar.splitId, 0.5);
  }
}

function handleSplitterKeydown(bar: SplitterBar, event: KeyboardEvent) {
  const ws = activeWorkspace.value;
  if (!ws) {
    return;
  }
  const step = event.shiftKey ? 0.1 : 0.05;
  if (bar.direction === "horizontal") {
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      sessions.updateWorkspaceSplitRatio(ws.workspaceId, bar.splitId, bar.ratio - step);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      sessions.updateWorkspaceSplitRatio(ws.workspaceId, bar.splitId, bar.ratio + step);
    }
  } else {
    if (event.key === "ArrowUp") {
      event.preventDefault();
      sessions.updateWorkspaceSplitRatio(ws.workspaceId, bar.splitId, bar.ratio - step);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      sessions.updateWorkspaceSplitRatio(ws.workspaceId, bar.splitId, bar.ratio + step);
    }
  }
  if (event.key === "Enter" || event.key === "Home") {
    event.preventDefault();
    sessions.updateWorkspaceSplitRatio(ws.workspaceId, bar.splitId, 0.5);
  }
}

function paneBoxStyle(tabId: string) {
  const rect = layout.value.rects.get(tabId);
  if (!rect) {
    return undefined;
  }
  return {
    left: `${rect.left}%`,
    top: `${rect.top}%`,
    width: `${rect.width}%`,
    height: `${rect.height}%`,
  };
}

function splitterStyle(bar: SplitterBar) {
  if (bar.direction === "horizontal") {
    return {
      left: `${bar.left}%`,
      top: `${bar.top}%`,
      height: `${bar.height}%`,
    };
  }
  return {
    left: `${bar.left}%`,
    top: `${bar.top}%`,
    width: `${bar.width}%`,
  };
}
</script>

<template>
  <div class="split-workspace">
    <!-- High-visibility safety banner whenever Broadcast Input is enabled -->
    <div v-if="broadcastSummary" class="broadcast-banner" role="status" aria-live="polite">
      <Radio :size="14" class="broadcast-pulse" aria-hidden="true" />
      <span>
        <strong>{{ t("split.broadcastOn") }}</strong>{{ t("split.broadcastDescBefore") }}
        <strong>{{ broadcastSummary.activeCount }}</strong> {{ t("split.broadcastDescAfter") }}
        <template v-if="broadcastSummary.skippedAlternateCount > 0">
          {{ t("split.broadcastSkipped", { count: broadcastSummary.skippedAlternateCount }) }}
        </template>
      </span>
      <button
        type="button"
        class="btn btn-sm broadcast-off-btn"
        @click="sessions.toggleBroadcast()"
      >
        {{ t("split.broadcastOffBtn") }}
      </button>
    </div>

    <!-- Flat-mounted terminal panes positioned by binary split geometry (zero scrollback loss!) -->
    <div
      ref="stageRef"
      class="split-stage"
      :class="{
        'is-multi': layout.paneCount > 1,
        'is-dragging': draggingSplitId !== null,
      }"
    >
      <div
        v-for="tab in sessions.tabs"
        v-show="layout.rects.has(tab.tabId)"
        :key="tab.tabId"
        role="tabpanel"
        :aria-label="t('split.paneAria', { title: tab.title })"
        class="pane-slot"
        :class="{
          'is-focused': tab.tabId === sessions.activeTabId,
          'is-multi': layout.paneCount > 1,
          'is-env-prod': tab.envColor === 'prod',
          'is-broadcast':
            Boolean(activeWorkspace?.broadcastEnabled) &&
            layout.paneCount > 1 &&
            tab.state === 'connected' &&
            (tab.tabId === sessions.activeTabId || !tab.isAlternateScreen),
        }"
        :style="paneBoxStyle(tab.tabId)"
        @pointerdown="sessions.selectTab(tab.tabId)"
      >
        <header v-if="layout.paneCount > 1" class="pane-header">
          <div class="pane-heading">
            <span class="status-dot" :data-state="tab.state" aria-hidden="true" />
            <span class="pane-title" :title="`${tab.username}@${tab.hostname}:${tab.port}`">
              {{ tab.title }}
            </span>
            <span
              v-if="tab.envColor"
              class="badge pane-env-badge"
              :class="`badge-${HOST_ENV_COLOR_META[tab.envColor].tone}`"
              :title="getHostEnvColorLabel(tab.envColor)"
            >
              {{ HOST_ENV_COLOR_META[tab.envColor].shortLabel }}
            </span>
            <span class="pane-addr">{{ tab.username }}@{{ tab.hostname }}</span>
            <span v-if="tab.isAlternateScreen" class="badge badge-accent">{{ t("split.fullscreenBadge") }}</span>
            <span
              v-if="
                activeWorkspace?.broadcastEnabled &&
                tab.state === 'connected' &&
                (tab.tabId === sessions.activeTabId || !tab.isAlternateScreen)
              "
              class="badge badge-warn"
            >
              {{ t("split.broadcastBadge") }}
            </span>
          </div>

          <div class="pane-actions">
            <button
              v-if="tab.state === 'disconnected'"
              type="button"
              class="btn btn-ghost btn-icon btn-sm pane-btn"
              :title="t('split.reconnectPane')"
              :aria-label="t('split.reconnectPane')"
              @click.stop="emit('reconnectPane', tab)"
            >
              <RotateCw />
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm pane-btn"
              :title="t('split.splitRight')"
              :aria-label="t('split.splitRight')"
              :disabled="layout.paneCount >= MAX_PANES_PER_WORKSPACE"
              @click.stop="emit('splitPane', tab, 'horizontal')"
            >
              <Columns2 />
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm pane-btn"
              :title="t('split.splitDown')"
              :aria-label="t('split.splitDown')"
              :disabled="layout.paneCount >= MAX_PANES_PER_WORKSPACE"
              @click.stop="emit('splitPane', tab, 'vertical')"
            >
              <Rows2 />
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm pane-btn"
              :title="layout.zoomed ? t('split.restoreSplit') : t('split.zoomPane')"
              :aria-label="layout.zoomed ? t('split.restoreSplit') : t('split.zoomPane')"
              :aria-pressed="layout.zoomed"
              @click.stop="sessions.toggleZoomPane(tab.tabId)"
            >
              <Minimize2 v-if="layout.zoomed" />
              <Maximize2 v-else />
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm pane-btn"
              :title="t('split.closePane')"
              :aria-label="t('split.closePane')"
              @click.stop="emit('closePane', tab)"
            >
              <X />
            </button>
          </div>
        </header>

        <div class="pane-terminal-body">
          <TerminalView
            :ref="(el) => props.setTerminalRef(tab.tabId, el)"
            :visible="props.workspaceVisible && layout.rects.has(tab.tabId)"
            :font-size="hostsStore.settings.fontSize"
            :scrollback="hostsStore.settings.scrollback"
            :theme-id="hostsStore.settings.terminalTheme"
            :enable-webgl="
              hostsStore.settings.enableWebgl && tab.tabId === sessions.activeTabId
            "
            :enable-inline-popup="hostsStore.settings.enableInlinePopup"
            :copy-on-select="hostsStore.settings.copyOnSelect"
            :right-click-paste="hostsStore.settings.rightClickPaste"
            :is-mobile="props.isMobile"
            :sticky-modifiers="props.stickyModifiers"
            :session-id="tab.sessionId"
            :host-id="tab.hostId"
            :username="tab.username"
            :target-label="tab.title"
            :is-connected="tab.state === 'connected'"
            :home-dir="tab.homeDir"
            :remote-cwd="tab.remoteCwd"
            @data="(text) => emit('terminalData', tab, text)"
            @resize="(size) => emit('terminalResize', tab, size)"
            @alternate-screen-change="(v) => (tab.isAlternateScreen = v)"
            @cwd-change="(cwd) => (tab.remoteCwd = cwd)"
            @shell-command-finish="
              (info) => {
                tab.shellIntegrated = true;
                tab.lastExitCode = info.exitCode;
                if (info.command) {
                  tab.lastCommandText = info.command;
                }
              }
            "
            @split-right="emit('splitPane', tab, 'horizontal')"
            @split-down="emit('splitPane', tab, 'vertical')"
            @open-port-forwards="emit('openPortForwards', tab)"
            @consume-modifiers="(c) => emit('consumeModifiers', c)"
          />
        </div>
      </div>

      <!-- Draggable + keyboard-accessible split dividers -->
      <div
        v-for="bar in layout.splitters"
        :key="bar.splitId"
        role="separator"
        tabindex="0"
        :aria-orientation="bar.direction === 'horizontal' ? 'vertical' : 'horizontal'"
        :aria-valuenow="Math.round(bar.ratio * 100)"
        aria-valuemin="15"
        aria-valuemax="85"
        :aria-label="bar.direction === 'horizontal' ? t('split.dividerHorizAria') : t('split.dividerVertAria')"
        :title="bar.direction === 'horizontal' ? t('split.dividerHorizTitle') : t('split.dividerVertTitle')"
        class="pane-splitter"
        :class="[
          bar.direction === 'horizontal' ? 'is-vertical-bar' : 'is-horizontal-bar',
          { 'is-active': draggingSplitId === bar.splitId },
        ]"
        :style="splitterStyle(bar)"
        @pointerdown="startDragSplitter(bar, $event)"
        @dblclick="resetSplitterRatio(bar)"
        @keydown="handleSplitterKeydown(bar, $event)"
      />
    </div>
  </div>
</template>

<style scoped>
.split-workspace {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.broadcast-banner {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 12px;
  border-bottom: 1px solid color-mix(in srgb, var(--warn) 38%, transparent);
  background: var(--warn-bg);
  color: var(--warn);
  font-size: var(--fs-xs);
  flex: none;
}

.broadcast-pulse {
  flex: none;
}

.broadcast-off-btn {
  margin-inline-start: auto;
  height: 22px;
  padding: 0 8px;
  font-size: var(--fs-xs);
}

.split-stage {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  overflow: hidden;
  background: var(--bg-terminal);
}

.split-stage.is-dragging {
  user-select: none;
}

.pane-slot {
  position: absolute;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  box-sizing: border-box;
  overflow: hidden;
}

.pane-slot.is-multi {
  border: 1px solid var(--border-subtle);
}

.pane-slot.is-multi.is-focused {
  border-color: color-mix(in srgb, var(--accent) 62%, var(--border-color));
  z-index: 2;
}

.pane-slot.is-multi.is-env-prod {
  border-top: 2px solid var(--danger);
}

.pane-env-badge {
  height: 15px;
  padding: 0 5px;
  font-size: 10px;
  font-weight: 650;
  letter-spacing: 0.03em;
  flex: none;
}

.pane-slot.is-multi.is-broadcast {
  border-color: color-mix(in srgb, var(--warn) 58%, var(--border-color));
}

.pane-slot.is-multi.is-focused.is-broadcast {
  border-color: var(--warn);
  z-index: 3;
}

.pane-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  height: 27px;
  padding: 0 6px 0 8px;
  border-bottom: 1px solid var(--border-subtle);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  flex: none;
}

.pane-slot.is-focused .pane-header {
  background: color-mix(in srgb, var(--accent-soft) 55%, var(--bg-surface));
  color: var(--text-primary);
}

.pane-heading {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  flex: 1 1 auto;
}

.pane-title {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pane-addr {
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  color: var(--text-faint);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pane-actions {
  display: flex;
  align-items: center;
  gap: 1px;
  flex: none;
}

.pane-btn {
  width: 22px;
  height: 22px;
  padding: 0;
}

.pane-btn > svg {
  width: 13px;
  height: 13px;
}

.pane-terminal-body {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
}

.pane-splitter {
  position: absolute;
  z-index: 6;
  background: transparent;
  transition: background-color var(--dur-fast) var(--ease-out);
}

.pane-splitter.is-vertical-bar {
  width: 7px;
  transform: translateX(-50%);
  cursor: col-resize;
}

.pane-splitter.is-horizontal-bar {
  height: 7px;
  transform: translateY(-50%);
  cursor: row-resize;
}

.pane-splitter:hover,
.pane-splitter.is-active,
.pane-splitter:focus-visible {
  background: color-mix(in srgb, var(--accent) 45%, transparent);
  outline: none;
}
</style>
