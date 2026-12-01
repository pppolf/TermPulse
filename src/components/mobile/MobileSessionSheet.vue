<script setup lang="ts">
import { ref, watch } from "vue";
import {
  Cable,
  ClipboardPaste,
  Command,
  Copy,
  Eraser,
  FileDown,
  Moon,
  Plus,
  RotateCw,
  Search,
  Settings,
  Sun,
  X,
} from "@lucide/vue";
import type { SessionTab } from "@/stores/sessions";

const props = defineProps<{
  open: boolean;
  tabs: SessionTab[];
  activeTabId: string | null;
  commandBarOpen: boolean;
  activeForwardCount: number;
  isDark: boolean;
}>();

const emit = defineEmits<{
  close: [];
  selectTab: [tabId: string];
  closeTab: [tab: SessionTab];
  reconnectTab: [tab: SessionTab];
  quickConnect: [];
  toggleCommandBar: [];
  searchTerminal: [];
  openPortForwards: [];
  copySelection: [];
  pasteClipboard: [];
  clearTerminal: [];
  exportLog: [];
  toggleAppearance: [];
  openSettings: [];
}>();

const dialogRef = ref<HTMLDialogElement | null>(null);

watch(
  () => props.open,
  (isOpen) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen && !dialog.open) {
      dialog.showModal();
    } else if (!isOpen && dialog.open) {
      dialog.close();
    }
  },
);

function handleBackdropClick(event: MouseEvent) {
  if (event.target === dialogRef.value) {
    emit("close");
  }
}

function runAndClose(action: () => void) {
  emit("close");
  action();
}

function tabStateLabel(tab: SessionTab): string {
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
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog mobile-sheet"
    aria-labelledby="mobile-sheet-title"
    @cancel.prevent="emit('close')"
    @click="handleBackdropClick"
  >
    <header class="modal-header">
      <div class="modal-heading">
        <h2 id="mobile-sheet-title" class="modal-title">会话与终端操作</h2>
        <p class="modal-subtitle">
          共 {{ props.tabs.length }} 个打开的会话，切换时完整保留终端滚屏与草稿
        </p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        aria-label="关闭菜单"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>

    <div class="modal-body sheet-body">
      <section class="sheet-section">
        <div class="sheet-section-head">
          <h3 class="section-title">活动会话</h3>
          <button
            type="button"
            class="btn btn-primary btn-sm"
            @click="runAndClose(() => emit('quickConnect'))"
          >
            <Plus />
            快速连接
          </button>
        </div>

        <ul v-if="props.tabs.length > 0" class="list sheet-session-list">
          <li
            v-for="tab in props.tabs"
            :key="tab.tabId"
            class="sheet-session-row"
            :class="{ 'is-active': tab.tabId === props.activeTabId }"
          >
            <button
              type="button"
              class="sheet-session-btn"
              @click="runAndClose(() => emit('selectTab', tab.tabId))"
            >
              <span class="status-dot" :data-state="tab.state" aria-hidden="true" />
              <span class="sheet-session-text">
                <span class="sheet-session-name">{{ tab.title }}</span>
                <span class="sheet-session-meta">
                  {{ tab.username }}@{{ tab.hostname }}:{{ tab.port }} · {{ tabStateLabel(tab) }}
                </span>
              </span>
              <span v-if="tab.isAlternateScreen" class="badge badge-accent">全屏</span>
            </button>
            <button
              v-if="tab.state === 'disconnected'"
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              aria-label="重新连接"
              title="重新连接"
              @click="runAndClose(() => emit('reconnectTab', tab))"
            >
              <RotateCw />
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              :aria-label="`关闭 ${tab.title}`"
              title="关闭会话"
              @click="emit('closeTab', tab)"
            >
              <X />
            </button>
          </li>
        </ul>

        <p v-else class="sheet-empty">暂无打开的 SSH 会话</p>
      </section>

      <section v-if="props.activeTabId" class="sheet-section">
        <h3 class="section-title">终端快捷工具</h3>
        <div class="sheet-action-grid">
          <button
            type="button"
            class="sheet-action-btn"
            :class="{ 'is-active': props.commandBarOpen }"
            @click="runAndClose(() => emit('toggleCommandBar'))"
          >
            <Command aria-hidden="true" />
            <span>{{ props.commandBarOpen ? "隐藏命令栏" : "显示命令栏" }}</span>
          </button>
          <button
            type="button"
            class="sheet-action-btn"
            @click="runAndClose(() => emit('pasteClipboard'))"
          >
            <ClipboardPaste aria-hidden="true" />
            <span>粘贴剪贴板</span>
          </button>
          <button
            type="button"
            class="sheet-action-btn"
            @click="runAndClose(() => emit('copySelection'))"
          >
            <Copy aria-hidden="true" />
            <span>复制选中</span>
          </button>
          <button
            type="button"
            class="sheet-action-btn"
            @click="runAndClose(() => emit('searchTerminal'))"
          >
            <Search aria-hidden="true" />
            <span>终端搜索</span>
          </button>
          <button
            type="button"
            class="sheet-action-btn"
            @click="runAndClose(() => emit('openPortForwards'))"
          >
            <Cable aria-hidden="true" />
            <span>
              端口转发
              <template v-if="props.activeForwardCount > 0">
                ({{ props.activeForwardCount }})
              </template>
            </span>
          </button>
          <button
            type="button"
            class="sheet-action-btn"
            @click="runAndClose(() => emit('clearTerminal'))"
          >
            <Eraser aria-hidden="true" />
            <span>清空屏幕</span>
          </button>
          <button
            type="button"
            class="sheet-action-btn"
            @click="runAndClose(() => emit('exportLog'))"
          >
            <FileDown aria-hidden="true" />
            <span>导出日志</span>
          </button>
        </div>
      </section>

      <section class="sheet-section">
        <h3 class="section-title">界面与偏好</h3>
        <div class="sheet-action-grid is-two">
          <button
            type="button"
            class="sheet-action-btn"
            @click="runAndClose(() => emit('toggleAppearance'))"
          >
            <Sun v-if="props.isDark" aria-hidden="true" />
            <Moon v-else aria-hidden="true" />
            <span>{{ props.isDark ? "切换浅色" : "切换深色" }}</span>
          </button>
          <button
            type="button"
            class="sheet-action-btn"
            @click="runAndClose(() => emit('openSettings'))"
          >
            <Settings aria-hidden="true" />
            <span>应用设置</span>
          </button>
        </div>
      </section>
    </div>
  </dialog>
</template>

<style scoped>
.mobile-sheet {
  margin-block-end: max(8px, var(--safe-bottom));
}

.sheet-body {
  gap: 16px;
}

.sheet-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.sheet-section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.sheet-session-list > li {
  padding: 4px 6px 4px 10px;
}

.sheet-session-row.is-active {
  background: var(--accent-soft);
}

.sheet-session-btn {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: 1 1 auto;
  min-width: 0;
  min-height: 44px;
  padding: 4px 0;
  border: 0;
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  text-align: start;
  cursor: pointer;
}

.sheet-session-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1 1 auto;
  min-width: 0;
}

.sheet-session-name {
  font-size: var(--fs-md);
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sheet-session-meta {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sheet-empty {
  margin: 0;
  padding: 12px;
  border: 1px dashed var(--border-color);
  border-radius: var(--radius-md);
  text-align: center;
  font-size: var(--fs-sm);
  color: var(--text-faint);
}

.sheet-action-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.sheet-action-btn {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 44px;
  padding: 0 12px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-elevated);
  color: var(--text-primary);
  font: inherit;
  font-size: var(--fs-sm);
  font-weight: 500;
  cursor: pointer;
  text-align: start;
}

.sheet-action-btn:active {
  background: var(--bg-active);
}

.sheet-action-btn.is-active {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--border-color));
  background: var(--accent-soft);
  color: var(--accent);
}

.sheet-action-btn > svg {
  flex: none;
  width: 16px;
  height: 16px;
  color: var(--text-muted);
}

.sheet-action-btn.is-active > svg {
  color: var(--accent);
}
</style>
