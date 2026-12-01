<script setup lang="ts">
import { Activity, FolderOpen, Server, SquareTerminal } from "@lucide/vue";
import type { MobileView } from "./MobileTopBar.vue";

const props = defineProps<{
  activeView: MobileView;
  openSessionCount: number;
  activeSessionConnected: boolean;
  activeTransferCount: number;
}>();

const emit = defineEmits<{
  select: [view: MobileView];
}>();

const navItems: Array<{
  id: MobileView;
  label: string;
  icon: typeof Server;
}> = [
  { id: "hosts", label: "主机", icon: Server },
  { id: "terminal", label: "终端", icon: SquareTerminal },
  { id: "files", label: "文件", icon: FolderOpen },
  { id: "monitor", label: "监控", icon: Activity },
];
</script>

<template>
  <nav class="mobile-bottom-nav" aria-label="移动端主导航">
    <button
      v-for="item in navItems"
      :key="item.id"
      type="button"
      class="mnav-item"
      :class="{ 'is-active': props.activeView === item.id }"
      :aria-current="props.activeView === item.id ? 'page' : undefined"
      @click="emit('select', item.id)"
    >
      <span class="mnav-ico-wrap" aria-hidden="true">
        <component :is="item.icon" class="mnav-ico" />
        <span
          v-if="item.id === 'terminal' && props.openSessionCount > 0"
          class="mnav-badge"
          :class="{ 'is-live': props.activeSessionConnected }"
        >
          {{ props.openSessionCount }}
        </span>
        <span
          v-else-if="item.id === 'files' && props.activeTransferCount > 0"
          class="mnav-badge is-live"
        >
          {{ props.activeTransferCount }}
        </span>
        <span
          v-else-if="item.id === 'monitor' && props.activeSessionConnected"
          class="mnav-dot"
        />
      </span>
      <span class="mnav-label">{{ item.label }}</span>
    </button>
  </nav>
</template>

<style scoped>
.mobile-bottom-nav {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  align-items: stretch;
  min-height: calc(var(--mobile-nav-h) + var(--safe-bottom));
  padding: 4px max(6px, var(--safe-right)) max(4px, var(--safe-bottom)) max(6px, var(--safe-left));
  background: var(--bg-page);
  border-top: 1px solid var(--border-subtle);
  flex: none;
  user-select: none;
}

.mnav-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  min-height: 48px;
  padding: 4px 2px;
  border: 0;
  border-radius: var(--radius-md);
  background: transparent;
  color: var(--text-muted);
  font: inherit;
  cursor: pointer;
  touch-action: manipulation;
  transition:
    color var(--dur-fast) var(--ease-out),
    background-color var(--dur-fast) var(--ease-out);
}

.mnav-item:active {
  background: var(--bg-hover);
}

.mnav-item.is-active {
  color: var(--accent);
}

.mnav-ico-wrap {
  position: relative;
  display: inline-grid;
  place-items: center;
  width: 28px;
  height: 22px;
}

.mnav-ico {
  width: 20px;
  height: 20px;
}

.mnav-label {
  font-size: 11px;
  font-weight: 550;
  line-height: 1.1;
}

.mnav-badge {
  position: absolute;
  top: -3px;
  right: -7px;
  min-width: 15px;
  height: 15px;
  padding: 0 4px;
  border-radius: var(--radius-full);
  background: var(--bg-elevated);
  border: 1px solid var(--border-color);
  color: var(--text-secondary);
  font-family: var(--font-mono);
  font-size: 9.5px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  line-height: 13px;
  text-align: center;
}

.mnav-badge.is-live {
  border-color: transparent;
  background: var(--accent-solid);
  color: var(--accent-contrast);
}

.mnav-dot {
  position: absolute;
  top: 0;
  right: 0;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--success);
  box-shadow: 0 0 0 2px var(--bg-page);
}

/* Phone landscape: icon + label side by side to halve the bar height. */
@media (pointer: coarse) and (max-height: 540px) {
  .mobile-bottom-nav {
    padding-block: 2px max(2px, var(--safe-bottom));
  }

  .mnav-item {
    flex-direction: row;
    gap: 6px;
    min-height: 40px;
    padding-block: 2px;
  }

  .mnav-label {
    font-size: var(--fs-sm);
  }

  .mnav-ico-wrap {
    margin-inline-end: 6px;
  }
}
</style>
