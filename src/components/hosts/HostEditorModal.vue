<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  Bot,
  CircleAlert,
  CircleCheck,
  Eye,
  EyeOff,
  FileKey,
  Info,
  Keyboard,
  KeyRound,
  Lock,
  Pencil,
  Save,
  Server,
  Settings2,
  ShieldCheck,
  Vault,
  X,
} from "@lucide/vue";
import { isTauriRuntime } from "@/api/health";
import { readLocalKeyFile } from "@/api/hosts";
import { formatIpcError, parsePort } from "@/api/session";
import { useHostsStore } from "@/stores/hosts";
import type { CredentialAuthType, HostConfig } from "@/types/host";

type HostAuthMode = "password" | "private_key" | "agent" | "saved" | "ask";

const props = defineProps<{
  open: boolean;
  editingHost: HostConfig | null;
  defaultGroupId?: string | null;
}>();

const emit = defineEmits<{
  close: [];
  saved: [host: HostConfig];
  openCredentials: [];
}>();

const hostsStore = useHostsStore();
const dialogRef = ref<HTMLDialogElement | null>(null);

const name = ref("");
const groupId = ref<string>("");
const hostname = ref("");
const portText = ref("22");
const username = ref("root");

// Direct inline authentication fields + reusable credential vault mode
const authMode = ref<HostAuthMode>("password");
const inlinePassword = ref("");
const showPassword = ref(false);
const inlinePrivateKeyPem = ref("");
const inlinePassphrase = ref("");
const credentialId = ref<string>("");

const jumpHostId = ref<string>("");
const keepaliveSec = ref("30");
const historyEnabled = ref(false);
const tagsText = ref("");
const notes = ref("");
const errorText = ref<string | null>(null);

const availableJumpHosts = computed(() =>
  hostsStore.hosts.filter((h) => h.id !== props.editingHost?.id),
);

const existingBoundCred = computed(() =>
  props.editingHost?.credentialId
    ? hostsStore.findCredentialById(props.editingHost.credentialId) ?? null
    : null,
);

function credentialTypeLabel(authType: CredentialAuthType): string {
  switch (authType) {
    case "private_key":
      return "私钥";
    case "agent":
      return "SSH Agent";
    default:
      return "密码";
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
      errorText.value = null;
      inlinePassword.value = "";
      showPassword.value = false;
      inlinePrivateKeyPem.value = "";
      inlinePassphrase.value = "";

      if (props.editingHost) {
        name.value = props.editingHost.name;
        groupId.value = props.editingHost.groupId ?? "";
        hostname.value = props.editingHost.hostname;
        portText.value = String(props.editingHost.port);
        username.value = props.editingHost.username;
        credentialId.value = props.editingHost.credentialId ?? "";
        jumpHostId.value = props.editingHost.jumpHostId ?? "";
        keepaliveSec.value = String(props.editingHost.keepaliveSec);
        historyEnabled.value = props.editingHost.historyEnabled;
        tagsText.value = props.editingHost.tags.join(", ");
        notes.value = props.editingHost.notes;

        const bound = props.editingHost.credentialId
          ? hostsStore.findCredentialById(props.editingHost.credentialId)
          : undefined;
        if (!bound) {
          authMode.value = "password";
        } else {
          const shareCount = hostsStore.hosts.filter(
            (h) => h.credentialId === bound.id,
          ).length;
          if (shareCount > 1) {
            authMode.value = "saved";
          } else if (bound.authType === "private_key") {
            authMode.value = "private_key";
          } else if (bound.authType === "agent") {
            authMode.value = "agent";
          } else {
            authMode.value = "password";
          }
        }
      } else {
        name.value = "";
        groupId.value = props.defaultGroupId ?? "";
        hostname.value = "";
        portText.value = "22";
        username.value = "root";
        credentialId.value = "";
        authMode.value = "password";
        jumpHostId.value = "";
        keepaliveSec.value = "30";
        historyEnabled.value = hostsStore.settings.defaultHistoryEnabled;
        tagsText.value = "";
        notes.value = "";
      }
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close("");
    }
  },
);

function handleDialogClose() {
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
    inlinePrivateKeyPem.value = await readLocalKeyFile(picked);
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}

async function resolveCredentialIdForSave(
  hostName: string,
  hostUser: string,
  hostAddr: string,
): Promise<string | null> {
  const bound = existingBoundCred.value;
  const isSharedBound =
    bound !== null &&
    hostsStore.hosts.filter((h) => h.credentialId === bound.id).length > 1;
  const credLabel = `${hostName} (${hostUser}@${hostAddr})`;

  if (authMode.value === "ask") {
    return null;
  }

  if (authMode.value === "saved") {
    return credentialId.value || null;
  }

  if (authMode.value === "agent") {
    const existingAgent = hostsStore.credentials.find(
      (c) => c.authType === "agent",
    );
    if (existingAgent) {
      return existingAgent.id;
    }
    const created = await hostsStore.saveCredential({
      name: "本机 SSH Agent",
      authType: "agent",
      secretValue: null,
      passphrase: null,
    });
    return created.id;
  }

  if (authMode.value === "password") {
    if (inlinePassword.value.length > 0) {
      const updateId =
        bound && bound.authType === "password" && !isSharedBound
          ? bound.id
          : null;
      const savedCred = await hostsStore.saveCredential({
        id: updateId,
        name: updateId ? bound!.name : credLabel,
        authType: "password",
        secretValue: inlinePassword.value,
        passphrase: null,
      });
      return savedCred.id;
    }
    // Keep existing saved password if user left the box empty while editing
    if (bound && bound.authType === "password") {
      return bound.id;
    }
    // Left blank on a new/uncredentialed host -> prompt interactively on connect
    return null;
  }

  // authMode === "private_key"
  if (inlinePrivateKeyPem.value.trim().length > 0) {
    const updateId =
      bound && bound.authType === "private_key" && !isSharedBound
        ? bound.id
        : null;
    const savedCred = await hostsStore.saveCredential({
      id: updateId,
      name: updateId ? bound!.name : `${credLabel} 私钥`,
      authType: "private_key",
      secretValue: inlinePrivateKeyPem.value,
      passphrase: inlinePassphrase.value || null,
    });
    return savedCred.id;
  }
  if (bound && bound.authType === "private_key") {
    return bound.id;
  }
  throw new Error("请粘贴或从文件导入私钥 PEM，或切换为其他认证方式。");
}

async function handleSave() {
  errorText.value = null;
  const port = parsePort(portText.value);
  const cleanName = name.value.trim();
  const cleanHost = hostname.value.trim();
  const cleanUser = username.value.trim();

  if (!cleanName || !cleanHost || !cleanUser) {
    errorText.value = "名称、主机地址与用户名均为必填项。";
    return;
  }
  if (port === null) {
    errorText.value = "端口必须是 1 到 65535 之间的整数。";
    return;
  }
  const ka = Number.parseInt(keepaliveSec.value, 10);
  const tags = tagsText.value
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);

  try {
    const resolvedCredId = await resolveCredentialIdForSave(
      cleanName,
      cleanUser,
      cleanHost,
    );
    const saved = await hostsStore.saveHost({
      id: props.editingHost?.id ?? null,
      groupId: groupId.value || null,
      name: cleanName,
      hostname: cleanHost,
      port,
      username: cleanUser,
      credentialId: resolvedCredId,
      jumpHostId: jumpHostId.value || null,
      keepaliveSec: Number.isFinite(ka) && ka >= 0 ? ka : 30,
      historyEnabled: historyEnabled.value,
      tags,
      notes: notes.value,
    });
    inlinePassword.value = "";
    inlinePrivateKeyPem.value = "";
    inlinePassphrase.value = "";
    emit("saved", saved);
    emit("close");
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-lg"
    aria-labelledby="host-editor-title"
    @close="handleDialogClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true">
        <Pencil v-if="props.editingHost" />
        <Server v-else />
      </div>
      <div class="modal-heading">
        <h1 id="host-editor-title" class="modal-title">
          {{ props.editingHost ? "编辑主机配置" : "新建主机配置" }}
        </h1>
        <p class="modal-subtitle">
          <template v-if="props.editingHost">
            <span class="mono-inline">{{ props.editingHost.username }}@{{ props.editingHost.hostname }}:{{ props.editingHost.port }}</span>
          </template>
          <template v-else>保存常用服务器，之后可在左侧列表一键连接</template>
        </p>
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

    <form class="modal-form" @submit.prevent="handleSave">
      <section class="form-section" aria-labelledby="he-sec-basic">
        <h2 id="he-sec-basic" class="section-title">基本信息</h2>

        <div class="grid-two">
          <div class="field">
            <label for="he-name">显示名称 <span class="req" aria-hidden="true">*</span></label>
            <input
              id="he-name"
              v-model="name"
              name="name"
              type="text"
              required
              autofocus
              placeholder="例如 dev-01"
            />
          </div>

          <div class="field">
            <label for="he-group">所属分组</label>
            <select id="he-group" v-model="groupId" name="group_id">
              <option value="">未分组</option>
              <option v-for="g in hostsStore.groups" :key="g.id" :value="g.id">
                {{ g.name }}
              </option>
            </select>
          </div>
        </div>

        <div class="grid-host">
          <div class="field">
            <label for="he-hostname">主机地址 / IP <span class="req" aria-hidden="true">*</span></label>
            <input
              id="he-hostname"
              v-model="hostname"
              class="mono"
              name="hostname"
              type="text"
              required
              autocorrect="off"
              autocapitalize="none"
              spellcheck="false"
              placeholder="192.168.1.10"
            />
          </div>

          <div class="field">
            <label for="he-port">端口 <span class="req" aria-hidden="true">*</span></label>
            <input
              id="he-port"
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
            <label for="he-user">用户名 <span class="req" aria-hidden="true">*</span></label>
            <input
              id="he-user"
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
      </section>

      <!-- Inline authentication section -->
      <fieldset class="form-section auth-fieldset">
        <legend class="section-title">认证方式</legend>
        <div class="segmented segmented-block auth-segmented" role="radiogroup">
          <input
            id="he-auth-pwd"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="password"
          />
          <label for="he-auth-pwd"><Lock /> 密码</label>

          <input
            id="he-auth-key"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="private_key"
          />
          <label for="he-auth-key"><KeyRound /> 私钥</label>

          <input
            id="he-auth-agent"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="agent"
          />
          <label for="he-auth-agent"><Bot /> SSH Agent</label>

          <input
            id="he-auth-saved"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="saved"
          />
          <label for="he-auth-saved"><Vault /> 复用凭据库</label>

          <input
            id="he-auth-ask"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="ask"
          />
          <label for="he-auth-ask"><Keyboard /> 连接时输入</label>
        </div>
        <p class="field-hint secure-hint">
          <ShieldCheck aria-hidden="true" />
          密码 / 私钥加密存于系统安全存储，不写入 SQLite。
        </p>

        <div class="auth-panel">
          <div v-if="authMode === 'password'" class="field">
            <label for="he-password">
              登录密码
              <span
                v-if="existingBoundCred?.authType === 'password'"
                class="badge badge-success badge-pill"
              >
                <CircleCheck aria-hidden="true" />
                已保存密码
              </span>
            </label>
            <div class="input-group">
              <input
                id="he-password"
                v-model="inlinePassword"
                name="host_password"
                :type="showPassword ? 'text' : 'password'"
                autocomplete="new-password"
                :placeholder="
                  existingBoundCred?.authType === 'password'
                    ? '已安全保存，留空保持不变；输入新密码则更新'
                    : '输入 SSH 登录密码（留空则在连接时弹窗输入）'
                "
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

          <div v-else-if="authMode === 'private_key'" class="auth-body">
            <div class="field">
              <div class="label-row">
                <label for="he-pem">
                  私钥 PEM
                  <span
                    v-if="existingBoundCred?.authType === 'private_key'"
                    class="badge badge-success badge-pill"
                  >
                    <CircleCheck aria-hidden="true" />
                    已保存私钥
                  </span>
                </label>
                <button type="button" class="btn btn-ghost btn-sm import-btn" @click="handlePickKeyFile">
                  <FileKey />
                  从文件导入…
                </button>
              </div>
              <textarea
                id="he-pem"
                v-model="inlinePrivateKeyPem"
                class="mono"
                name="host_private_key"
                rows="3"
                autocorrect="off"
                autocapitalize="none"
                spellcheck="false"
                :placeholder="
                  existingBoundCred?.authType === 'private_key'
                    ? '已安全保存私钥，留空保持不变；粘贴或导入新文件将替换'
                    : '-----BEGIN OPENSSH PRIVATE KEY-----'
                "
              />
            </div>
            <div class="field">
              <label for="he-passphrase">私钥口令 <span class="opt">如私钥已加密，可选</span></label>
              <input
                id="he-passphrase"
                v-model="inlinePassphrase"
                name="host_key_passphrase"
                type="password"
                autocomplete="new-password"
              />
            </div>
          </div>

          <p v-else-if="authMode === 'agent'" class="callout callout-info">
            <Info />
            <span>
              连接时将自动调用本机 SSH Agent（Windows OpenSSH Agent / Pageant，macOS &amp; Linux <code>SSH_AUTH_SOCK</code>）认证，无需保存私钥。
            </span>
          </p>

          <div v-else-if="authMode === 'saved'" class="field">
            <label for="he-cred">选择凭据库中的共享凭据</label>
            <div class="input-group">
              <select id="he-cred" v-model="credentialId" name="credential_id">
                <option value="">未选择（连接时弹窗输入）</option>
                <option v-for="c in hostsStore.credentials" :key="c.id" :value="c.id">
                  {{ c.name }} ({{ credentialTypeLabel(c.authType) }})
                </option>
              </select>
              <button
                type="button"
                class="btn"
                @click="emit('openCredentials')"
              >
                <Settings2 />
                管理凭据
              </button>
            </div>
          </div>

          <p v-else class="callout callout-info">
            <Info />
            <span>不保存密码或私钥到本地；每次点击连接该主机时弹出认证窗口输入密码或私钥。</span>
          </p>
        </div>
      </fieldset>

      <section class="form-section" aria-labelledby="he-sec-adv">
        <h2 id="he-sec-adv" class="section-title">连接与其他</h2>

        <div class="grid-two">
          <div class="field">
            <label for="he-jump">跳板机 / ProxyJump <span class="opt">可选，支持多级链式跳转</span></label>
            <select id="he-jump" v-model="jumpHostId" name="jump_host_id">
              <option value="">直连（不使用跳板机）</option>
              <option v-for="jh in availableJumpHosts" :key="jh.id" :value="jh.id">
                {{ jh.name }} ({{ jh.username }}@{{ jh.hostname }}:{{ jh.port }})
              </option>
            </select>
          </div>

          <div class="field">
            <label for="he-ka">心跳间隔 <span class="opt">秒，0 为禁用</span></label>
            <input
              id="he-ka"
              v-model="keepaliveSec"
              class="mono num"
              name="keepalive_sec"
              type="text"
              inputmode="numeric"
            />
          </div>
        </div>

        <div class="grid-two">
          <div class="field">
            <label for="he-tags">标签 <span class="opt">逗号分隔</span></label>
            <input
              id="he-tags"
              v-model="tagsText"
              name="tags"
              type="text"
              placeholder="prod, web, docker"
            />
          </div>

          <div class="field">
            <label for="he-notes">备注</label>
            <input id="he-notes" v-model="notes" name="notes" type="text" placeholder="可选备注" />
          </div>
        </div>

        <div class="check-row history-row">
          <input
            id="he-history"
            v-model="historyEnabled"
            type="checkbox"
            name="history_enabled"
          />
          <label for="he-history">
            为此主机开启命令栏历史记录
            <small>仅记录命令栏填入项，自动过滤敏感词与空格开头命令</small>
          </label>
        </div>
      </section>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorText }}</span>
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('close')">
          取消
        </button>
        <button type="submit" class="btn btn-primary">
          <Save />
          保存主机
        </button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.modal-form {
  gap: 18px;
}

.form-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.form-section + .form-section {
  padding-top: 16px;
  border-top: 1px solid var(--border-subtle);
}

fieldset.form-section > legend.section-title {
  float: left;
  width: 100%;
  margin: 0;
  font-size: var(--fs-2xs);
  color: var(--text-faint);
}

.grid-two {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.grid-host {
  display: grid;
  grid-template-columns: minmax(0, 2fr) 88px minmax(0, 1.2fr);
  gap: 12px;
}

.field > label,
.label-row > label {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: var(--fs-sm);
  font-weight: 500;
  color: var(--text-secondary);
}

.req {
  margin-left: -2px;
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

.mono-inline {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}

.auth-segmented > label {
  min-width: 0;
  padding: 0 8px;
}

.secure-hint {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: -4px;
}

.secure-hint > svg {
  flex: none;
  width: 12px;
  height: 12px;
  color: var(--success);
}

.auth-panel {
  padding: 12px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
}

.auth-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.import-btn {
  color: var(--accent);
}

.callout code {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-primary);
}

.history-row {
  padding: 2px 0;
}

.err-msg > svg {
  flex: none;
  width: 14px;
  height: 14px;
  margin-top: 2px;
}
</style>
