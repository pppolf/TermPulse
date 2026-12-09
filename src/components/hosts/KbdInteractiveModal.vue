<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { Eye, EyeOff, Info, KeySquare, LogIn, X } from "@lucide/vue";
import { useI18n } from "@/i18n";
import type { KeyboardInteractiveChallenge } from "@/types/session";

const { t } = useI18n();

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
          {{ props.challenge?.name?.trim() || t("kbdAuth.defaultTitle") }}
        </h1>
        <p v-if="props.challenge" class="modal-subtitle mono">
          {{ props.challenge.username }}@{{ props.challenge.hostname }}:{{ props.challenge.port }}
        </p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        :title="t('kbdAuth.cancelTitle')"
        :aria-label="t('kbdAuth.cancelTitle')"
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
        <label :for="`kbd-prompt-${idx}`">{{ field.prompt.trim() || t("kbdAuth.promptFallback", { index: idx + 1 }) }}</label>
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
            :title="revealed[idx] ? t('kbdAuth.hideInput') : t('kbdAuth.showInput')"
            :aria-label="revealed[idx] ? t('kbdAuth.hideInput') : t('kbdAuth.showInput')"
            :aria-pressed="revealed[idx]"
            @click="revealed[idx] = !revealed[idx]"
          >
            <EyeOff v-if="revealed[idx]" />
            <Eye v-else />
          </button>
        </div>
      </div>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('cancel')">{{ t("kbdAuth.cancelBtn") }}</button>
        <button type="submit" class="btn btn-primary">
          <LogIn aria-hidden="true" />
          {{ t("kbdAuth.submitBtn") }}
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
