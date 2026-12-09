<script setup lang="ts">
import { CornerDownLeft, Layers, Play, RefreshCw, X } from "@lucide/vue";
import { useI18n } from "@/i18n";
import type { TmuxSessionInfo } from "@/types/session";

const { t } = useI18n();

const props = defineProps<{
  sessions: TmuxSessionInfo[];
  loading?: boolean;
  isAlternateScreen?: boolean;
}>();

const emit = defineEmits<{
  attach: [sessionName: string];
  fillCommand: [sessionName: string];
  refresh: [];
  dismiss: [];
}>();
</script>

<template>
  <aside
    v-if="props.sessions.length > 0"
    class="tmux-banner"
    role="region"
    :aria-label="t('tmux.aria')"
  >
    <div class="tmux-lead">
      <span class="tmux-icon" aria-hidden="true"><Layers :size="14" /></span>
      <strong class="tmux-title">{{ t("tmux.detected", { count: props.sessions.length }) }}</strong>
      <span v-if="props.isAlternateScreen" class="tmux-lock-note">
        {{ t("tmux.altScreenNote") }}
      </span>
    </div>

    <div class="tmux-list">
      <div
        v-for="item in props.sessions.slice(0, 6)"
        :key="item.name"
        class="tmux-pill"
      >
        <button
          type="button"
          class="tmux-attach-btn"
          :title="
            props.isAlternateScreen
              ? t('tmux.fillTitle', { name: item.name })
              : t('tmux.attachTitle', { name: item.name })
          "
          @click="
            props.isAlternateScreen
              ? emit('fillCommand', item.name)
              : emit('attach', item.name)
          "
        >
          <Play :size="12" aria-hidden="true" />
          <span class="tmux-name mono">{{ item.name }}</span>
          <span class="tmux-meta">{{ t("tmux.windowsCount", { count: item.windows }) }}</span>
          <span
            class="tmux-state"
            :class="item.attached ? 'is-attached' : 'is-detached'"
          >
            {{ item.attached ? t("tmux.attached") : t("tmux.detached") }}
          </span>
        </button>
        <button
          type="button"
          class="tmux-fill-btn"
          :title="t('tmux.fillOnlyTitle')"
          :aria-label="t('tmux.fillOnlyAria', { name: item.name })"
          @click="emit('fillCommand', item.name)"
        >
          <CornerDownLeft :size="12" aria-hidden="true" />
        </button>
      </div>
    </div>

    <div class="tmux-ops">
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        :disabled="props.loading"
        :title="t('tmux.refreshTitle')"
        :aria-label="t('tmux.refreshTitle')"
        @click="emit('refresh')"
      >
        <RefreshCw :size="13" :class="{ spin: props.loading }" aria-hidden="true" />
      </button>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        :title="t('tmux.dismissTitle')"
        :aria-label="t('tmux.dismissAria')"
        @click="emit('dismiss')"
      >
        <X :size="13" aria-hidden="true" />
      </button>
    </div>
  </aside>
</template>

<style scoped>
.tmux-banner {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 6px 12px;
  background: var(--bg-surface);
  border-bottom: 1px solid var(--border-subtle);
  font-size: var(--fs-sm);
}

.tmux-lead {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.tmux-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent);
}

.tmux-title {
  font-size: var(--fs-sm);
  font-weight: 600;
  color: var(--text-primary);
}

.tmux-lock-note {
  font-size: var(--fs-xs);
  color: var(--warn);
}

.tmux-list {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  flex: 1 1 200px;
  min-width: 0;
}

.tmux-pill {
  display: inline-flex;
  align-items: stretch;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-sm);
  background: var(--bg-elevated);
  overflow: hidden;
  max-width: 100%;
}

.tmux-attach-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 26px;
  padding: 2px 8px;
  border: none;
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  font-size: var(--fs-xs);
  cursor: pointer;
  min-width: 0;
  transition: background var(--dur-fast) var(--ease-out);
}

.tmux-attach-btn:hover {
  background: var(--accent-soft);
}

.tmux-attach-btn > svg {
  color: var(--accent);
  flex-shrink: 0;
}

.tmux-name {
  font-weight: 600;
  max-width: 150px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tmux-meta {
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.tmux-state {
  padding: 1px 5px;
  border-radius: var(--radius-xs);
  font-size: var(--fs-2xs);
  font-weight: 600;
  white-space: nowrap;
}

.tmux-state.is-detached {
  background: var(--success-bg);
  color: var(--success);
}

.tmux-state.is-attached {
  background: var(--bg-sunken);
  color: var(--text-muted);
}

.tmux-fill-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  border: none;
  border-left: 1px solid var(--border-subtle);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.tmux-fill-btn:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}

.tmux-ops {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  margin-left: auto;
  flex-shrink: 0;
}

@media (pointer: coarse) {
  .tmux-attach-btn {
    min-height: 36px;
    padding: 4px 10px;
  }

  .tmux-fill-btn {
    width: 34px;
  }
}
</style>
