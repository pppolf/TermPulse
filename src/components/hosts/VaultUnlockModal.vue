<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  CircleAlert,
  CircleCheck,
  Eye,
  EyeOff,
  LoaderCircle,
  Lock,
  LockOpen,
  ShieldCheck,
  TriangleAlert,
  X,
} from "@lucide/vue";
import {
  vaultChangePassphrase,
  vaultLock,
  vaultSetupPassphrase,
  vaultUnlock,
} from "@/api/hosts";
import { formatIpcError } from "@/api/session";
import { useI18n } from "@/i18n";
import { useHostsStore } from "@/stores/hosts";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
  unlocked: [];
}>();

const { t } = useI18n();
const hostsStore = useHostsStore();
const dialogRef = ref<HTMLDialogElement | null>(null);
const primaryInputRef = ref<HTMLInputElement | null>(null);

const oldPassphrase = ref("");
const newPassphrase = ref("");
const confirmPassphrase = ref("");
const showPass = ref(false);
const busy = ref(false);
const errorText = ref<string | null>(null);
const successText = ref<string | null>(null);

const status = computed(() => hostsStore.vault);

const passphraseStrength = computed(() => {
  const val = newPassphrase.value;
  if (!val) {
    return null;
  }
  let classes = 0;
  if (/[a-z]/.test(val)) classes += 1;
  if (/[A-Z]/.test(val)) classes += 1;
  if (/[0-9]/.test(val)) classes += 1;
  if (/[^A-Za-z0-9]/.test(val)) classes += 1;

  if (val.length < 10 || classes <= 1) {
    return { level: "weak" as const, label: t("vault.strengthWeak") };
  }
  if (val.length >= 14 && classes >= 3) {
    return { level: "strong" as const, label: t("vault.strengthStrong") };
  }
  return { level: "fair" as const, label: t("vault.strengthFair") };
});

type VaultMode = "keyring_ok" | "setup" | "unlock" | "migrate_legacy" | "change";

const mode = computed<VaultMode>(() => {
  const s = status.value;
  if (!s) {
    return "keyring_ok";
  }
  if (s.legacyKeyDetected) {
    return "migrate_legacy";
  }
  if (!s.usingFallback && s.osKeyringAvailable && !s.vaultExists) {
    return "keyring_ok";
  }
  if (!s.vaultExists) {
    return "setup";
  }
  if (!s.unlocked) {
    return "unlock";
  }
  return "change";
});

const modalTitle = computed(() => {
  switch (mode.value) {
    case "setup":
      return t("vault.titleSetup");
    case "unlock":
      return t("vault.titleUnlock");
    case "migrate_legacy":
      return t("vault.titleMigrate");
    case "change":
      return t("vault.titleManage");
    default:
      return t("vault.titleStatus");
  }
});

watch(
  () => props.open,
  async (isOpen) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen) {
      oldPassphrase.value = "";
      newPassphrase.value = "";
      confirmPassphrase.value = "";
      showPass.value = false;
      errorText.value = null;
      successText.value = null;
      await hostsStore.refreshVaultStatus();
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
      primaryInputRef.value?.focus();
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

async function handleSubmit() {
  errorText.value = null;
  successText.value = null;

  if (mode.value === "unlock") {
    if (!oldPassphrase.value) {
      errorText.value = t("vault.errEnterMaster");
      return;
    }
    busy.value = true;
    try {
      const next = await vaultUnlock(oldPassphrase.value);
      hostsStore.setVaultStatus(next);
      oldPassphrase.value = "";
      emit("unlocked");
      emit("close");
    } catch (err) {
      errorText.value = formatIpcError(err);
    } finally {
      busy.value = false;
    }
    return;
  }

  if (mode.value === "setup" || mode.value === "migrate_legacy" || mode.value === "change") {
    if (newPassphrase.value.length < 10) {
      errorText.value = t("vault.errMinLen");
      return;
    }
    if (newPassphrase.value !== confirmPassphrase.value) {
      errorText.value = t("vault.errMismatch");
      return;
    }
    if (mode.value === "change" && !oldPassphrase.value) {
      errorText.value = t("vault.errEnterCurrent");
      return;
    }

    busy.value = true;
    try {
      const next =
        mode.value === "setup"
          ? await vaultSetupPassphrase(newPassphrase.value)
          : await vaultChangePassphrase(
              mode.value === "migrate_legacy" ? null : oldPassphrase.value,
              newPassphrase.value,
            );
      hostsStore.setVaultStatus(next);
      oldPassphrase.value = "";
      newPassphrase.value = "";
      confirmPassphrase.value = "";
      if (mode.value === "setup" || mode.value === "migrate_legacy") {
        emit("unlocked");
        emit("close");
      } else {
        successText.value = t("vault.changedSuccess");
      }
    } catch (err) {
      errorText.value = formatIpcError(err);
    } finally {
      busy.value = false;
    }
  }
}

async function handleLockNow() {
  errorText.value = null;
  successText.value = null;
  const next = await vaultLock();
  hostsStore.setVaultStatus(next);
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-sm"
    aria-labelledby="vault-modal-title"
    @close="handleClose"
  >
    <header class="modal-header">
      <div
        class="modal-header-icon"
        :class="mode === 'migrate_legacy' ? 'is-warn' : 'is-accent'"
        aria-hidden="true"
      >
        <Lock v-if="mode === 'unlock'" />
        <ShieldCheck v-else />
      </div>
      <div class="modal-heading">
        <h1 id="vault-modal-title" class="modal-title">{{ modalTitle }}</h1>
        <p class="modal-subtitle">{{ t("vault.subtitle") }}</p>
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

    <div v-if="mode === 'keyring_ok'" class="modal-body">
      <p class="callout callout-success">
        <ShieldCheck aria-hidden="true" />
        <span>
          {{ t("vault.keyringOkInfo") }}
        </span>
      </p>
      <footer class="actions">
        <button type="button" class="btn btn-primary" @click="emit('close')">{{ t("vault.gotIt") }}</button>
      </footer>
    </div>

    <form v-else class="modal-form" @submit.prevent="handleSubmit">
      <p v-if="mode === 'setup'" class="callout callout-info">
        <ShieldCheck aria-hidden="true" />
        <span>
          {{ t("vault.setupInfoPrefix") }} <code>vault.enc</code> {{ t("vault.setupInfoSuffix") }}
        </span>
      </p>
      <p v-else-if="mode === 'migrate_legacy'" class="callout callout-warn">
        <TriangleAlert aria-hidden="true" />
        <span>
          {{ t("vault.migrateInfoPrefix") }} <code>vault.enc</code> {{ t("vault.migrateInfoSuffix") }}
        </span>
      </p>
      <p v-else-if="mode === 'unlock'" class="callout callout-info">
        <Lock aria-hidden="true" />
        <span>{{ t("vault.unlockInfo") }}</span>
      </p>
      <div v-else class="vault-unlocked-bar">
        <span class="badge badge-success badge-pill">
          <LockOpen :size="12" aria-hidden="true" />
          {{ t("vault.unlockedBadge") }}
        </span>
        <button type="button" class="btn btn-sm" @click="handleLockNow">
          <Lock :size="14" aria-hidden="true" />
          {{ t("vault.lockNow") }}
        </button>
      </div>

      <div v-if="mode === 'unlock' || mode === 'change'" class="field">
        <label for="vault-old-pass">
          {{ mode === "unlock" ? t("vault.masterPassLabel") : t("vault.currentPassLabel") }}
        </label>
        <div class="input-group">
          <input
            id="vault-old-pass"
            ref="primaryInputRef"
            v-model="oldPassphrase"
            :type="showPass ? 'text' : 'password'"
            autocomplete="current-password"
            :placeholder="t('vault.enterPassPlaceholder')"
            autofocus
          />
          <button
            type="button"
            class="btn btn-icon"
            :title="showPass ? t('common.hidePassword') : t('common.showPassword')"
            :aria-label="showPass ? t('common.hidePassword') : t('common.showPassword')"
            :aria-pressed="showPass"
            @click="showPass = !showPass"
          >
            <EyeOff v-if="showPass" />
            <Eye v-else />
          </button>
        </div>
      </div>

      <template v-if="mode === 'setup' || mode === 'migrate_legacy' || mode === 'change'">
        <div class="field">
          <label for="vault-new-pass">
            {{ mode === "change" ? t("vault.newPassChangeLabel") : t("vault.newPassSetLabel") }}
          </label>
          <div class="input-group">
            <input
              id="vault-new-pass"
              :ref="mode !== 'change' ? (el) => { primaryInputRef = el as HTMLInputElement | null; } : undefined"
              v-model="newPassphrase"
              :type="showPass ? 'text' : 'password'"
              autocomplete="new-password"
              :placeholder="t('vault.strongPassPlaceholder')"
            />
            <button
              v-if="mode !== 'change'"
              type="button"
              class="btn btn-icon"
              :title="showPass ? t('common.hidePassword') : t('common.showPassword')"
              :aria-label="showPass ? t('common.hidePassword') : t('common.showPassword')"
              :aria-pressed="showPass"
              @click="showPass = !showPass"
            >
              <EyeOff v-if="showPass" />
              <Eye v-else />
            </button>
          </div>
          <div v-if="passphraseStrength" class="pass-strength" :class="`is-${passphraseStrength.level}`">
            <span class="pass-strength-bar" aria-hidden="true" />
            <span class="pass-strength-text">{{ passphraseStrength.label }}</span>
          </div>
        </div>

        <div class="field">
          <label for="vault-confirm-pass">{{ t("vault.confirmPassLabel") }}</label>
          <input
            id="vault-confirm-pass"
            v-model="confirmPassphrase"
            :type="showPass ? 'text' : 'password'"
            autocomplete="new-password"
            :placeholder="t('vault.confirmPassPlaceholder')"
          />
        </div>
      </template>

      <p v-if="successText" class="callout callout-success" role="status">
        <CircleCheck aria-hidden="true" />
        <span>{{ successText }}</span>
      </p>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert :size="14" aria-hidden="true" />
        {{ errorText }}
      </p>

      <footer class="actions">
        <button type="button" class="btn" :disabled="busy" @click="emit('close')">{{ t("common.cancel") }}</button>
        <button type="submit" class="btn btn-primary" :disabled="busy">
          <LoaderCircle v-if="busy" :size="14" class="spin" aria-hidden="true" />
          {{
            mode === "unlock"
              ? t("vault.submitUnlock")
              : mode === "setup"
                ? t("vault.submitSetup")
                : mode === "migrate_legacy"
                  ? t("vault.submitMigrate")
                  : t("vault.submitChange")
          }}
        </button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.vault-unlocked-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.pass-strength {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 6px;
  font-size: 12px;
}

.pass-strength-bar {
  flex: 1;
  height: 4px;
  border-radius: 999px;
  background: var(--border-subtle, rgba(128, 128, 128, 0.25));
  position: relative;
  overflow: hidden;
}

.pass-strength-bar::after {
  content: "";
  position: absolute;
  inset: 0 auto 0 0;
  border-radius: inherit;
  transition: width 160ms ease;
}

.pass-strength.is-weak .pass-strength-bar::after {
  width: 33%;
  background: var(--danger, #e5484d);
}

.pass-strength.is-weak .pass-strength-text {
  color: var(--danger, #e5484d);
}

.pass-strength.is-fair .pass-strength-bar::after {
  width: 66%;
  background: var(--warn, #e5a000);
}

.pass-strength.is-fair .pass-strength-text {
  color: var(--warn, #e5a000);
}

.pass-strength.is-strong .pass-strength-bar::after {
  width: 100%;
  background: var(--success, #30a46c);
}

.pass-strength.is-strong .pass-strength-text {
  color: var(--success, #30a46c);
}
</style>
