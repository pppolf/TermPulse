<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { CopyPlus, Info, Replace, TriangleAlert, X } from "@lucide/vue";
import { useI18n } from "@/i18n";
import type { PendingConflict } from "@/stores/transfers";

const { t } = useI18n();

const props = defineProps<{
  conflict: PendingConflict | null;
}>();

const emit = defineEmits<{
  resolve: [action: "overwrite" | "rename" | "cancel"];
}>();

const dialogRef = ref<HTMLDialogElement | null>(null);
const active = ref(false);

watch(
  () => props.conflict,
  async (val) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (val) {
      active.value = true;
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      active.value = false;
      dialog.close("");
    }
  },
);

function handleClose() {
  const dialog = dialogRef.value;
  if (!dialog) {
    return;
  }
  const raw = dialog.returnValue;
  dialog.returnValue = "";
  if (!active.value) {
    return;
  }
  active.value = false;
  if (raw === "overwrite" || raw === "rename" || raw === "cancel") {
    emit("resolve", raw);
  } else {
    emit("resolve", "cancel");
  }
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog conflict-dialog"
    aria-labelledby="conflict-title"
    @close="handleClose"
  >
    <template v-if="props.conflict">
      <header class="modal-header">
        <div class="modal-header-icon is-warn" aria-hidden="true">
          <TriangleAlert />
        </div>
        <div class="modal-heading">
          <h1 id="conflict-title" class="modal-title">
            {{
              props.conflict.reason === "atomic_unsupported"
                ? t("conflict.titleAtomic")
                : t("conflict.titleExists")
            }}
          </h1>
          <p class="modal-subtitle">{{ t("conflict.subtitle") }}</p>
        </div>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          :title="t('conflict.cancelTitle')"
          :aria-label="t('conflict.closeAria')"
          @click="dialogRef?.close('cancel')"
        >
          <X />
        </button>
      </header>

      <div class="modal-body">
        <div class="target">
          <span class="target-label">{{ t("conflict.targetLabel") }}</span>
          <code class="target-path">{{ props.conflict.remotePath }}</code>
        </div>
        <p
          v-if="props.conflict.reason === 'atomic_unsupported'"
          class="callout callout-warn"
        >
          <TriangleAlert aria-hidden="true" />
          <span>
            {{ t("conflict.atomicWarnBefore") }} <code>posix-rename@openssh.com</code> {{ t("conflict.atomicWarnAfter") }}
          </span>
        </p>
        <p v-else class="callout callout-info">
          <Info aria-hidden="true" />
          <span>
            {{ t("conflict.existsInfo") }}
          </span>
        </p>
      </div>

      <form method="dialog" class="modal-actions">
        <button type="submit" value="cancel" class="btn" autofocus>
          {{ t("conflict.btnCancel") }}
        </button>
        <button type="submit" value="rename" class="btn">
          <CopyPlus aria-hidden="true" />
          {{ t("conflict.btnRename") }}
        </button>
        <button
          v-if="props.conflict.reason === 'target_exists'"
          type="submit"
          value="overwrite"
          class="btn btn-primary"
        >
          <Replace aria-hidden="true" />
          {{ t("conflict.btnOverwrite") }}
        </button>
      </form>
    </template>
  </dialog>
</template>

<style scoped>
.target {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.target-label {
  font-size: var(--fs-sm);
  font-weight: 500;
  color: var(--text-secondary);
}

.target-path {
  display: block;
  padding: 7px 10px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  line-height: 1.5;
  word-break: break-all;
}

.callout code {
  padding: 0 4px;
  border-radius: var(--radius-xs);
  background: var(--bg-hover);
  font-size: var(--fs-xs);
  overflow-wrap: anywhere;
}

.callout > span {
  min-width: 0;
}

/* Phones: let the three choices share full-width rows instead of crowding one line */
@media (max-width: 768px), (pointer: coarse) and (max-height: 540px) {
  .modal-actions .btn {
    flex: 1 1 auto;
  }
}
</style>
