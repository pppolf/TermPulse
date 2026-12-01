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
import type { HostKeyChallenge, HostKeyDecision } from "@/types/session";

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
                ? "服务器主机密钥发生变化"
                : "核对服务器主机密钥指纹"
            }}
          </h1>
          <p class="modal-subtitle hk-sub">
            <span
              class="badge badge-pill"
              :class="prompt.challenge.status === 'changed' ? 'badge-danger' : 'badge-accent'"
            >
              {{ prompt.challenge.status === "changed" ? "高危警告 · 指纹已变更" : "首次连接校验" }}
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
          title="拒绝并断开"
          aria-label="拒绝并断开"
        >
          <X />
        </button>
      </header>

      <div class="modal-body">
        <p v-if="prompt.challenge.status === 'changed'" class="callout callout-danger" role="alert">
          <ShieldAlert aria-hidden="true" />
          <span>
            目标主机密钥与之前保存的记录不一致，可能存在中间人攻击或服务器重装。在向管理员核实新指纹之前，请勿继续发送凭据。
          </span>
        </p>
        <p v-else class="callout callout-info">
          <Info aria-hidden="true" />
          <span>客户端尚未记录该主机的身份。请核对以下 SHA256 指纹无误后再进入认证。</span>
        </p>

        <dl class="meta-list meta-grid">
          <div class="meta-item">
            <dt>目标地址</dt>
            <dd class="mono-val">{{ prompt.challenge.hostname }}:{{ prompt.challenge.port }}</dd>
          </div>
          <div class="meta-item">
            <dt>密钥类型</dt>
            <dd class="mono-val">{{ prompt.challenge.keyType }}</dd>
          </div>
        </dl>

        <dl class="meta-list">
          <div v-if="prompt.challenge.oldFingerprint" class="fp-item">
            <dt>旧指纹（已保存）</dt>
            <dd class="fp-block old-fp">{{ prompt.challenge.oldFingerprint }}</dd>
          </div>
          <div class="fp-item">
            <dt>{{ prompt.challenge.status === "changed" ? "新指纹（本次收到）" : "SHA256 指纹" }}</dt>
            <dd class="fp-block new-fp">{{ prompt.challenge.newFingerprint }}</dd>
          </div>
        </dl>
      </div>

      <form id="hostkey-decision-form" method="dialog" class="modal-actions">
        <button type="submit" value="reject" class="btn btn-safe" autofocus>
          <ShieldX />
          拒绝并断开
        </button>
        <button type="submit" value="accept_once" class="btn btn-ghost">
          仅本次信任
        </button>
        <button
          type="submit"
          value="accept_and_save"
          class="btn"
          :class="prompt.challenge.status === 'changed' ? 'btn-danger' : 'btn-primary'"
        >
          <TriangleAlert v-if="prompt.challenge.status === 'changed'" />
          <ShieldCheck v-else />
          {{ prompt.challenge.status === "changed" ? "确认覆盖并连接" : "信任并保存指纹" }}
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
