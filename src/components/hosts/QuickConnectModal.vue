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
  SquareTerminal,
  X,
  Zap,
} from "@lucide/vue";
import { isTauriRuntime } from "@/api/health";
import { readLocalKeyFile } from "@/api/hosts";
import { formatIpcError, parsePort } from "@/api/session";
import { useHostsStore } from "@/stores/hosts";
import type { AuthType, ConnectRequest } from "@/types/session";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
  connect: [title: string, request: ConnectRequest];
}>();

const hostsStore = useHostsStore();
const dialogRef = ref<HTMLDialogElement | null>(null);
const hostname = ref("127.0.0.1");
const portText = ref("2221");
const username = ref("testuser");
const authType = ref<AuthType>("password");
const password = ref("testpass");
const showPassword = ref(false);
const privateKeyPem = ref("");
const passphrase = ref("");
const jumpHostId = ref("");
const saveToHosts = ref(false);
const errorText = ref<string | null>(null);

watch(
  () => props.open,
  async (isOpen) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen) {
      errorText.value = null;
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close("");
    }
  },
);

function handleClose() {
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  emit("close");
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

async function handleSubmit() {
  errorText.value = null;
  const host = hostname.value.trim();
  const user = username.value.trim();
  const port = parsePort(portText.value);
  if (!host || !user || port === null) {
    errorText.value = "请填写有效的主机地址、端口（1-65535）与用户名。";
    return;
  }
  if (authType.value === "private_key" && !privateKeyPem.value.trim()) {
    errorText.value = "请粘贴或导入私钥 PEM 内容。";
    return;
  }

  let savedHostId: string | undefined;
  let savedCredentialId: string | undefined;
  const title = `${host}:${port}`;

  if (saveToHosts.value && isTauriRuntime()) {
    try {
      const cred = await hostsStore.saveCredential({
        name: `${user}@${host}:${port}`,
        authType: authType.value,
        secretValue:
          authType.value === "password"
            ? password.value
            : authType.value === "private_key"
              ? privateKeyPem.value
              : null,
        passphrase:
          authType.value === "private_key" && passphrase.value
            ? passphrase.value
            : null,
      });
      savedCredentialId = cred.id;
      const createdHost = await hostsStore.saveHost({
        name: title,
        hostname: host,
        port,
        username: user,
        credentialId: cred.id,
        jumpHostId: jumpHostId.value || null,
        historyEnabled: hostsStore.settings.defaultHistoryEnabled,
      });
      savedHostId = createdHost.id;
    } catch (err) {
      errorText.value = `保存主机失败：${formatIpcError(err)}`;
      return;
    }
  }

  emit("connect", title, {
    hostId: savedHostId,
    credentialId: savedCredentialId,
    jumpHostId: jumpHostId.value || undefined,
    hostname: host,
    port,
    username: user,
    authType: authType.value,
    password:
      !savedCredentialId && authType.value === "password"
        ? password.value
        : undefined,
    privateKeyPem:
      !savedCredentialId && authType.value === "private_key"
        ? privateKeyPem.value
        : undefined,
    passphrase:
      !savedCredentialId && authType.value === "private_key" && passphrase.value
        ? passphrase.value
        : undefined,
  });
  emit("close");
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog"
    aria-labelledby="qc-title"
    @close="handleClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true"><Zap /></div>
      <div class="modal-heading">
        <h1 id="qc-title" class="modal-title">快速连接</h1>
        <p class="modal-subtitle">临时会话，默认不会保存到主机列表</p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        title="关闭"
        aria-label="关闭"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>

    <form class="modal-form" @submit.prevent="handleSubmit">
      <div class="grid-host">
        <div class="field">
          <label for="qc-host">主机地址 <span class="req" aria-hidden="true">*</span></label>
          <input
            id="qc-host"
            v-model="hostname"
            class="mono"
            name="hostname"
            type="text"
            required
            autofocus
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
          />
        </div>
        <div class="field">
          <label for="qc-port">端口 <span class="req" aria-hidden="true">*</span></label>
          <input
            id="qc-port"
            v-model="portText"
            class="mono num"
            name="port"
            type="text"
            inputmode="numeric"
            pattern="[0-9]{1,5}"
            required
          />
        </div>
        <div class="field">
          <label for="qc-user">用户名 <span class="req" aria-hidden="true">*</span></label>
          <input
            id="qc-user"
            v-model="username"
            class="mono"
            name="username"
            type="text"
            required
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
          />
        </div>
      </div>

      <fieldset class="auth-set">
        <legend>认证方式</legend>
        <div class="segmented segmented-block" role="radiogroup">
          <input id="qc-auth-pwd" v-model="authType" type="radio" name="qc_auth" value="password" />
          <label for="qc-auth-pwd"><Lock /> 密码</label>
          <input id="qc-auth-key" v-model="authType" type="radio" name="qc_auth" value="private_key" />
          <label for="qc-auth-key"><KeyRound /> 私钥</label>
          <input id="qc-auth-agent" v-model="authType" type="radio" name="qc_auth" value="agent" />
          <label for="qc-auth-agent"><Bot /> 本机 SSH Agent</label>
        </div>
      </fieldset>

      <div v-if="authType === 'password'" class="field">
        <label for="qc-pwd">密码</label>
        <div class="input-group">
          <input
            id="qc-pwd"
            v-model="password"
            name="password"
            :type="showPassword ? 'text' : 'password'"
            autocomplete="current-password"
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
        <span>自动使用本机 SSH Agent（OpenSSH Agent / Pageant / <code>SSH_AUTH_SOCK</code>）完成公钥认证。</span>
      </p>

      <template v-else>
        <div class="field">
          <div class="label-row">
            <label for="qc-pem">私钥 PEM <span class="req" aria-hidden="true">*</span></label>
            <button type="button" class="btn btn-ghost btn-sm import-btn" @click="handlePickKeyFile">
              <FileKey />
              从文件导入…
            </button>
          </div>
          <textarea
            id="qc-pem"
            v-model="privateKeyPem"
            class="mono"
            name="pem"
            rows="4"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
            placeholder="-----BEGIN OPENSSH PRIVATE KEY-----"
          />
        </div>
        <div class="field">
          <label for="qc-pass">私钥口令 <span class="opt">可选</span></label>
          <input id="qc-pass" v-model="passphrase" name="passphrase" type="password" />
        </div>
      </template>

      <div v-if="hostsStore.hosts.length > 0" class="field">
        <label for="qc-jump">跳板机 / ProxyJump <span class="opt">可选</span></label>
        <select id="qc-jump" v-model="jumpHostId" name="jump_host_id">
          <option value="">直连（不使用跳板机）</option>
          <option v-for="jh in hostsStore.hosts" :key="jh.id" :value="jh.id">
            {{ jh.name }} ({{ jh.username }}@{{ jh.hostname }}:{{ jh.port }})
          </option>
        </select>
      </div>

      <div class="check-row save-row">
        <input id="qc-save" v-model="saveToHosts" type="checkbox" name="save_to_hosts" />
        <label for="qc-save">
          同时保存到左侧主机列表
          <small>凭据将加密存入系统安全凭据库</small>
        </label>
      </div>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorText }}</span>
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('close')">
          取消
        </button>
        <button type="submit" class="btn btn-primary">
          <SquareTerminal />
          打开终端标签
        </button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.grid-host {
  display: grid;
  grid-template-columns: minmax(0, 2fr) 88px minmax(0, 1.2fr);
  gap: 12px;
}

.field > label {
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

.num {
  font-variant-numeric: tabular-nums;
}

.import-btn {
  color: var(--accent);
}

.callout code {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-primary);
}

.save-row {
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

/* Phones: host gets its own row, port + username share the second row */
@media (max-width: 480px) {
  .grid-host {
    grid-template-columns: 96px minmax(0, 1fr);
  }

  .grid-host > .field:first-child {
    grid-column: 1 / -1;
  }

  .field > label,
  .label-row > label {
    flex-wrap: wrap;
    row-gap: 2px;
    min-width: 0;
  }

  .label-row {
    flex-wrap: wrap;
  }

  .import-btn {
    flex: none;
  }
}
</style>
