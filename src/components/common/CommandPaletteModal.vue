<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  Command,
  Search,
  Server,
  Sparkles,
  SquareTerminal,
  Star,
  X,
} from "@lucide/vue";
import {
  filterPaletteItems,
  getPaletteCategoryLabel,
  type PaletteCategory,
  type PaletteItem,
} from "@/utils/commandPalette";
import { useI18n } from "@/i18n";

const { t } = useI18n();

const props = defineProps<{
  open: boolean;
  items: PaletteItem[];
}>();

const emit = defineEmits<{
  close: [];
}>();

const dialogRef = ref<HTMLDialogElement | null>(null);
const inputRef = ref<HTMLInputElement | null>(null);
const query = ref("");
const activeIndex = ref(0);

const filteredItems = computed(() => filterPaletteItems(props.items, query.value, 36));

const groupedItems = computed(() => {
  const groups: Array<{
    category: PaletteCategory;
    label: string;
    items: Array<{ item: PaletteItem; flatIndex: number }>;
  }> = [];
  const byCategory = new Map<
    PaletteCategory,
    Array<{ item: PaletteItem; flatIndex: number }>
  >();

  filteredItems.value.forEach((item, flatIndex) => {
    let bucket = byCategory.get(item.category);
    if (!bucket) {
      bucket = [];
      byCategory.set(item.category, bucket);
      groups.push({
        category: item.category,
        label: getPaletteCategoryLabel(item.category),
        items: bucket,
      });
    }
    bucket.push({ item, flatIndex });
  });

  return groups;
});

watch(filteredItems, () => {
  activeIndex.value = 0;
});

watch(
  () => props.open,
  async (isOpen) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen) {
      query.value = "";
      activeIndex.value = 0;
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
      inputRef.value?.focus();
    } else if (dialog.open) {
      dialog.close();
    }
  },
);

function handleDialogClose() {
  emit("close");
}

// Fallback light-dismiss for WebViews without native <dialog closedby="any"> support.
function handleDialogClick(event: MouseEvent) {
  const dialog = dialogRef.value;
  if (!dialog || "closedBy" in HTMLDialogElement.prototype) {
    return;
  }
  if (event.target !== dialog) {
    return;
  }
  const rect = dialog.getBoundingClientRect();
  const inside =
    rect.top <= event.clientY &&
    event.clientY <= rect.top + rect.height &&
    rect.left <= event.clientX &&
    event.clientX <= rect.left + rect.width;
  if (!inside) {
    dialog.close();
  }
}

function selectItem(item: PaletteItem) {
  dialogRef.value?.close();
  item.run();
}

function handleKeydown(event: KeyboardEvent) {
  const total = filteredItems.value.length;
  if (event.key === "ArrowDown" && total > 0) {
    event.preventDefault();
    activeIndex.value = (activeIndex.value + 1) % total;
    return;
  }
  if (event.key === "ArrowUp" && total > 0) {
    event.preventDefault();
    activeIndex.value = (activeIndex.value - 1 + total) % total;
    return;
  }
  if (event.key === "Enter" && total > 0) {
    event.preventDefault();
    const chosen = filteredItems.value[Math.min(activeIndex.value, total - 1)];
    if (chosen) {
      selectItem(chosen);
    }
  }
}

function categoryIcon(category: PaletteCategory) {
  switch (category) {
    case "session":
      return SquareTerminal;
    case "host":
      return Server;
    case "snippet":
      return Star;
    case "action":
      return Sparkles;
  }
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog palette-dialog"
    closedby="any"
    :aria-label="t('palette.dialogLabel')"
    @close="handleDialogClose"
    @click="handleDialogClick"
  >
    <div class="palette-search-bar">
      <Search class="palette-search-ico" aria-hidden="true" />
      <label for="command-palette-input" class="visually-hidden">
        {{ t("palette.searchLabel") }}
      </label>
      <input
        id="command-palette-input"
        ref="inputRef"
        v-model="query"
        type="search"
        class="bare palette-input"
        :placeholder="t('palette.searchPlaceholder')"
        autocorrect="off"
        autocapitalize="none"
        spellcheck="false"
        @keydown="handleKeydown"
      />
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        :title="t('palette.closeTitle')"
        :aria-label="t('palette.closeLabel')"
        @click="dialogRef?.close()"
      >
        <X aria-hidden="true" />
      </button>
    </div>

    <div class="palette-results" role="listbox" :aria-label="t('palette.resultsLabel')">
      <div v-if="groupedItems.length === 0" class="palette-empty">
        <Command :size="18" aria-hidden="true" />
        <span>{{ t("palette.empty", { query: query.trim() }) }}</span>
      </div>

      <section
        v-for="group in groupedItems"
        :key="group.category"
        class="palette-group"
        :aria-label="group.label"
      >
        <h2 class="palette-group-title">{{ group.label }}</h2>
        <button
          v-for="{ item, flatIndex } in group.items"
          :key="item.id"
          type="button"
          role="option"
          :aria-selected="flatIndex === activeIndex"
          class="palette-row"
          :class="{ 'is-active': flatIndex === activeIndex }"
          @mouseenter="activeIndex = flatIndex"
          @click="selectItem(item)"
        >
          <span class="palette-row-ico" aria-hidden="true">
            <component :is="categoryIcon(item.category)" :size="15" />
          </span>
          <span class="palette-row-body">
            <span class="palette-row-title">{{ item.title }}</span>
            <span v-if="item.subtitle" class="palette-row-sub mono">{{ item.subtitle }}</span>
          </span>
          <span v-if="item.badge" class="badge palette-row-badge">{{ item.badge }}</span>
          <kbd v-if="item.shortcut" class="kbd">{{ item.shortcut }}</kbd>
        </button>
      </section>
    </div>

    <footer class="palette-foot">
      <span><kbd class="kbd">↑</kbd> <kbd class="kbd">↓</kbd> {{ t("palette.foot.select") }}</span>
      <span><kbd class="kbd">Enter</kbd> {{ t("palette.foot.run") }}</span>
      <span><kbd class="kbd">Esc</kbd> {{ t("palette.foot.close") }}</span>
    </footer>
  </dialog>
</template>

<style scoped>
.palette-dialog {
  width: min(580px, calc(100vw - 24px));
  max-height: min(520px, calc(100dvh - 48px));
  padding: 0;
  margin-top: min(12vh, 96px);
  margin-bottom: auto;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.palette-dialog:not([open]) {
  display: none;
}

.palette-search-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border-color);
  background: var(--bg-overlay);
}

.palette-search-ico {
  width: 16px;
  height: 16px;
  flex: none;
  color: var(--text-muted);
}

.palette-input {
  flex: 1 1 auto;
  min-width: 0;
  height: 28px;
  border: 0;
  background: transparent;
  color: var(--text-primary);
  font-size: var(--fs-lg);
  outline: none;
}

.palette-input::placeholder {
  color: var(--text-faint);
}

.palette-results {
  flex: 1 1 auto;
  min-height: 120px;
  overflow-y: auto;
  padding: 6px;
}

.palette-empty {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 28px 16px;
  color: var(--text-muted);
  font-size: var(--fs-md);
}

.palette-group + .palette-group {
  margin-top: 8px;
  padding-top: 6px;
  border-top: 1px solid var(--border-subtle);
}

.palette-group-title {
  margin: 0 0 4px;
  padding: 2px 8px;
  font-size: var(--fs-xs);
  font-weight: 600;
  color: var(--text-faint);
  letter-spacing: 0.03em;
}

.palette-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 7px 10px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-primary);
  text-align: start;
  cursor: pointer;
  transition: background-color var(--dur-fast) var(--ease-out);
}

.palette-row.is-active,
.palette-row:hover {
  background: var(--accent-soft);
}

.palette-row-ico {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  flex: none;
  border-radius: var(--radius-xs);
  background: var(--bg-elevated);
  color: var(--text-secondary);
}

.palette-row.is-active .palette-row-ico {
  color: var(--accent);
}

.palette-row-body {
  display: flex;
  flex-direction: column;
  flex: 1 1 auto;
  min-width: 0;
}

.palette-row-title {
  font-size: var(--fs-md);
  font-weight: 500;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.palette-row-sub {
  font-size: var(--fs-xs);
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.palette-row-badge {
  flex: none;
}

.palette-foot {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 7px 12px;
  border-top: 1px solid var(--border-subtle);
  background: var(--bg-surface);
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

@media (max-width: 640px) {
  .palette-dialog {
    margin-top: 12px;
  }

  .palette-input {
    font-size: 16px;
  }

  .palette-row {
    min-height: 44px;
  }
}
</style>
