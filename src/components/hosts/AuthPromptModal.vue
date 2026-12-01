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
    errorText.value = "请在桌面端使用本地私钥文件选择功能。";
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
    errorText.value = "请输入 SSH 登录密码。";
    passwordInputRef.value?.focus();
    return;
  }
  if (authType.value === "private_key" && !privateKeyPem.value.trim()) {
    errorText.value = "请粘贴或导入私钥 PEM 内容。";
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
        <h1 id="auth-prompt-title" class="modal-title">SSH 登录认证</h1>
        <p v-if="props.target" class="modal-subtitle target-sub">
          <span class="target-name">{{ props.target.title }}</span>
          <span class="sep" aria-hidden="true">·</span>
          <code>{{ props.target.username }}@{{ props.target.hostname }}:{{ props.target.port }}</code>
        </p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        title="取消"
        aria-label="取消并关闭"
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
        <legend>认证方式</legend>
        <div class="segmented segmented-block" role="radiogroup">
          <input
            id="ap-auth-pwd"
            v-model="authType"
            type="radio"
            name="ap_auth_type"
            value="password"
          />
          <label for="ap-auth-pwd"><Lock /> 密码</label>
          <input
            id="ap-auth-key"
            v-model="authType"
            type="radio"
            name="ap_auth_type"
            value="private_key"
          />
          <label for="ap-auth-key"><KeyRound /> 私钥</label>
          <input
            id="ap-auth-agent"
            v-model="authType"
            type="radio"
            name="ap_auth_type"
            value="agent"
          />
          <label for="ap-auth-agent"><Bot /> 本机 SSH Agent</label>
        </div>
      </fieldset>

      <div v-if="authType === 'password'" class="field">
        <label for="ap-password">登录密码 <span class="req" aria-hidden="true">*</span></label>
        <div class="input-group">
          <input
            id="ap-password"
            ref="passwordInputRef"
            v-model="password"
            name="password"
            :type="showPassword ? 'text' : 'password'"
            autocomplete="current-password"
            placeholder="输入服务器登录密码"
            autofocus
          />
          <button
            type="button"
            class="btn btn-icon"
            :title="showPassword ? '隐藏密码' : '显示密码'"
            aria-label="显示密码"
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
          将自动调用本机 SSH Agent（Windows OpenSSH Agent / Pageant，macOS &amp; Linux <code>SSH_AUTH_SOCK</code>）进行公钥签名。
        </span>
      </p>

      <template v-else>
        <div class="field">
          <div class="label-row">
            <label for="ap-pem">私钥 PEM <span class="req" aria-hidden="true">*</span></label>
            <button type="button" class="btn btn-ghost btn-sm import-btn" @click="handlePickKeyFile">
              <FileKey />
              从文件导入…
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
          <label for="ap-passphrase">私钥口令 <span class="opt">如私钥已加密</span></label>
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
          记住凭据并绑定到该主机
          <small>加密存于系统凭据管理器，下次一键连接</small>
        </label>
      </div>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorText }}</span>
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('cancel')">
          取消
        </button>
        <button type="submit" class="btn btn-primary">
          <LogIn />
          连接服务器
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
