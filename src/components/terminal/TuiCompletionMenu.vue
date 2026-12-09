<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  Bookmark,
  CornerDownLeft,
  File as FileIcon,
  Folder,
  History,
  LoaderCircle,
  Sparkles,
  SquareTerminal,
} from "@lucide/vue";
import type { MergedCandidate } from "@/completion/merger";
import { useI18n } from "@/i18n";

const { t } = useI18n();

const props = withDefaults(
  defineProps<{
    open: boolean;
    listboxId: string;
    candidates: MergedCandidate[];
    selectedIndex: number;
    loading?: boolean;
    hint?: string | null;
    title?: string;
    footerHint?: string;
    compact?: boolean;
    mobile?: boolean;
  }>(),
  {
    loading: false,
    hint: null,
    title: undefined,
    footerHint: undefined,
    compact: false,
    mobile: false,
  },
);

const emit = defineEmits<{
  select: [candidate: MergedCandidate];
  hover: [index: number];
}>();

const listRef = ref<HTMLDivElement | null>(null);

function optionId(idx: number): string {
  return `${props.listboxId}-opt-${idx}`;
}

function tagKind(tag: MergedCandidate["sourceTag"]): string {
  switch (tag) {
    case "路径":
      return "path";
    case "历史":
      return "history";
    case "收藏":
      return "snippet";
    default:
      return "rule";
  }
}

function tagLabel(tag: MergedCandidate["sourceTag"]): string {
  switch (tag) {
    case "路径":
      return t("completion.tag.path");
    case "历史":
      return t("completion.tag.history");
    case "收藏":
      return t("completion.tag.snippet");
    default:
      return t("completion.tag.rule");
  }
}

const displayTitle = computed(() => props.title ?? t("tui.defaultTitle"));
const displayFooterHint = computed(() => props.footerHint ?? t("tui.defaultFooter"));

// Presentational: pick a leading icon per candidate source.
function candIcon(cand: MergedCandidate) {
  switch (cand.sourceTag) {
    case "路径":
      return cand.isDir ? Folder : FileIcon;
    case "历史":
      return History;
    case "收藏":
      return Bookmark;
    default:
      return SquareTerminal;
  }
}

// Presentational: split "↑↓ Select · Tab Complete · Esc Dismiss" into kbd + text pairs.
const footerSegments = computed(() =>
  displayFooterHint.value
    .split(/\s*·\s*/)
    .map((seg) => seg.trim())
    .filter(Boolean)
    .map((seg) => {
      const m = /^(\S+)\s+(.+)$/.exec(seg);
      return m ? { key: m[1], text: m[2] } : { key: "", text: seg };
    }),
);

watch(
  () => [props.selectedIndex, props.open] as const,
  async ([idx, isOpen]) => {
    if (!isOpen || idx < 0) {
      return;
    }
    await nextTick();
    const el = listRef.value?.querySelector<HTMLElement>(`[data-idx="${idx}"]`);
    el?.scrollIntoView({ block: "nearest" });
  },
);
</script>

<template>
  <div
    v-if="props.open"
    class="tui-menu surface-popover"
    :class="{ compact: props.compact, 'is-mobile': props.mobile }"
  >
    <div class="tui-header">
      <span class="tui-title">
        <Sparkles class="tui-glyph" aria-hidden="true" />
        <span class="tui-title-text">{{ displayTitle }}</span>
      </span>
      <span v-if="props.loading" class="tui-count">
        <LoaderCircle class="spin" aria-hidden="true" />
        {{ t("tui.queryingRemote") }}
      </span>
      <span v-else-if="props.candidates.length > 0" class="tui-count mono-num">
        {{ Math.min(props.selectedIndex + 1, props.candidates.length) }} / {{ props.candidates.length }}
      </span>
    </div>

    <div
      v-if="props.candidates.length > 0"
      :id="props.listboxId"
      ref="listRef"
      role="listbox"
      class="tui-list"
      :aria-label="displayTitle"
    >
      <div
        v-for="(cand, idx) in props.candidates"
        :id="optionId(idx)"
        :key="`${cand.sourceTag}-${cand.value}-${idx}`"
        role="option"
        :data-idx="idx"
        :aria-selected="idx === props.selectedIndex"
        class="tui-row"
        :class="{ active: idx === props.selectedIndex }"
        @mousedown.prevent
        @pointerdown.prevent
        @mouseenter="emit('hover', idx)"
        @click="emit('select', cand)"
      >
        <span class="tui-icon" :data-kind="tagKind(cand.sourceTag)" aria-hidden="true">
          <component :is="candIcon(cand)" />
        </span>
        <span class="tui-label">{{ cand.label }}</span>
        <span class="tui-desc">
          <template v-if="cand.description">{{ cand.description }}</template>
          <template v-if="cand.sourceHost"> · {{ cand.sourceHost }}</template>
        </span>
        <span class="tui-badge" :data-kind="tagKind(cand.sourceTag)">
          {{ tagLabel(cand.sourceTag) }}
        </span>
        <CornerDownLeft class="tui-enter" aria-hidden="true" />
      </div>
    </div>

    <div v-else class="tui-empty">
      <LoaderCircle v-if="props.loading" class="spin" aria-hidden="true" />
      {{ props.loading ? t("tui.loadingRemote") : props.hint || t("tui.empty") }}
    </div>

    <div v-if="!props.mobile" class="tui-footer">
      <span v-for="(seg, i) in footerSegments" :key="i" class="tui-hint">
        <kbd v-if="seg.key" class="kbd">{{ seg.key }}</kbd>
        <span>{{ seg.text }}</span>
      </span>
    </div>
  </div>
</template>

<style scoped>
.tui-menu {
  display: flex;
  flex-direction: column;
  width: 100%;
  color: var(--text-primary);
  font-family: var(--font-sans);
  overflow: hidden;
  user-select: none;
}

.tui-menu.compact {
  width: min(490px, 86vw);
}

.tui-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: 30px;
  padding: 0 10px;
  border-bottom: 1px solid var(--border-subtle);
  font-size: var(--fs-xs);
  color: var(--text-muted);
}

.tui-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  font-weight: 600;
  color: var(--text-secondary);
}

.tui-title-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tui-glyph {
  flex: none;
  width: 13px;
  height: 13px;
  color: var(--accent);
}

.tui-count {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  flex: none;
  color: var(--text-faint);
}

.tui-count > svg,
.tui-empty > svg {
  width: 12px;
  height: 12px;
}

.mono-num {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.tui-list {
  max-height: 248px;
  overflow-y: auto;
  padding: 4px;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.tui-menu.compact .tui-list {
  max-height: 212px;
}

.tui-row {
  position: relative;
  display: grid;
  grid-template-columns: 20px minmax(0, auto) minmax(0, 1fr) auto 14px;
  align-items: center;
  gap: 8px;
  min-height: 28px;
  padding: 3px 8px 3px 6px;
  border-radius: var(--radius-sm);
  font-size: var(--fs-sm);
  line-height: 1.35;
  cursor: pointer;
  transition: background-color var(--dur-fast) var(--ease-out);
}

.tui-row:hover:not(.active) {
  background: var(--bg-hover);
}

.tui-row.active {
  background: var(--accent-soft);
}

.tui-row.active::before {
  content: "";
  position: absolute;
  inset-block: 6px;
  inset-inline-start: 0;
  width: 2px;
  border-radius: var(--radius-full);
  background: var(--accent);
}

.tui-icon {
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: var(--radius-xs);
  color: var(--text-faint);
}

.tui-icon > svg {
  width: 14px;
  height: 14px;
}

.tui-icon[data-kind="rule"] {
  color: var(--accent);
}

.tui-icon[data-kind="path"] {
  color: var(--info);
}

.tui-icon[data-kind="snippet"] {
  color: var(--warn);
}

.tui-icon[data-kind="history"] {
  color: var(--text-muted);
}

.tui-label {
  font-family: var(--font-mono);
  font-weight: 500;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 280px;
}

.tui-row.active .tui-label {
  color: var(--text-primary);
  font-weight: 600;
}

.tui-desc {
  min-width: 0;
  font-size: var(--fs-xs);
  color: var(--text-faint);
  text-align: end;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tui-row.active .tui-desc {
  color: var(--text-muted);
}

.tui-badge {
  display: inline-flex;
  align-items: center;
  height: 16px;
  padding: 0 5px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-xs);
  font-size: var(--fs-2xs);
  font-weight: 500;
  line-height: 1;
  color: var(--text-faint);
  white-space: nowrap;
}

.tui-badge[data-kind="rule"] {
  border-color: transparent;
  background: var(--accent-soft);
  color: var(--accent);
}

.tui-badge[data-kind="path"] {
  border-color: transparent;
  background: color-mix(in srgb, var(--info) 12%, transparent);
  color: var(--info);
}

.tui-badge[data-kind="snippet"] {
  border-color: transparent;
  background: var(--warn-bg);
  color: var(--warn);
}

.tui-badge[data-kind="history"] {
  background: var(--bg-hover);
  color: var(--text-muted);
}

.tui-enter {
  width: 13px;
  height: 13px;
  color: var(--accent);
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease-out);
}

.tui-row.active .tui-enter {
  opacity: 0.9;
}

.tui-empty {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 10px 12px;
  font-size: var(--fs-sm);
  color: var(--text-muted);
}

.tui-footer {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 12px;
  padding: 6px 10px;
  border-top: 1px solid var(--border-subtle);
  background: color-mix(in srgb, var(--bg-sunken) 55%, var(--bg-overlay));
  font-size: var(--fs-2xs);
  color: var(--text-faint);
}

.tui-hint {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  white-space: nowrap;
}

.tui-hint > .kbd {
  height: 16px;
  min-width: 16px;
  padding: 0 4px;
}

.tui-menu.is-mobile .tui-list {
  max-height: min(210px, calc(var(--app-vh, 100dvh) * 0.34));
}

.tui-menu.is-mobile .tui-row {
  grid-template-columns: 20px minmax(0, auto) minmax(0, 1fr) auto;
  min-height: 44px;
  padding: 6px 10px 6px 8px;
  font-size: var(--fs-md);
}

.tui-menu.is-mobile .tui-label {
  max-width: 56vw;
}

.tui-menu.is-mobile .tui-enter {
  display: none;
}

@media (pointer: coarse) {
  .tui-row {
    min-height: 44px;
    padding: 6px 10px 6px 8px;
  }
}
</style>
