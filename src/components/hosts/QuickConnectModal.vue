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
import { useI18n } from "@/i18n";
import { useHostsStore } from "@/stores/hosts";
import type { AuthType, ConnectRequest } from "@/types/session";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
  connect: [title: string, request: ConnectRequest];
}>();

const { t } = useI18n();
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

async function handleSubmit() {
  errorText.value = null;
  const host = hostname.value.trim();
  const user = username.value.trim();
  const port = parsePort(portText.value);
  if (!host || !user || port === null) {
    errorText.value = t("qc.errInvalidHost");
    return;
  }
  if (authType.value === "private_key" && !privateKeyPem.value.trim()) {
    errorText.value = t("auth.enterPrivateKey");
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
      errorText.value = t("qc.errSaveHost", { message: formatIpcError(err) });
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
        <h1 id="qc-title" class="modal-title">{{ t("qc.title") }}</h1>
        <p class="modal-subtitle">{{ t("qc.subtitle") }}</p>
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

    <form class="modal-form" @submit.prevent="handleSubmit">
      <div class="grid-host">
        <div class="field">
          <label for="qc-host">{{ t("qc.hostLabel") }} <span class="req" aria-hidden="true">*</span></label>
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
          <label for="qc-port">{{ t("hostEditor.port") }} <span class="req" aria-hidden="true">*</span></label>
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
          <label for="qc-user">{{ t("hostEditor.username") }} <span class="req" aria-hidden="true">*</span></label>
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
        <legend>{{ t("authPrompt.method") }}</legend>
        <div class="segmented segmented-block" role="radiogroup">
          <input id="qc-auth-pwd" v-model="authType" type="radio" name="qc_auth" value="password" />
          <label for="qc-auth-pwd"><Lock /> {{ t("auth.password") }}</label>
          <input id="qc-auth-key" v-model="authType" type="radio" name="qc_auth" value="private_key" />
          <label for="qc-auth-key"><KeyRound /> {{ t("auth.privateKey") }}</label>
          <input id="qc-auth-agent" v-model="authType" type="radio" name="qc_auth" value="agent" />
          <label for="qc-auth-agent"><Bot /> {{ t("auth.localAgent") }}</label>
        </div>
      </fieldset>

      <div v-if="authType === 'password'" class="field">
        <label for="qc-pwd">{{ t("auth.password") }}</label>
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
        <span>{{ t("auth.agentHelp") }}</span>
      </p>

      <template v-else>
        <div class="field">
          <div class="label-row">
            <label for="qc-pem">{{ t("authPrompt.keyPemLabel") }} <span class="req" aria-hidden="true">*</span></label>
            <button type="button" class="btn btn-ghost btn-sm import-btn" @click="handlePickKeyFile">
              <FileKey />
              {{ t("auth.importFromFile") }}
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
          <label for="qc-pass">{{ t("authPrompt.passphraseLabel") }} <span class="opt">{{ t("common.optional") }}</span></label>
          <input id="qc-pass" v-model="passphrase" name="passphrase" type="password" />
        </div>
      </template>

      <div v-if="hostsStore.hosts.length > 0" class="field">
        <label for="qc-jump">{{ t("hostEditor.jumpHost") }} <span class="opt">{{ t("common.optional") }}</span></label>
        <select id="qc-jump" v-model="jumpHostId" name="jump_host_id">
          <option value="">{{ t("hostEditor.directNoJump") }}</option>
          <option v-for="jh in hostsStore.hosts" :key="jh.id" :value="jh.id">
            {{ jh.name }} ({{ jh.username }}@{{ jh.hostname }}:{{ jh.port }})
          </option>
        </select>
      </div>

      <div class="check-row save-row">
        <input id="qc-save" v-model="saveToHosts" type="checkbox" name="save_to_hosts" />
        <label for="qc-save">
          {{ t("qc.saveToHosts") }}
          <small>{{ t("qc.saveToHostsHint") }}</small>
        </label>
      </div>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorText }}</span>
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('close')">
          {{ t("common.cancel") }}
        </button>
        <button type="submit" class="btn btn-primary">
          <SquareTerminal />
          {{ t("qc.submit") }}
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
