<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { Eye, EyeOff, Info, KeySquare, LogIn, X } from "@lucide/vue";
import type { KeyboardInteractiveChallenge } from "@/types/session";

const props = defineProps<{
  challenge: KeyboardInteractiveChallenge | null;
}>();

const emit = defineEmits<{
  submit: [answers: string[]];
  cancel: [];
}>();

const dialogRef = ref<HTMLDialogElement | null>(null);
const firstInputRef = ref<HTMLInputElement | null>(null);
const answers = ref<string[]>([]);
const revealed = ref<boolean[]>([]);

watch(
  () => props.challenge,
  async (nextChallenge) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (nextChallenge) {
      answers.value = nextChallenge.prompts.map(() => "");
      revealed.value = nextChallenge.prompts.map((p) => p.echo);
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
      firstInputRef.value?.focus();
    } else if (dialog.open) {
      dialog.close("");
    }
  },
  { immediate: true },
);

function setFirstInputRef(idx: number, el: unknown) {
  if (idx === 0) {
    firstInputRef.value = (el as HTMLInputElement | null) ?? null;
  }
}

function handleDialogClose() {
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  if (props.challenge) {
    emit("cancel");
  }
}

function handleSubmit() {
  emit("submit", [...answers.value]);
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog"
    aria-labelledby="kbd-auth-title"
    @close="handleDialogClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true">
        <KeySquare />
      </div>
      <div class="modal-heading">
        <h1 id="kbd-auth-title" class="modal-title">
          {{ props.challenge?.name?.trim() || "交互式身份验证（2FA / PAM）" }}
        </h1>
        <p v-if="props.challenge" class="modal-subtitle mono">
          {{ props.challenge.username }}@{{ props.challenge.hostname }}:{{ props.challenge.port }}
        </p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        title="取消验证"
        aria-label="取消验证"
        @click="emit('cancel')"
      >
        <X />
      </button>
    </header>

    <form v-if="props.challenge" class="modal-form" @submit.prevent="handleSubmit">
      <p v-if="props.challenge.instructions.trim()" class="callout callout-info">
        <Info aria-hidden="true" />
        <span class="kbd-instructions">{{ props.challenge.instructions }}</span>
      </p>

      <div
        v-for="(field, idx) in props.challenge.prompts"
        :key="idx"
        class="field"
      >
        <label :for="`kbd-prompt-${idx}`">{{ field.prompt.trim() || `验证项 ${idx + 1}` }}</label>
        <div class="input-group">
          <input
            :id="`kbd-prompt-${idx}`"
            :ref="(el) => setFirstInputRef(idx, el)"
            v-model="answers[idx]"
            :type="revealed[idx] ? 'text' : 'password'"
            autocomplete="one-time-code"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
            :autofocus="idx === 0"
          />
          <button
            v-if="!field.echo"
            type="button"
            class="btn btn-icon"
            :title="revealed[idx] ? '隐藏输入' : '显示输入'"
            :aria-label="revealed[idx] ? '隐藏输入' : '显示输入'"
            :aria-pressed="revealed[idx]"
            @click="revealed[idx] = !revealed[idx]"
          >
            <EyeOff v-if="revealed[idx]" />
            <Eye v-else />
          </button>
        </div>
      </div>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('cancel')">取消连接</button>
        <button type="submit" class="btn btn-primary">
          <LogIn aria-hidden="true" />
          提交验证
        </button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.kbd-instructions {
  white-space: pre-wrap;
  word-break: break-word;
  overflow-wrap: anywhere;
}

.modal-title,
.modal-subtitle,
.field > label {
  overflow-wrap: anywhere;
}

@media (max-width: 480px) {
  footer.actions > .btn {
    flex: 1 1 auto;
  }
}
</style>
