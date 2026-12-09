<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import {
  FingerprintPattern,
  Info,
  ShieldAlert,
  ShieldCheck,
  ShieldX,
  TriangleAlert,
  X,
} from "@lucide/vue";
import { useI18n } from "@/i18n";
import type { HostKeyChallenge, HostKeyDecision } from "@/types/session";

const { t } = useI18n();

export interface PendingHostKeyPrompt {
  challengeId: string;
  challenge: HostKeyChallenge;
}

const props = defineProps<{
  prompt: PendingHostKeyPrompt | null;
}>();

const emit = defineEmits<{
  decide: [challengeId: string, decision: HostKeyDecision];
}>();

const dialogRef = ref<HTMLDialogElement | null>(null);
const activeChallengeId = ref<string | null>(null);

watch(
  () => props.prompt,
  async (nextPrompt) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (nextPrompt) {
      activeChallengeId.value = nextPrompt.challengeId;
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      activeChallengeId.value = null;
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

  const challengeId = activeChallengeId.value;
  activeChallengeId.value = null;
  if (!challengeId) {
    return;
  }

  let decision: HostKeyDecision = "reject";
  if (raw === "accept_and_save" || raw === "accept_once" || raw === "reject") {
    decision = raw;
  }
  emit("decide", challengeId, decision);
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog hostkey-dialog"
    :class="{ 'is-changed': prompt?.challenge.status === 'changed' }"
    aria-labelledby="hostkey-dialog-title"
    @close="handleClose"
  >
    <template v-if="prompt">
      <header class="modal-header">
        <div
          class="modal-header-icon"
          :class="prompt.challenge.status === 'changed' ? 'is-danger' : 'is-accent'"
          aria-hidden="true"
        >
          <ShieldAlert v-if="prompt.challenge.status === 'changed'" />
          <FingerprintPattern v-else />
        </div>
        <div class="modal-heading">
          <h1 id="hostkey-dialog-title" class="modal-title">
            {{
              prompt.challenge.status === "changed"
                ? t("hostKey.changedTitle")
                : t("hostKey.firstTitle")
            }}
          </h1>
          <p class="modal-subtitle hk-sub">
            <span
              class="badge badge-pill"
              :class="prompt.challenge.status === 'changed' ? 'badge-danger' : 'badge-accent'"
            >
              {{ prompt.challenge.status === "changed" ? t("hostKey.changedBadge") : t("hostKey.firstBadge") }}
            </span>
            <code class="hk-target">{{ prompt.challenge.hostname }}:{{ prompt.challenge.port }}</code>
          </p>
        </div>
        <!-- X maps to the same "reject" decision as the safe default button -->
        <button
          type="submit"
          form="hostkey-decision-form"
          value="reject"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          :title="t('hostKey.rejectTitle')"
          :aria-label="t('hostKey.rejectTitle')"
        >
          <X />
        </button>
      </header>

      <div class="modal-body">
        <p v-if="prompt.challenge.status === 'changed'" class="callout callout-danger" role="alert">
          <ShieldAlert aria-hidden="true" />
          <span>
            {{ t("hostKey.changedWarn") }}
          </span>
        </p>
        <p v-else class="callout callout-info">
          <Info aria-hidden="true" />
          <span>{{ t("hostKey.firstInfo") }}</span>
        </p>

        <dl class="meta-list meta-grid">
          <div class="meta-item">
            <dt>{{ t("hostKey.targetAddr") }}</dt>
            <dd class="mono-val">{{ prompt.challenge.hostname }}:{{ prompt.challenge.port }}</dd>
          </div>
          <div class="meta-item">
            <dt>{{ t("hostKey.keyType") }}</dt>
            <dd class="mono-val">{{ prompt.challenge.keyType }}</dd>
          </div>
        </dl>

        <dl class="meta-list">
          <div v-if="prompt.challenge.oldFingerprint" class="fp-item">
            <dt>{{ t("hostKey.oldFp") }}</dt>
            <dd class="fp-block old-fp">{{ prompt.challenge.oldFingerprint }}</dd>
          </div>
          <div class="fp-item">
            <dt>{{ prompt.challenge.status === "changed" ? t("hostKey.newFpChanged") : t("hostKey.sha256Fp") }}</dt>
            <dd class="fp-block new-fp">{{ prompt.challenge.newFingerprint }}</dd>
          </div>
        </dl>
      </div>

      <form id="hostkey-decision-form" method="dialog" class="modal-actions">
        <button type="submit" value="reject" class="btn btn-safe" autofocus>
          <ShieldX />
          {{ t("hostKey.rejectBtn") }}
        </button>
        <button type="submit" value="accept_once" class="btn btn-ghost">
          {{ t("hostKey.acceptOnceBtn") }}
        </button>
        <button
          type="submit"
          value="accept_and_save"
          class="btn"
          :class="prompt.challenge.status === 'changed' ? 'btn-danger' : 'btn-primary'"
        >
          <TriangleAlert v-if="prompt.challenge.status === 'changed'" />
          <ShieldCheck v-else />
          {{ prompt.challenge.status === "changed" ? t("hostKey.overwriteBtn") : t("hostKey.trustAndSaveBtn") }}
        </button>
      </form>
    </template>
  </dialog>
</template>

<style scoped>
.hk-sub {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 6px;
}

.hk-target {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
}

.meta-list {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 14px;
  margin: 0;
}

.meta-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 1px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--border-subtle);
  overflow: hidden;
}

.meta-item {
  min-width: 0;
  padding: 9px 12px;
  background: var(--bg-overlay);
}

.meta-list dt {
  margin-bottom: 4px;
  font-size: var(--fs-xs);
  font-weight: 500;
  color: var(--text-muted);
}

.meta-list dd {
  margin: 0;
}

.mono-val {
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  font-variant-numeric: tabular-nums;
  color: var(--text-primary);
  word-break: break-all;
}

.fp-block {
  padding: 10px 12px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  font-variant-numeric: tabular-nums;
  line-height: 1.6;
  word-break: break-all;
  user-select: all;
  cursor: text;
}

.new-fp {
  border-left: 3px solid var(--accent);
}

.old-fp {
  border-left: 3px solid var(--border-strong);
  color: var(--text-muted);
}

.hostkey-dialog.is-changed .new-fp {
  border-color: var(--danger-border);
  border-left-color: var(--danger);
  background: color-mix(in srgb, var(--danger-bg) 60%, var(--bg-sunken));
}

.btn-safe {
  font-weight: 600;
}

.hk-target {
  overflow-wrap: anywhere;
}

@media (max-width: 480px) {
  /* Long hostnames need the full width */
  .meta-grid {
    grid-template-columns: minmax(0, 1fr);
  }

  .mono-val {
    word-break: normal;
    overflow-wrap: anywhere;
  }

  /* Decision buttons fill their rows instead of a ragged right-aligned wrap */
  .modal-actions > .btn {
    flex: 1 1 auto;
  }
}
</style>
