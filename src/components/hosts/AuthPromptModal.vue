<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  Bot,
  CircleAlert,
  Eye,
  EyeOff,
  FileKey,
  Info,
  KeyRound,
  Lock,
  LockKeyhole,
  LogIn,
  X,
} from "@lucide/vue";
import { isTauriRuntime } from "@/api/health";
import { readLocalKeyFile } from "@/api/hosts";
import { formatIpcError } from "@/api/session";
import { useI18n } from "@/i18n";
import type { AuthType } from "@/types/session";

export interface AuthPromptTarget {
  hostId: string | null;
  tabId: string | null;
  title: string;
  hostname: string;
  port: number;
  username: string;
  reason?: string | null;
  canRemember: boolean;
}

export interface AuthPromptResult {
  authType: AuthType;
  password?: string;
  privateKeyPem?: string;
  passphrase?: string;
  remember: boolean;
}

const props = defineProps<{
  target: AuthPromptTarget | null;
}>();

const emit = defineEmits<{
  cancel: [];
  submit: [result: AuthPromptResult];
}>();

const { t } = useI18n();
const dialogRef = ref<HTMLDialogElement | null>(null);
const passwordInputRef = ref<HTMLInputElement | null>(null);

const authType = ref<AuthType>("password");
const password = ref("");
const showPassword = ref(false);
const privateKeyPem = ref("");
const passphrase = ref("");
const remember = ref(true);
const errorText = ref<string | null>(null);

watch(
  () => props.target,
  async (nextTarget) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (nextTarget) {
      authType.value = "password";
      password.value = "";
      showPassword.value = false;
      privateKeyPem.value = "";
      passphrase.value = "";
      remember.value = nextTarget.canRemember;
      errorText.value = null;
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
      passwordInputRef.value?.focus();
    } else if (dialog.open) {
      dialog.close("");
    }
  },
  { immediate: true },
);

function handleDialogClose() {
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  if (props.target) {
    emit("cancel");
  }
}

async function handlePickKeyFile() {
  if (!isTauriRuntime()) {
    errorText.value = t("auth.desktopKeyPickerOnly");
    return;
  }
  errorText.value = null;
  try {
    const picked = await openDialog({
      multiple: false,
      directory: false,
    });
    if (!picked || Array.isArray(picked)) {
      return;
    }
    privateKeyPem.value = await readLocalKeyFile(picked);
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}

function handleSubmit() {
  errorText.value = null;
  if (authType.value === "password" && !password.value) {
    errorText.value = t("auth.enterPassword");
    passwordInputRef.value?.focus();
    return;
  }
  if (authType.value === "private_key" && !privateKeyPem.value.trim()) {
    errorText.value = t("auth.enterPrivateKey");
    return;
  }

  emit("submit", {
    authType: authType.value,
    password: authType.value === "password" ? password.value : undefined,
    privateKeyPem:
      authType.value === "private_key" ? privateKeyPem.value : undefined,
    passphrase:
      authType.value === "private_key" && passphrase.value
        ? passphrase.value
        : undefined,
    remember: Boolean(props.target?.canRemember && remember.value),
  });
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog"
    aria-labelledby="auth-prompt-title"
    @close="handleDialogClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true"><LockKeyhole /></div>
      <div class="modal-heading">
        <h1 id="auth-prompt-title" class="modal-title">{{ t("authPrompt.title") }}</h1>
        <p v-if="props.target" class="modal-subtitle target-sub">
          <span class="target-name">{{ props.target.title }}</span>
          <span class="sep" aria-hidden="true">·</span>
          <code>{{ props.target.username }}@{{ props.target.hostname }}:{{ props.target.port }}</code>
        </p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        :title="t('common.cancel')"
        :aria-label="t('authPrompt.cancelAndClose')"
        @click="emit('cancel')"
      >
        <X />
      </button>
    </header>

    <form class="modal-form" @submit.prevent="handleSubmit">
      <p v-if="props.target?.reason" class="callout callout-danger" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ props.target.reason }}</span>
      </p>

      <fieldset class="auth-set">
        <legend>{{ t("authPrompt.method") }}</legend>
        <div class="segmented segmented-block" role="radiogroup">
          <input
            id="ap-auth-pwd"
            v-model="authType"
            type="radio"
            name="ap_auth_type"
            value="password"
          />
          <label for="ap-auth-pwd"><Lock /> {{ t("auth.password") }}</label>
          <input
            id="ap-auth-key"
            v-model="authType"
            type="radio"
            name="ap_auth_type"
            value="private_key"
          />
          <label for="ap-auth-key"><KeyRound /> {{ t("auth.privateKey") }}</label>
          <input
            id="ap-auth-agent"
            v-model="authType"
            type="radio"
            name="ap_auth_type"
            value="agent"
          />
          <label for="ap-auth-agent"><Bot /> {{ t("auth.localAgent") }}</label>
        </div>
      </fieldset>

      <div v-if="authType === 'password'" class="field">
        <label for="ap-password">{{ t("authPrompt.passwordLabel") }} <span class="req" aria-hidden="true">*</span></label>
        <div class="input-group">
          <input
            id="ap-password"
            ref="passwordInputRef"
            v-model="password"
            name="password"
            :type="showPassword ? 'text' : 'password'"
            autocomplete="current-password"
            :placeholder="t('authPrompt.passwordPlaceholder')"
            autofocus
          />
          <button
            type="button"
            class="btn btn-icon"
            :title="showPassword ? t('common.hidePassword') : t('common.showPassword')"
            :aria-label="t('common.showPassword')"
            :aria-pressed="showPassword"
            @click="showPassword = !showPassword"
          >
            <EyeOff v-if="showPassword" />
            <Eye v-else />
          </button>
        </div>
      </div>

      <p v-else-if="authType === 'agent'" class="callout callout-info">
        <Info />
        <span>
          {{ t("auth.agentHelp") }}
        </span>
      </p>

      <template v-else>
        <div class="field">
          <div class="label-row">
            <label for="ap-pem">{{ t("authPrompt.keyPemLabel") }} <span class="req" aria-hidden="true">*</span></label>
            <button type="button" class="btn btn-ghost btn-sm import-btn" @click="handlePickKeyFile">
              <FileKey />
              {{ t("auth.importFromFile") }}
            </button>
          </div>
          <textarea
            id="ap-pem"
            v-model="privateKeyPem"
            class="mono"
            name="private_key_pem"
            rows="4"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
            placeholder="-----BEGIN OPENSSH PRIVATE KEY-----"
          />
        </div>
        <div class="field">
          <label for="ap-passphrase">{{ t("authPrompt.passphraseLabel") }} <span class="opt">{{ t("auth.passphraseOptional") }}</span></label>
          <input
            id="ap-passphrase"
            v-model="passphrase"
            name="passphrase"
            type="password"
            autocomplete="current-password"
          />
        </div>
      </template>

      <div v-if="props.target?.canRemember" class="check-row remember-row">
        <input
          id="ap-remember"
          v-model="remember"
          type="checkbox"
          name="remember_credential"
        />
        <label for="ap-remember">
          {{ t("authPrompt.remember") }}
          <small>{{ t("authPrompt.rememberHint") }}</small>
        </label>
      </div>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorText }}</span>
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('cancel')">
          {{ t("common.cancel") }}
        </button>
        <button type="submit" class="btn btn-primary">
          <LogIn />
          {{ t("authPrompt.submit") }}
        </button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.target-sub {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.target-name {
  color: var(--text-secondary);
  font-weight: 500;
}

.sep {
  color: var(--text-faint);
}

.target-sub code {
  min-width: 0;
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
  overflow-wrap: anywhere;
}

.target-name {
  min-width: 0;
  overflow-wrap: anywhere;
}

.field > label,
.label-row > label {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.req {
  color: var(--danger);
  font-weight: 600;
}

.opt {
  color: var(--text-faint);
  font-size: var(--fs-xs);
  font-weight: 400;
}

.import-btn {
  color: var(--accent);
}

.callout code {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-primary);
}

.remember-row {
  padding: 10px 12px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
}

.err-msg > svg {
  flex: none;
  width: 14px;
  height: 14px;
  margin-top: 2px;
}
</style>
