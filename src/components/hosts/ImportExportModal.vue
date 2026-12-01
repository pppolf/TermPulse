<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import {
  ArrowDownUp,
  CircleAlert,
  CircleCheck,
  FileCode,
  FileDown,
  FileSearch,
  FileUp,
  FolderOpen,
  Import,
  Lock,
  Package,
  ShieldCheck,
  X,
} from "@lucide/vue";
import {
  exportEncryptedBundle,
  importEncryptedBundle,
  importSshConfigPreview,
  importSshHostsCommit,
} from "@/api/hosts";
import { formatIpcError } from "@/api/session";
import { useHostsStore } from "@/stores/hosts";
import type { ImportedSshHost } from "@/types/host";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
}>();

const hostsStore = useHostsStore();
const dialogRef = ref<HTMLDialogElement | null>(null);
const activeSection = ref<"ssh_config" | "bundle">("ssh_config");

// ~/.ssh/config import state
const customConfigPath = ref("");
const previewHosts = ref<ImportedSshHost[]>([]);
const selectedAliases = ref<Record<string, boolean>>({});
const importGroupName = ref("导入自 SSH Config");

// Encrypted bundle state
const bundlePassphrase = ref("");
const includeSecrets = ref(true);

const statusMsg = ref<string | null>(null);
const errorMsg = ref<string | null>(null);

watch(
  () => props.open,
  async (isOpen) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen) {
      statusMsg.value = null;
      errorMsg.value = null;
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

async function loadSshConfig() {
  statusMsg.value = null;
  errorMsg.value = null;
  try {
    const parsed = await importSshConfigPreview(customConfigPath.value || undefined);
    previewHosts.value = parsed;
    const map: Record<string, boolean> = {};
    for (const h of parsed) {
      map[h.alias] = true;
    }
    selectedAliases.value = map;
    statusMsg.value =
      parsed.length > 0
        ? `解析到 ${parsed.length} 台主机，可勾选后导入。`
        : "未在配置文件中发现具体主机项。";
  } catch (err) {
    errorMsg.value = formatIpcError(err);
  }
}

async function pickSshConfigFile() {
  const picked = await openDialog({ multiple: false, directory: false });
  if (typeof picked === "string") {
    customConfigPath.value = picked;
    await loadSshConfig();
  }
}

async function commitSshConfigImport() {
  errorMsg.value = null;
  statusMsg.value = null;
  const chosen = previewHosts.value.filter((h) => selectedAliases.value[h.alias]);
  if (chosen.length === 0) {
    errorMsg.value = "请至少勾选一台主机。";
    return;
  }
  try {
    const count = await importSshHostsCommit(chosen, importGroupName.value.trim() || undefined);
    await hostsStore.refreshAll();
    statusMsg.value = `成功导入 ${count} 台主机。`;
  } catch (err) {
    errorMsg.value = formatIpcError(err);
  }
}

async function handleExportBundle() {
  errorMsg.value = null;
  statusMsg.value = null;
  if (bundlePassphrase.value.length < 4) {
    errorMsg.value = "请设置至少 4 位加密口令用于保护配置包。";
    return;
  }
  try {
    const target = await saveDialog({
      defaultPath: "termpulse-backup.sshbundle.json",
      filters: [{ name: "TermPulse Encrypted Bundle", extensions: ["json"] }],
    });
    if (!target) {
      return;
    }
    await exportEncryptedBundle(target, bundlePassphrase.value, includeSecrets.value);
    statusMsg.value = `加密配置包已导出至：${target}`;
  } catch (err) {
    errorMsg.value = formatIpcError(err);
  }
}

async function handleImportBundle() {
  errorMsg.value = null;
  statusMsg.value = null;
  if (!bundlePassphrase.value) {
    errorMsg.value = "请先填写解密口令。";
    return;
  }
  try {
    const picked = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: "TermPulse Encrypted Bundle", extensions: ["json"] }],
    });
    if (typeof picked !== "string") {
      return;
    }
    const summary = await importEncryptedBundle(picked, bundlePassphrase.value);
    await hostsStore.refreshAll();
    statusMsg.value = `导入成功：${summary.groupsImported} 个分组、${summary.hostsImported} 台主机、${summary.credentialsImported} 条凭据、${summary.snippetsImported} 条收藏片段。`;
  } catch (err) {
    errorMsg.value = formatIpcError(err);
  }
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-lg"
    aria-labelledby="ie-title"
    @close="handleClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true">
        <ArrowDownUp />
      </div>
      <div class="modal-heading">
        <h1 id="ie-title" class="modal-title">配置导入与加密迁移</h1>
        <p class="modal-subtitle">从 SSH Config 批量导入主机，或通过加密配置包在设备间迁移</p>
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

    <div class="tabbar">
      <div class="segmented segmented-block" role="tablist" aria-label="导入导出模式">
        <button
          type="button"
          role="tab"
          :aria-selected="activeSection === 'ssh_config'"
          class="seg-tab"
          @click="activeSection = 'ssh_config'"
        >
          <FileCode aria-hidden="true" />
          导入 ~/.ssh/config
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="activeSection === 'bundle'"
          class="seg-tab"
          @click="activeSection = 'bundle'"
        >
          <Package aria-hidden="true" />
          加密配置包（跨端迁移）
        </button>
      </div>
    </div>

    <div class="modal-body">
      <section v-if="activeSection === 'ssh_config'" class="panel" role="tabpanel">
        <div class="field">
          <label for="ie-path">SSH 配置文件路径</label>
          <div class="input-group">
            <input
              id="ie-path"
              v-model="customConfigPath"
              class="mono"
              type="text"
              placeholder="默认 ~/.ssh/config"
              autocorrect="off"
              autocapitalize="none"
              spellcheck="false"
            />
            <button type="button" class="btn" @click="pickSshConfigFile">
              <FolderOpen aria-hidden="true" />
              选择文件
            </button>
            <button type="button" class="btn btn-primary" @click="loadSshConfig">
              <FileSearch aria-hidden="true" />
              解析预览
            </button>
          </div>
          <p class="field-hint">留空则读取默认 ~/.ssh/config，解析后可勾选需要导入的主机。</p>
        </div>

        <div v-if="previewHosts.length > 0" class="preview-box">
          <div class="field">
            <label for="ie-group">导入到分组</label>
            <input id="ie-group" v-model="importGroupName" type="text" />
          </div>

          <div class="preview-head">
            <h2 class="section-title">解析结果</h2>
            <span class="badge badge-pill num">{{ previewHosts.length }}</span>
          </div>
          <ul class="list preview-list">
            <li v-for="h in previewHosts" :key="h.alias">
              <input
                :id="`imp-${h.alias}`"
                v-model="selectedAliases[h.alias]"
                type="checkbox"
              />
              <label :for="`imp-${h.alias}`">
                <strong>{{ h.alias }}</strong>
                <span class="host-addr">{{ h.username }}@{{ h.hostname }}:{{ h.port }}</span>
                <span v-if="h.proxyJump" class="badge badge-accent">via {{ h.proxyJump }}</span>
              </label>
            </li>
          </ul>
          <div class="preview-actions">
            <button type="button" class="btn btn-primary" @click="commitSshConfigImport">
              <Import aria-hidden="true" />
              确认导入选中主机
            </button>
          </div>
        </div>
      </section>

      <section v-else class="panel" role="tabpanel">
        <p class="callout callout-info">
          <ShieldCheck aria-hidden="true" />
          <span>
            使用 Argon2id + AES-256-GCM 加密打包主机树、分组、收藏片段与（可选）凭据，便于在电脑或未来移动端之间安全迁移。
          </span>
        </p>

        <div class="field">
          <label for="bundle-pw">加密 / 解密口令 *</label>
          <div class="input-icon-wrap">
            <Lock aria-hidden="true" />
            <input
              id="bundle-pw"
              v-model="bundlePassphrase"
              type="password"
              autocomplete="new-password"
              placeholder="请输入用于保护配置包的口令"
            />
          </div>
          <p class="field-hint">导出时至少 4 位；导入时需填写导出时使用的同一口令。</p>
        </div>

        <div class="check-row">
          <input
            id="bundle-inc-secrets"
            v-model="includeSecrets"
            type="checkbox"
          />
          <label for="bundle-inc-secrets">
            导出时包含已保存的密码/私钥
            <small>凭据会经上述口令高强度加密后写入配置包</small>
          </label>
        </div>

        <div class="bundle-actions">
          <button type="button" class="btn btn-primary" @click="handleExportBundle">
            <FileUp aria-hidden="true" />
            导出加密配置包…
          </button>
          <button type="button" class="btn" @click="handleImportBundle">
            <FileDown aria-hidden="true" />
            导入加密配置包…
          </button>
        </div>
      </section>

      <p v-if="statusMsg" class="callout callout-success status-msg" role="status">
        <CircleCheck aria-hidden="true" />
        <span>{{ statusMsg }}</span>
      </p>
      <p v-if="errorMsg" class="callout callout-danger" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorMsg }}</span>
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('close')">
          关闭
        </button>
      </footer>
    </div>
  </dialog>
</template>

<style scoped>
.tabbar {
  flex: none;
  padding: 12px 20px 0;
}

.panel {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.preview-box {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 14px;
  border-top: 1px solid var(--border-subtle);
}

.preview-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 2px;
}

.num {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.preview-list {
  max-height: 240px;
  overflow-y: auto;
}

.preview-list > li {
  padding: 0;
}

.preview-list label {
  display: flex;
  flex: 1 1 auto;
  align-items: baseline;
  gap: 10px;
  min-width: 0;
  padding: 8px 12px 8px 0;
  cursor: pointer;
  font-size: var(--fs-md);
}

.preview-list input[type="checkbox"] {
  margin-inline-start: 12px;
}

.preview-list strong {
  font-weight: 600;
  color: var(--text-primary);
}

.host-addr {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  font-variant-numeric: tabular-nums;
}

.preview-actions,
.bundle-actions {
  display: flex;
  gap: 8px;
}

.preview-actions {
  justify-content: flex-end;
}

.status-msg span {
  word-break: break-all;
}

/* Phones: stack the path input above its buttons, let preview rows and
   action buttons wrap instead of overflowing the dialog. */
@media (max-width: 768px) {
  .tabbar {
    padding: 12px 16px 0;
  }

  .field .input-group {
    flex-wrap: wrap;
  }

  .field .input-group > input {
    flex: 1 1 100%;
    min-width: 0;
  }

  .field .input-group > .btn {
    flex: 1 1 0;
    min-width: 0;
  }

  .preview-list label {
    flex-wrap: wrap;
    align-items: center;
    row-gap: 2px;
  }

  .preview-list strong {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .host-addr {
    flex: 1 1 auto;
  }

  .preview-list .badge {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .preview-actions > .btn,
  .bundle-actions > .btn {
    flex: 1 1 auto;
  }

  .bundle-actions {
    flex-wrap: wrap;
  }
}
</style>
