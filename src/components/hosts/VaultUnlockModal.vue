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
import { useHostsStore } from "@/stores/hosts";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
  unlocked: [];
}>();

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
      return "创建加密保险库主密码";
    case "unlock":
      return "解锁加密凭据保险库";
    case "migrate_legacy":
      return "升级保险库主密码保护";
    case "change":
      return "管理本地加密保险库";
    default:
      return "安全凭据存储状态";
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
      errorText.value = "请输入保险库主密码。";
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
    if (newPassphrase.value.length < 6) {
      errorText.value = "主密码长度至少 6 位。";
      return;
    }
    if (newPassphrase.value !== confirmPassphrase.value) {
      errorText.value = "两次输入的主密码不一致。";
      return;
    }
    if (mode.value === "change" && !oldPassphrase.value) {
      errorText.value = "请输入当前主密码以验证身份。";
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
        successText.value = "保险库主密码已更新并重新加密。";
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
        <p class="modal-subtitle">Argon2id + AES-256-GCM 本地加密保险库</p>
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

    <div v-if="mode === 'keyring_ok'" class="modal-body">
      <p class="callout callout-success">
        <ShieldCheck aria-hidden="true" />
        <span>
          当前已直接使用操作系统原生安全存储（Windows Credential Manager / macOS Keychain / Linux Secret Service），无需额外设置本地保险库主密码。
        </span>
      </p>
      <footer class="actions">
        <button type="button" class="btn btn-primary" @click="emit('close')">知道了</button>
      </footer>
    </div>

    <form v-else class="modal-form" @submit.prevent="handleSubmit">
      <p v-if="mode === 'setup'" class="callout callout-info">
        <ShieldCheck aria-hidden="true" />
        <span>
          当前系统未检测到可用的桌面 Keyring 服务。请设置一个主密码用于保护本地加密保险库 <code>vault.enc</code>，所有保存的 SSH 密码与私钥将仅以密文落盘。
        </span>
      </p>
      <p v-else-if="mode === 'migrate_legacy'" class="callout callout-warn">
        <TriangleAlert aria-hidden="true" />
        <span>
          检测到旧版本创建的本地回退保险库 <code>vault.enc</code>。请立即设置一个自定义主密码以完成安全升级，原有凭据将自动迁移并重新加密。
        </span>
      </p>
      <p v-else-if="mode === 'unlock'" class="callout callout-info">
        <Lock aria-hidden="true" />
        <span>本地加密保险库当前已锁定，请输入主密码解锁后继续读取或保存凭据。</span>
      </p>
      <div v-else class="vault-unlocked-bar">
        <span class="badge badge-success badge-pill">
          <LockOpen :size="12" aria-hidden="true" />
          已解锁
        </span>
        <button type="button" class="btn btn-sm" @click="handleLockNow">
          <Lock :size="14" aria-hidden="true" />
          立即锁定保险库
        </button>
      </div>

      <div v-if="mode === 'unlock' || mode === 'change'" class="field">
        <label for="vault-old-pass">
          {{ mode === "unlock" ? "保险库主密码" : "当前主密码" }}
        </label>
        <div class="input-group">
          <input
            id="vault-old-pass"
            ref="primaryInputRef"
            v-model="oldPassphrase"
            :type="showPass ? 'text' : 'password'"
            autocomplete="current-password"
            placeholder="请输入主密码"
            autofocus
          />
          <button
            type="button"
            class="btn btn-icon"
            :title="showPass ? '隐藏密码' : '显示密码'"
            :aria-label="showPass ? '隐藏密码' : '显示密码'"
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
            {{ mode === "change" ? "新主密码（至少 6 位）" : "设置主密码（至少 6 位）" }}
          </label>
          <div class="input-group">
            <input
              id="vault-new-pass"
              :ref="mode !== 'change' ? (el) => { primaryInputRef = el as HTMLInputElement | null; } : undefined"
              v-model="newPassphrase"
              :type="showPass ? 'text' : 'password'"
              autocomplete="new-password"
              placeholder="输入强主密码"
            />
            <button
              v-if="mode !== 'change'"
              type="button"
              class="btn btn-icon"
              :title="showPass ? '隐藏密码' : '显示密码'"
              :aria-label="showPass ? '隐藏密码' : '显示密码'"
              :aria-pressed="showPass"
              @click="showPass = !showPass"
            >
              <EyeOff v-if="showPass" />
              <Eye v-else />
            </button>
          </div>
        </div>

        <div class="field">
          <label for="vault-confirm-pass">确认主密码</label>
          <input
            id="vault-confirm-pass"
            v-model="confirmPassphrase"
            :type="showPass ? 'text' : 'password'"
            autocomplete="new-password"
            placeholder="再次输入主密码"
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
        <button type="button" class="btn" :disabled="busy" @click="emit('close')">取消</button>
        <button type="submit" class="btn btn-primary" :disabled="busy">
          <LoaderCircle v-if="busy" :size="14" class="spin" aria-hidden="true" />
          {{
            mode === "unlock"
              ? "解锁保险库"
              : mode === "setup"
                ? "创建并解锁"
                : mode === "migrate_legacy"
                  ? "升级主密码"
                  : "修改主密码"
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
</style>
