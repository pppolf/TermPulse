<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { CircleAlert, CornerDownLeft, History, Plus, Star, Trash2, X } from "@lucide/vue";
import {
  completionClearHistory,
  completionDeleteHistory,
  completionListHistory,
} from "@/api/completion";
import { isTauriRuntime } from "@/api/health";
import { useI18n } from "@/i18n";
import { useHostsStore } from "@/stores/hosts";
import type { HistoryEntry } from "@/types/host";

const props = defineProps<{
  open: boolean;
  activeHostId: string | null;
  initialDraftCommand?: string;
}>();

const emit = defineEmits<{
  close: [];
  useCommand: [command: string];
}>();

const { t } = useI18n();
const hostsStore = useHostsStore();
const dialogRef = ref<HTMLDialogElement | null>(null);
const activeTab = ref<"snippets" | "history">("snippets");

const title = ref("");
const command = ref("");
const scopeType = ref<"global" | "host">("global");
const historyItems = ref<HistoryEntry[]>([]);
const filterActiveHostOnly = ref(false);
const errorMsg = ref<string | null>(null);

async function loadHistory() {
  if (!isTauriRuntime()) {
    return;
  }
  historyItems.value = await completionListHistory(
    filterActiveHostOnly.value ? props.activeHostId : null,
    200,
  );
}

watch(
  () => props.open,
  async (isOpen) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen) {
      errorMsg.value = null;
      if (props.initialDraftCommand) {
        command.value = props.initialDraftCommand;
      }
      await loadHistory();
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close("");
    }
  },
);

watch(filterActiveHostOnly, () => {
  void loadHistory();
});

function handleClose() {
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  emit("close");
}

async function handleSaveSnippet() {
  errorMsg.value = null;
  if (!title.value.trim() || !command.value.trim()) {
    errorMsg.value = t("snips.errRequired");
    return;
  }
  await hostsStore.saveSnippet({
    title: title.value.trim(),
    command: command.value.trim(),
    scopeType: scopeType.value === "host" && props.activeHostId ? "host" : "global",
    scopeId: scopeType.value === "host" ? props.activeHostId : null,
  });
  title.value = "";
  command.value = "";
}

async function handleDeleteHistory(id: string) {
  await completionDeleteHistory(id);
  await loadHistory();
}

async function handleClearHistory() {
  await completionClearHistory(
    filterActiveHostOnly.value ? props.activeHostId : null,
  );
  await loadHistory();
}

function pickCommand(cmd: string) {
  emit("useCommand", cmd);
  emit("close");
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-lg"
    aria-labelledby="sh-title"
    @close="handleClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true">
        <Star />
      </div>
      <div class="modal-heading">
        <h1 id="sh-title" class="modal-title">{{ t("snips.title") }}</h1>
        <p class="modal-subtitle">{{ t("snips.subtitle") }}</p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        :title="t('common.close')"
        :aria-label="t('common.close')"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>

    <div class="tabbar">
      <div class="segmented" role="tablist" :aria-label="t('snips.tabsAria')">
        <button
          type="button"
          role="tab"
          :aria-selected="activeTab === 'snippets'"
          class="seg-tab"
          @click="activeTab = 'snippets'"
        >
          <Star aria-hidden="true" />
          {{ t("snips.tabSnippets") }}
          <span class="tab-count">{{ hostsStore.snippets.length }}</span>
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="activeTab === 'history'"
          class="seg-tab"
          @click="activeTab = 'history'; loadHistory()"
        >
          <History aria-hidden="true" />
          {{ t("snips.tabHistory") }}
          <span class="tab-count">{{ historyItems.length }}</span>
        </button>
      </div>
    </div>

    <div class="modal-body">
      <section v-if="activeTab === 'snippets'" class="panel" role="tabpanel">
        <form class="snip-form" @submit.prevent="handleSaveSnippet">
          <h2 class="section-title">{{ t("snips.newTitle") }}</h2>
          <div class="row">
            <div class="field">
              <label for="sn-title">{{ t("snips.nameLabel") }}</label>
              <input
                id="sn-title"
                v-model="title"
                type="text"
                required
                :placeholder="t('snips.namePlaceholder')"
              />
            </div>
            <div class="field">
              <label for="sn-scope">{{ t("snips.scopeLabel") }}</label>
              <select id="sn-scope" v-model="scopeType">
                <option value="global">{{ t("snips.scopeGlobal") }}</option>
                <option value="host" :disabled="!props.activeHostId">
                  {{ t("snips.scopeHost") }}
                </option>
              </select>
            </div>
          </div>
          <div class="field">
            <label for="sn-cmd">{{ t("snips.cmdLabel") }}</label>
            <div class="input-group">
              <input
                id="sn-cmd"
                v-model="command"
                class="mono"
                type="text"
                required
                autocorrect="off"
                autocapitalize="none"
                spellcheck="false"
                placeholder="docker logs -f --tail 200 {{container}}"
              />
              <button type="submit" class="btn btn-primary">
                <Plus aria-hidden="true" />
                {{ t("snips.addBtn") }}
              </button>
            </div>
            <p class="field-hint">
              {{ t("snips.placeholderHintBefore") }} <code>{{ t("snips.placeholderToken") }}</code> {{ t("snips.placeholderHintAfter") }}
            </p>
          </div>
          <p v-if="errorMsg" class="err-msg" role="alert">
            <CircleAlert :size="14" aria-hidden="true" />
            {{ errorMsg }}
          </p>
        </form>

        <ul v-if="hostsStore.snippets.length > 0" class="list item-list">
          <li v-for="sn in hostsStore.snippets" :key="sn.id" class="item-row">
            <div class="card-info">
              <div class="card-title">
                <strong>{{ sn.title }}</strong>
                <span
                  class="badge"
                  :class="{ 'badge-accent': sn.scopeType === 'host' }"
                >{{ sn.scopeType === "host" ? t("snips.badgeHost") : t("snips.badgeGlobal") }}</span>
              </div>
              <code class="cmd">{{ sn.command }}</code>
            </div>
            <div class="card-ops">
              <button
                type="button"
                class="btn btn-ghost btn-icon btn-sm"
                :title="t('snips.insertDraft')"
                :aria-label="t('snips.insertDraft')"
                @click="pickCommand(sn.command)"
              >
                <CornerDownLeft />
              </button>
              <button
                type="button"
                class="btn btn-danger-ghost btn-icon btn-sm"
                :title="t('common.delete')"
                :aria-label="t('common.delete')"
                @click="hostsStore.removeSnippet(sn.id)"
              >
                <Trash2 />
              </button>
            </div>
          </li>
        </ul>
        <div v-else class="empty-state">
          <div class="empty-icon"><Star aria-hidden="true" /></div>
          <p>{{ t("snips.emptySnippets") }}</p>
        </div>
      </section>

      <section v-else class="panel" role="tabpanel">
        <div class="hist-toolbar">
          <div class="check-row">
            <input
              id="hist-only-active"
              v-model="filterActiveHostOnly"
              type="checkbox"
              :disabled="!props.activeHostId"
            />
            <label for="hist-only-active">{{ t("snips.filterActiveHost") }}</label>
          </div>
          <button
            type="button"
            class="btn btn-danger-ghost btn-sm"
            :disabled="historyItems.length === 0"
            @click="handleClearHistory"
          >
            <Trash2 aria-hidden="true" />
            {{ filterActiveHostOnly ? t("snips.clearHostHistory") : t("snips.clearAllHistory") }}
          </button>
        </div>

        <ul v-if="historyItems.length > 0" class="list item-list">
          <li v-for="item in historyItems" :key="item.id" class="item-row">
            <div class="card-info">
              <code class="cmd">{{ item.command }}</code>
              <span class="meta">
                {{ t("snips.usedCount", { user: item.username, count: item.useCount }) }}
              </span>
            </div>
            <div class="card-ops">
              <button
                type="button"
                class="btn btn-ghost btn-icon btn-sm"
                :title="t('snips.insertDraft')"
                :aria-label="t('snips.insertDraft')"
                @click="pickCommand(item.command)"
              >
                <CornerDownLeft />
              </button>
              <button
                type="button"
                class="btn btn-danger-ghost btn-icon btn-sm"
                :title="t('common.delete')"
                :aria-label="t('common.delete')"
                @click="handleDeleteHistory(item.id)"
              >
                <Trash2 />
              </button>
            </div>
          </li>
        </ul>
        <div v-else class="empty-state">
          <div class="empty-icon"><History aria-hidden="true" /></div>
          <p>
            {{ t("snips.emptyHistory") }}
          </p>
        </div>
      </section>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('close')">
          {{ t("common.close") }}
        </button>
      </footer>
    </div>
  </dialog>
</template>

<style scoped>
.tabbar {
  flex: none;
  padding: 12px 20px 0;
}

.tab-count {
  min-width: 18px;
  padding: 0 5px;
  border-radius: var(--radius-full);
  background: var(--bg-active);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  line-height: 16px;
  text-align: center;
}

.seg-tab[aria-selected="true"] .tab-count {
  background: var(--accent-soft);
  color: var(--accent);
}

.panel {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.snip-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-lg);
  background: var(--bg-elevated);
}

.row {
  display: grid;
  grid-template-columns: 1.5fr 1fr;
  gap: 12px;
}

.field-hint code {
  padding: 0 4px;
  border-radius: var(--radius-xs);
  background: var(--bg-hover);
  color: var(--text-secondary);
  font-size: var(--fs-2xs);
}

.hist-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.item-list {
  max-height: 46vh;
  overflow-y: auto;
}

.item-row {
  justify-content: space-between;
  transition: background-color var(--dur-fast) var(--ease-out);
}

.card-info {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.card-title {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.card-title strong {
  font-size: var(--fs-md);
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cmd {
  color: var(--accent);
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  line-height: 1.5;
  word-break: break-all;
}

.meta {
  color: var(--text-faint);
  font-size: var(--fs-xs);
}

.num {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.card-ops {
  display: flex;
  gap: 2px;
  flex-shrink: 0;
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease-out);
}

.item-row:hover .card-ops,
.item-row:focus-within .card-ops {
  opacity: 1;
}

@media (hover: none) {
  .card-ops {
    opacity: 1;
  }
}

.card-info {
  flex: 1 1 auto;
}

/* Phones: full-width tabs, single-column form, command input above its
   button, full snippet titles instead of a truncated one-liner. */
@media (max-width: 768px) {
  .tabbar {
    padding: 12px 16px 0;
  }

  .tabbar .segmented {
    display: flex;
  }

  .tab-count {
    flex: none;
  }

  .snip-form {
    padding: 12px;
  }

  .snip-form .input-group {
    flex-wrap: wrap;
  }

  .snip-form .input-group > input {
    flex: 1 1 100%;
    min-width: 0;
  }

  .snip-form .input-group > .btn {
    flex: 1 1 auto;
  }

  .hist-toolbar {
    flex-wrap: wrap;
  }

  .card-title {
    flex-wrap: wrap;
    row-gap: 2px;
  }

  .card-title strong {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .card-ops {
    opacity: 1;
  }
}

@media (max-width: 480px) {
  .row {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
