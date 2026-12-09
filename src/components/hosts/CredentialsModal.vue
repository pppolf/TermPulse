<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  Bot,
  CircleAlert,
  CircleCheck,
  Eye,
  EyeOff,
  FileKey,
  Info,
  KeyRound,
  KeySquare,
  Lock,
  Plus,
  Trash2,
  Vault,
  X,
} from "@lucide/vue";
import { isTauriRuntime } from "@/api/health";
import { readLocalKeyFile } from "@/api/hosts";
import { useHostsStore } from "@/stores/hosts";
import { formatIpcError } from "@/api/session";
import { useI18n } from "@/i18n";
import type { CredentialAuthType } from "@/types/host";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
  openVault: [];
}>();

const { t } = useI18n();
const hostsStore = useHostsStore();
const dialogRef = ref<HTMLDialogElement | null>(null);

const name = ref("");
const authType = ref<CredentialAuthType>("password");
const secretValue = ref("");
const passphrase = ref("");
const showSecret = ref(false);
const message = ref<string | null>(null);
const errorText = ref<string | null>(null);

function authTypeLabel(authTypeVal: CredentialAuthType): string {
  switch (authTypeVal) {
    case "private_key":
      return t("auth.privateKey");
    case "agent":
      return t("auth.agent");
    case "keyboard_interactive":
      return t("auth.kbdInteractive");
    default:
      return t("auth.password");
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
    const content = await readLocalKeyFile(picked);
    secretValue.value = content;
    if (!name.value.trim()) {
      const parts = picked.replace(/\\/g, "/").split("/").filter(Boolean);
      name.value = parts[parts.length - 1] ?? "imported-key";
    }
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}

watch(
  () => props.open,
  async (isOpen) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen) {
      message.value = null;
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

async function handleCreate() {
  errorText.value = null;
  message.value = null;
  if (!name.value.trim()) {
    errorText.value = t("creds.nameRequired");
    return;
  }
  const needsSecret = authType.value === "password" || authType.value === "private_key";
  if (needsSecret && !secretValue.value.trim()) {
    errorText.value =
      authType.value === "private_key" ? t("auth.enterPrivateKey") : t("creds.passwordRequired");
    return;
  }

  try {
    await hostsStore.saveCredential({
      name: name.value.trim(),
      authType: authType.value,
      secretValue: needsSecret ? secretValue.value : null,
      passphrase:
        authType.value === "private_key" && passphrase.value
          ? passphrase.value
          : null,
    });
    name.value = "";
    secretValue.value = "";
    passphrase.value = "";
    message.value =
      authType.value === "agent"
        ? t("creds.savedAgentMsg")
        : authType.value === "keyboard_interactive"
          ? t("creds.savedKbdMsg")
          : t("creds.savedSecretMsg");
  } catch (err) {
    errorText.value = formatIpcError(err);
    const payload = err as { code?: string } | undefined;
    if (payload?.code === "VAULT_LOCKED") {
      emit("close");
      emit("openVault");
    }
  }
}

async function handleDelete(id: string) {
  await hostsStore.removeCredential(id);
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-lg"
    aria-labelledby="cred-modal-title"
    @close="handleClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true"><Vault /></div>
      <div class="modal-heading">
        <h1 id="cred-modal-title" class="modal-title">{{ t("creds.title") }}</h1>
        <p class="modal-subtitle">
          {{ t("creds.subtitle") }}
        </p>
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

    <div class="modal-body">
      <section class="cred-section" aria-labelledby="cred-list-title">
        <div class="section-head">
          <h2 id="cred-list-title" class="section-title">{{ t("creds.savedSection") }}</h2>
          <span v-if="hostsStore.credentials.length > 0" class="badge badge-pill count">
            {{ hostsStore.credentials.length }}
          </span>
        </div>

        <ul v-if="hostsStore.credentials.length > 0" class="list cred-list">
          <li v-for="cred in hostsStore.credentials" :key="cred.id" class="cred-item">
            <span class="cred-icon" aria-hidden="true">
              <KeyRound v-if="cred.authType === 'private_key'" />
              <Bot v-else-if="cred.authType === 'agent'" />
              <Lock v-else />
            </span>
            <div class="cred-info">
              <div class="cred-title-row">
                <strong class="cred-name">{{ cred.name }}</strong>
                <span class="badge">{{ authTypeLabel(cred.authType) }}</span>
                <span v-if="cred.hasPassphrase" class="badge badge-accent">{{ t("creds.hasPassphrase") }}</span>
              </div>
              <code v-if="cred.keyFingerprint" class="fp">{{ cred.keyFingerprint }}</code>
            </div>
            <button
              type="button"
              class="btn btn-danger-ghost btn-icon btn-sm"
              :title="t('creds.deleteTitle', { name: cred.name })"
              :aria-label="t('creds.deleteAria', { name: cred.name })"
              @click="handleDelete(cred.id)"
            >
              <Trash2 />
            </button>
          </li>
        </ul>
        <div v-else class="empty-state empty-note">
          <div class="empty-icon"><KeyRound /></div>
          <p>{{ t("creds.empty") }}</p>
        </div>
      </section>

      <form class="create-form" @submit.prevent="handleCreate">
        <h2 class="section-title">{{ t("creds.newSection") }}</h2>

        <div class="row">
          <div class="field">
            <label for="cred-name">{{ t("creds.nameLabel") }} <span class="req" aria-hidden="true">*</span></label>
            <input
              id="cred-name"
              v-model="name"
              name="cred_name"
              type="text"
              required
              :placeholder="t('creds.namePlaceholder')"
            />
          </div>

          <fieldset class="auth-set">
            <legend>{{ t("creds.typeLabel") }}</legend>
            <div class="segmented segmented-block" role="radiogroup">
              <input
                id="cred-type-pwd"
                v-model="authType"
                type="radio"
                name="cred_auth_type"
                value="password"
              />
              <label for="cred-type-pwd"><Lock /> {{ t("auth.password") }}</label>
              <input
                id="cred-type-key"
                v-model="authType"
                type="radio"
                name="cred_auth_type"
                value="private_key"
              />
              <label for="cred-type-key"><KeyRound /> {{ t("auth.privateKey") }}</label>
              <input
                id="cred-type-agent"
                v-model="authType"
                type="radio"
                name="cred_auth_type"
                value="agent"
              />
              <label for="cred-type-agent"><Bot /> {{ t("auth.agent") }}</label>
              <input
                id="cred-type-kbd"
                v-model="authType"
                type="radio"
                name="cred_auth_type"
                value="keyboard_interactive"
              />
              <label for="cred-type-kbd"><KeySquare /> {{ t("auth.kbdInteractive") }}</label>
            </div>
          </fieldset>
        </div>

        <div v-if="authType === 'password'" class="field">
          <label for="cred-pwd">{{ t("auth.password") }} <span class="req" aria-hidden="true">*</span></label>
          <div class="input-group">
            <input
              id="cred-pwd"
              v-model="secretValue"
              name="cred_pwd"
              :type="showSecret ? 'text' : 'password'"
              autocomplete="new-password"
              required
            />
            <button
              type="button"
              class="btn btn-icon"
              :title="showSecret ? t('common.hidePassword') : t('common.showPassword')"
              :aria-label="t('common.showPassword')"
              :aria-pressed="showSecret"
              @click="showSecret = !showSecret"
            >
              <EyeOff v-if="showSecret" />
              <Eye v-else />
            </button>
          </div>
        </div>

        <p v-else-if="authType === 'agent'" class="callout callout-info">
          <Info />
          <span>
            {{ t("creds.agentHelp") }}
          </span>
        </p>

        <p v-else-if="authType === 'keyboard_interactive'" class="callout callout-info">
          <Info />
          <span>
            {{ t("creds.kbdHelp") }}
          </span>
        </p>

        <template v-else>
          <div class="field">
            <div class="label-row">
              <label for="cred-pem">
                {{ t("authPrompt.keyPemLabel") }} <span class="req" aria-hidden="true">*</span>
                <span class="opt">Ed25519 / RSA / ECDSA / PPK</span>
              </label>
              <button
                type="button"
                class="btn btn-ghost btn-sm import-btn"
                @click="handlePickKeyFile"
              >
                <FileKey />
                {{ t("auth.importFromFile") }}
              </button>
            </div>
            <textarea
              id="cred-pem"
              v-model="secretValue"
              class="mono"
              name="cred_pem"
              rows="4"
              required
              autocorrect="off"
              autocapitalize="none"
              spellcheck="false"
              placeholder="-----BEGIN OPENSSH PRIVATE KEY-----"
            />
          </div>
          <div class="field">
            <label for="cred-passphrase">{{ t("creds.keyPassphraseLabel") }} <span class="opt">{{ t("auth.passphraseOptional") }}</span></label>
            <input
              id="cred-passphrase"
              v-model="passphrase"
              name="cred_passphrase"
              type="password"
              autocomplete="new-password"
            />
          </div>
        </template>

        <p v-if="message" class="callout callout-success" role="status">
          <CircleCheck aria-hidden="true" />
          <span>{{ message }}</span>
        </p>
        <p v-if="errorText" class="err-msg" role="alert">
          <CircleAlert aria-hidden="true" />
          <span>{{ errorText }}</span>
        </p>

        <footer class="actions">
          <button type="button" class="btn" @click="emit('close')">
            {{ t("common.close") }}
          </button>
          <button type="submit" class="btn btn-primary">
            <Plus />
            {{ t("creds.saveBtn") }}
          </button>
        </footer>
      </form>
    </div>
  </dialog>
</template>

<style scoped>
.modal-body {
  gap: 18px;
}

.cred-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.section-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.count {
  height: 16px;
  font-variant-numeric: tabular-nums;
}

.cred-list {
  max-height: 260px;
  overflow-y: auto;
}

.cred-item {
  min-height: 48px;
}

.cred-icon {
  display: grid;
  place-items: center;
  flex: none;
  width: 28px;
  height: 28px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-sm);
  background: var(--bg-elevated);
  color: var(--text-muted);
}

.cred-icon > svg {
  width: 14px;
  height: 14px;
}

.cred-info {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.cred-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.cred-name {
  overflow: hidden;
  font-size: var(--fs-md);
  font-weight: 500;
  color: var(--text-primary);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.fp {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-faint);
  word-break: break-all;
  user-select: all;
}

.empty-note {
  padding: 20px 16px;
  border: 1px dashed var(--border-color);
  border-radius: var(--radius-md);
}

.create-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding-top: 16px;
  border-top: 1px solid var(--border-subtle);
}

.row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.25fr);
  gap: 12px;
  align-items: start;
}

.field > label,
.label-row > label {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.auth-set .segmented > label {
  padding: 0 8px;
}

.req {
  color: var(--danger);
  font-weight: 600;
}

.opt {
  margin-left: 2px;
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

.err-msg > svg {
  flex: none;
  width: 14px;
  height: 14px;
  margin-top: 2px;
}

/* Footer bleeds to the dialog edges like the global .modal-form footer */
.modal-body {
  padding-bottom: 0;
}

.create-form > footer.actions {
  position: sticky;
  bottom: 0;
  z-index: 1;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  margin: 4px -20px 0;
  padding: 12px 20px;
  border-top: 1px solid var(--border-subtle);
  background: color-mix(in srgb, var(--bg-sunken) 55%, var(--bg-overlay));
}

/* Phones: match the intended phone body padding and keep the footer flush */
@media (max-width: 768px) {
  .modal-body {
    padding: 14px 16px 0;
  }

  .create-form > footer.actions {
    flex-wrap: wrap;
    margin: 4px -16px 0;
    padding: 10px 16px;
  }
}

@media (max-width: 480px) {
  /* Name and type stack instead of sharing a 302px row */
  .row {
    grid-template-columns: minmax(0, 1fr);
  }

  /* Four type options: 2 x 2 grid so labels are not squeezed to ~37px */
  .auth-set .segmented {
    flex-wrap: wrap;
  }

  .auth-set .segmented > label {
    flex: 1 1 calc(50% - 1px);
    padding: 4px 8px;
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

  .cred-name {
    white-space: normal;
    overflow-wrap: anywhere;
  }
}
</style>
