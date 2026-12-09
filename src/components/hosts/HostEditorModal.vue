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
  Globe,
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
import { parseProxyConfig } from "@/api/forwards";
import { readLocalKeyFile } from "@/api/hosts";
import { formatIpcError, parsePort } from "@/api/session";
import { useI18n } from "@/i18n";
import { useHostsStore } from "@/stores/hosts";
import type {
  CredentialAuthType,
  HostConfig,
  HostEnvColor,
  ProxyKind,
} from "@/types/host";

type HostAuthMode = "password" | "private_key" | "agent" | "saved" | "ask";
type HostProxyMode = "direct" | ProxyKind;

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

const { t } = useI18n();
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
const proxyMode = ref<HostProxyMode>("direct");
const proxyHost = ref("");
const proxyPortText = ref("1080");
const proxyUsername = ref("");
const proxyPassword = ref("");
const showProxyPassword = ref(false);
const existingProxyHasPassword = ref(false);
const clearProxyPassword = ref(false);
const keepaliveSec = ref("30");
const historyEnabled = ref(false);
const startupCommand = ref("");
const envColor = ref<HostEnvColor>("");
const autoReconnect = ref(false);
const tagsText = ref("");
const notes = ref("");
const errorText = ref<string | null>(null);
let hydratingModal = false;

watch(proxyMode, (next, prev) => {
  if (hydratingModal || !props.open || next === "direct") {
    return;
  }
  if (prev === "direct" && !proxyHost.value.trim()) {
    proxyHost.value = "127.0.0.1";
  }
  if (next === "socks5" && (!proxyPortText.value.trim() || proxyPortText.value === "8080")) {
    proxyPortText.value = "1080";
  } else if (next === "http" && (!proxyPortText.value.trim() || proxyPortText.value === "1080")) {
    proxyPortText.value = "8080";
  }
});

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
      return t("auth.privateKey");
    case "agent":
      return t("auth.agent");
    case "keyboard_interactive":
      return t("auth.kbdInteractive");
    default:
      return t("auth.password");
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
      hydratingModal = true;
      errorText.value = null;
      inlinePassword.value = "";
      showPassword.value = false;
      inlinePrivateKeyPem.value = "";
      inlinePassphrase.value = "";
      proxyPassword.value = "";
      showProxyPassword.value = false;
      clearProxyPassword.value = false;

      if (props.editingHost) {
        name.value = props.editingHost.name;
        groupId.value = props.editingHost.groupId ?? "";
        hostname.value = props.editingHost.hostname;
        portText.value = String(props.editingHost.port);
        username.value = props.editingHost.username;
        credentialId.value = props.editingHost.credentialId ?? "";
        jumpHostId.value = props.editingHost.jumpHostId ?? "";
        const parsedProxy = parseProxyConfig(props.editingHost.proxyJson);
        if (parsedProxy) {
          proxyMode.value = parsedProxy.kind;
          proxyHost.value = parsedProxy.host;
          proxyPortText.value = String(parsedProxy.port);
          proxyUsername.value = parsedProxy.username ?? "";
          existingProxyHasPassword.value = Boolean(parsedProxy.hasPassword);
        } else {
          proxyMode.value = "direct";
          proxyHost.value = "";
          proxyPortText.value = "1080";
          proxyUsername.value = "";
          existingProxyHasPassword.value = false;
        }
        keepaliveSec.value = String(props.editingHost.keepaliveSec);
        historyEnabled.value = props.editingHost.historyEnabled;
        startupCommand.value = props.editingHost.startupCommand ?? "";
        envColor.value = props.editingHost.envColor ?? "";
        autoReconnect.value = Boolean(props.editingHost.autoReconnect);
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
        proxyMode.value = "direct";
        proxyHost.value = "";
        proxyPortText.value = "1080";
        proxyUsername.value = "";
        existingProxyHasPassword.value = false;
        keepaliveSec.value = "30";
        historyEnabled.value = hostsStore.settings.defaultHistoryEnabled;
        startupCommand.value = "";
        envColor.value = "";
        autoReconnect.value = false;
        tagsText.value = "";
        notes.value = "";
      }
      await nextTick();
      hydratingModal = false;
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
      name: t("auth.localAgent"),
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
      name: updateId ? bound!.name : t("hostEditor.keySuffix", { label: credLabel }),
      authType: "private_key",
      secretValue: inlinePrivateKeyPem.value,
      passphrase: inlinePassphrase.value || null,
    });
    return savedCred.id;
  }
  if (bound && bound.authType === "private_key") {
    return bound.id;
  }
  throw new Error(t("hostEditor.errNeedKey"));
}

async function handleSave() {
  errorText.value = null;
  const port = parsePort(portText.value);
  const cleanName = name.value.trim();
  const cleanHost = hostname.value.trim();
  const cleanUser = username.value.trim();

  if (!cleanName || !cleanHost || !cleanUser) {
    errorText.value = t("hostEditor.errRequiredFields");
    return;
  }
  if (port === null) {
    errorText.value = t("hostEditor.errInvalidPort");
    return;
  }
  const ka = Number.parseInt(keepaliveSec.value, 10);
  const tags = tagsText.value
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);

  let proxyJson: string | null = null;
  if (proxyMode.value !== "direct") {
    const cleanProxyHost = proxyHost.value.trim();
    const proxyPort = parsePort(proxyPortText.value);
    if (!cleanProxyHost) {
      errorText.value = t("hostEditor.errProxyHostRequired");
      return;
    }
    if (proxyPort === null) {
      errorText.value = t("hostEditor.errProxyPortInvalid");
      return;
    }
    proxyJson = JSON.stringify({
      kind: proxyMode.value,
      host: cleanProxyHost,
      port: proxyPort,
      username: proxyUsername.value.trim() || null,
      hasPassword: false,
    });
  }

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
      proxyJson,
      proxyPassword:
        proxyMode.value !== "direct" && proxyPassword.value.length > 0
          ? proxyPassword.value
          : null,
      clearProxyPassword: proxyMode.value !== "direct" ? clearProxyPassword.value : false,
      keepaliveSec: Number.isFinite(ka) && ka >= 0 ? ka : 30,
      historyEnabled: historyEnabled.value,
      startupCommand: startupCommand.value.trim(),
      envColor: envColor.value,
      autoReconnect: autoReconnect.value,
      tags,
      notes: notes.value,
    });
    inlinePassword.value = "";
    inlinePrivateKeyPem.value = "";
    inlinePassphrase.value = "";
    proxyPassword.value = "";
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
          {{ props.editingHost ? t("hostEditor.editTitle") : t("hostEditor.newTitle") }}
        </h1>
        <p class="modal-subtitle">
          <template v-if="props.editingHost">
            <span class="mono-inline">{{ props.editingHost.username }}@{{ props.editingHost.hostname }}:{{ props.editingHost.port }}</span>
          </template>
          <template v-else>{{ t("hostEditor.newSubtitle") }}</template>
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

    <form class="modal-form" @submit.prevent="handleSave">
      <section class="form-section" aria-labelledby="he-sec-basic">
        <h2 id="he-sec-basic" class="section-title">{{ t("hostEditor.secBasic") }}</h2>

        <div class="grid-two">
          <div class="field">
            <label for="he-name">{{ t("hostEditor.displayName") }} <span class="req" aria-hidden="true">*</span></label>
            <input
              id="he-name"
              v-model="name"
              name="name"
              type="text"
              required
              autofocus
              :placeholder="t('hostEditor.displayNamePlaceholder')"
            />
          </div>

          <div class="field">
            <label for="he-group">{{ t("hostEditor.group") }}</label>
            <select id="he-group" v-model="groupId" name="group_id">
              <option value="">{{ t("sidebar.ungrouped") }}</option>
              <option v-for="g in hostsStore.groups" :key="g.id" :value="g.id">
                {{ g.name }}
              </option>
            </select>
          </div>
        </div>

        <div class="grid-host">
          <div class="field">
            <label for="he-hostname">{{ t("hostEditor.hostname") }} <span class="req" aria-hidden="true">*</span></label>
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
            <label for="he-port">{{ t("hostEditor.port") }} <span class="req" aria-hidden="true">*</span></label>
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
            <label for="he-user">{{ t("hostEditor.username") }} <span class="req" aria-hidden="true">*</span></label>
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
        <legend class="section-title">{{ t("hostEditor.secAuth") }}</legend>
        <div class="segmented segmented-block auth-segmented" role="radiogroup">
          <input
            id="he-auth-pwd"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="password"
          />
          <label for="he-auth-pwd"><Lock /> {{ t("auth.password") }}</label>

          <input
            id="he-auth-key"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="private_key"
          />
          <label for="he-auth-key"><KeyRound /> {{ t("auth.privateKey") }}</label>

          <input
            id="he-auth-agent"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="agent"
          />
          <label for="he-auth-agent"><Bot /> {{ t("auth.agent") }}</label>

          <input
            id="he-auth-saved"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="saved"
          />
          <label for="he-auth-saved"><Vault /> {{ t("hostEditor.modeSaved") }}</label>

          <input
            id="he-auth-ask"
            v-model="authMode"
            type="radio"
            name="host_auth_mode"
            value="ask"
          />
          <label for="he-auth-ask"><Keyboard /> {{ t("hostEditor.modeAsk") }}</label>
        </div>
        <p class="field-hint secure-hint">
          <ShieldCheck aria-hidden="true" />
          {{ t("hostEditor.secureHint") }}
        </p>

        <div class="auth-panel">
          <div v-if="authMode === 'password'" class="field">
            <label for="he-password">
              {{ t("authPrompt.passwordLabel") }}
              <span
                v-if="existingBoundCred?.authType === 'password'"
                class="badge badge-success badge-pill"
              >
                <CircleCheck aria-hidden="true" />
                {{ t("hostEditor.passwordSavedBadge") }}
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
                    ? t('hostEditor.passwordSavedPlaceholder')
                    : t('hostEditor.passwordNewPlaceholder')
                "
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

          <div v-else-if="authMode === 'private_key'" class="auth-body">
            <div class="field">
              <div class="label-row">
                <label for="he-pem">
                  {{ t("authPrompt.keyPemLabel") }}
                  <span
                    v-if="existingBoundCred?.authType === 'private_key'"
                    class="badge badge-success badge-pill"
                  >
                    <CircleCheck aria-hidden="true" />
                    {{ t("hostEditor.keySavedBadge") }}
                  </span>
                </label>
                <button type="button" class="btn btn-ghost btn-sm import-btn" @click="handlePickKeyFile">
                  <FileKey />
                  {{ t("auth.importFromFile") }}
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
                    ? t('hostEditor.keySavedPlaceholder')
                    : '-----BEGIN OPENSSH PRIVATE KEY-----'
                "
              />
            </div>
            <div class="field">
              <label for="he-passphrase">{{ t("authPrompt.passphraseLabel") }} <span class="opt">{{ t("hostEditor.keyPassphraseOptional") }}</span></label>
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
              {{ t("auth.agentHelp") }}
            </span>
          </p>

          <div v-else-if="authMode === 'saved'" class="field">
            <label for="he-cred">{{ t("hostEditor.selectSavedCred") }}</label>
            <div class="input-group">
              <select id="he-cred" v-model="credentialId" name="credential_id">
                <option value="">{{ t("hostEditor.noCredSelected") }}</option>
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
                {{ t("hostEditor.manageCreds") }}
              </button>
            </div>
          </div>

          <p v-else class="callout callout-info">
            <Info />
            <span>{{ t("hostEditor.askHelp") }}</span>
          </p>
        </div>
      </fieldset>

      <section class="form-section" aria-labelledby="he-sec-adv">
        <h2 id="he-sec-adv" class="section-title">{{ t("hostEditor.secConnection") }}</h2>

        <div class="grid-two">
          <div class="field">
            <label for="he-jump">{{ t("hostEditor.jumpHost") }} <span class="opt">{{ t("hostEditor.jumpHostHint") }}</span></label>
            <select id="he-jump" v-model="jumpHostId" name="jump_host_id">
              <option value="">{{ t("hostEditor.directNoJump") }}</option>
              <option v-for="jh in availableJumpHosts" :key="jh.id" :value="jh.id">
                {{ jh.name }} ({{ jh.username }}@{{ jh.hostname }}:{{ jh.port }})
              </option>
            </select>
          </div>

          <div class="field">
            <label for="he-ka">{{ t("hostEditor.keepalive") }} <span class="opt">{{ t("hostEditor.keepaliveHint") }}</span></label>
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

        <fieldset class="proxy-fieldset">
          <legend class="proxy-legend">
            <Globe aria-hidden="true" />
            {{ t("hostEditor.proxyLegend") }} <span class="opt">{{ t("hostEditor.proxyLegendHint") }}</span>
          </legend>
          <div class="segmented segmented-block proxy-segmented" role="radiogroup">
            <input
              id="he-proxy-direct"
              v-model="proxyMode"
              type="radio"
              name="host_proxy_mode"
              value="direct"
            />
            <label for="he-proxy-direct">{{ t("hostEditor.proxyDirect") }}</label>

            <input
              id="he-proxy-socks5"
              v-model="proxyMode"
              type="radio"
              name="host_proxy_mode"
              value="socks5"
            />
            <label for="he-proxy-socks5">{{ t("hostEditor.proxySocks5") }}</label>

            <input
              id="he-proxy-http"
              v-model="proxyMode"
              type="radio"
              name="host_proxy_mode"
              value="http"
            />
            <label for="he-proxy-http">{{ t("hostEditor.proxyHttp") }}</label>
          </div>

          <div v-if="proxyMode !== 'direct'" class="auth-panel proxy-panel">
            <div class="grid-proxy-addr">
              <div class="field">
                <label for="he-proxy-host">
                  {{ t("hostEditor.proxyHost") }} <span class="req" aria-hidden="true">*</span>
                </label>
                <input
                  id="he-proxy-host"
                  v-model="proxyHost"
                  class="mono"
                  name="proxy_host"
                  type="text"
                  autocorrect="off"
                  autocapitalize="none"
                  spellcheck="false"
                  placeholder="127.0.0.1"
                />
              </div>

              <div class="field">
                <label for="he-proxy-port">
                  {{ t("hostEditor.proxyPort") }} <span class="req" aria-hidden="true">*</span>
                </label>
                <input
                  id="he-proxy-port"
                  v-model="proxyPortText"
                  class="mono num"
                  name="proxy_port"
                  type="text"
                  inputmode="numeric"
                  pattern="[0-9]{1,5}"
                  :placeholder="proxyMode === 'socks5' ? '1080' : '8080'"
                />
              </div>
            </div>

            <div class="grid-two">
              <div class="field">
                <label for="he-proxy-user">{{ t("hostEditor.proxyUser") }} <span class="opt">{{ t("common.optional") }}</span></label>
                <input
                  id="he-proxy-user"
                  v-model="proxyUsername"
                  class="mono"
                  name="proxy_username"
                  type="text"
                  autocorrect="off"
                  autocapitalize="none"
                  spellcheck="false"
                  :placeholder="t('hostEditor.proxyUserPlaceholder')"
                />
              </div>

              <div class="field">
                <div class="label-row">
                  <label for="he-proxy-pass">
                    {{ t("hostEditor.proxyPass") }}
                    <span
                      v-if="existingProxyHasPassword && !clearProxyPassword"
                      class="badge badge-success badge-pill"
                    >
                      <CircleCheck aria-hidden="true" />
                      {{ t("hostEditor.proxyPassSaved") }}
                    </span>
                  </label>
                  <button
                    v-if="existingProxyHasPassword && !clearProxyPassword"
                    type="button"
                    class="btn btn-ghost btn-sm clear-proxy-pwd-btn"
                    @click="clearProxyPassword = true; proxyPassword = ''"
                  >
                    {{ t("hostEditor.proxyPassClear") }}
                  </button>
                </div>
                <div class="input-group">
                  <input
                    id="he-proxy-pass"
                    v-model="proxyPassword"
                    name="proxy_password"
                    :type="showProxyPassword ? 'text' : 'password'"
                    autocomplete="new-password"
                    :placeholder="
                      existingProxyHasPassword && !clearProxyPassword
                        ? t('hostEditor.proxyPassSavedPlaceholder')
                        : t('hostEditor.proxyPassNewPlaceholder')
                    "
                    @input="clearProxyPassword = false"
                  />
                  <button
                    type="button"
                    class="btn btn-icon"
                    :title="showProxyPassword ? t('hostEditor.proxyPassHide') : t('hostEditor.proxyPassShow')"
                    :aria-label="t('hostEditor.proxyPassShow')"
                    :aria-pressed="showProxyPassword"
                    @click="showProxyPassword = !showProxyPassword"
                  >
                    <EyeOff v-if="showProxyPassword" />
                    <Eye v-else />
                  </button>
                </div>
              </div>
            </div>

            <p v-if="jumpHostId" class="callout callout-info proxy-jump-note">
              <Info />
              <span>
                {{ t("hostEditor.proxyJumpNote") }}
              </span>
            </p>
          </div>
        </fieldset>

        <fieldset class="proxy-fieldset">
          <legend class="proxy-legend">
            {{ t("hostEditor.envLegend") }} <span class="opt">{{ t("hostEditor.envLegendHint") }}</span>
          </legend>
          <div class="segmented segmented-block env-segmented" role="radiogroup">
            <input
              id="he-env-none"
              v-model="envColor"
              type="radio"
              name="host_env_color"
              value=""
            />
            <label for="he-env-none">{{ t("hostEditor.envNone") }}</label>

            <input
              id="he-env-prod"
              v-model="envColor"
              type="radio"
              name="host_env_color"
              value="prod"
            />
            <label for="he-env-prod">
              <span class="env-dot is-prod" aria-hidden="true" />
              {{ t("hostEditor.envProd") }}
            </label>

            <input
              id="he-env-staging"
              v-model="envColor"
              type="radio"
              name="host_env_color"
              value="staging"
            />
            <label for="he-env-staging">
              <span class="env-dot is-staging" aria-hidden="true" />
              {{ t("hostEditor.envStaging") }}
            </label>

            <input
              id="he-env-dev"
              v-model="envColor"
              type="radio"
              name="host_env_color"
              value="dev"
            />
            <label for="he-env-dev">
              <span class="env-dot is-dev" aria-hidden="true" />
              {{ t("hostEditor.envDev") }}
            </label>

            <input
              id="he-env-test"
              v-model="envColor"
              type="radio"
              name="host_env_color"
              value="test"
            />
            <label for="he-env-test">
              <span class="env-dot is-test" aria-hidden="true" />
              {{ t("hostEditor.envTest") }}
            </label>
          </div>
        </fieldset>

        <div class="field">
          <label for="he-startup-cmd">
            {{ t("hostEditor.startupCmd") }} <span class="opt">{{ t("hostEditor.startupCmdHint") }}</span>
          </label>
          <input
            id="he-startup-cmd"
            v-model="startupCommand"
            class="mono"
            name="startup_command"
            type="text"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
            :placeholder="t('hostEditor.startupCmdPlaceholder')"
          />
        </div>

        <div class="grid-two">
          <div class="field">
            <label for="he-tags">{{ t("hostEditor.tags") }} <span class="opt">{{ t("hostEditor.tagsHint") }}</span></label>
            <input
              id="he-tags"
              v-model="tagsText"
              name="tags"
              type="text"
              placeholder="prod, web, docker"
            />
          </div>

          <div class="field">
            <label for="he-notes">{{ t("hostEditor.notes") }}</label>
            <input id="he-notes" v-model="notes" name="notes" type="text" :placeholder="t('hostEditor.notesPlaceholder')" />
          </div>
        </div>

        <div class="check-row history-row">
          <input
            id="he-auto-reconnect"
            v-model="autoReconnect"
            type="checkbox"
            name="auto_reconnect"
          />
          <label for="he-auto-reconnect">
            {{ t("hostEditor.autoReconnect") }}
            <small>{{ t("hostEditor.autoReconnectHint") }}</small>
          </label>
        </div>

        <div class="check-row history-row">
          <input
            id="he-history"
            v-model="historyEnabled"
            type="checkbox"
            name="history_enabled"
          />
          <label for="he-history">
            {{ t("hostEditor.history") }}
            <small>{{ t("hostEditor.historyHint") }}</small>
          </label>
        </div>
      </section>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorText }}</span>
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('close')">
          {{ t("common.cancel") }}
        </button>
        <button type="submit" class="btn btn-primary">
          <Save />
          {{ t("hostEditor.saveHost") }}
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

.env-segmented > label {
  min-width: 0;
  padding: 0 8px;
}

.env-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex: none;
}

.env-dot.is-prod {
  background: var(--danger);
}

.env-dot.is-staging {
  background: var(--warn);
}

.env-dot.is-dev {
  background: var(--success);
}

.env-dot.is-test {
  background: var(--accent);
}

.proxy-fieldset {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin: 0;
  padding: 0;
  border: 0;
}

.proxy-legend {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0;
  margin-bottom: 2px;
  font-size: var(--fs-sm);
  font-weight: 500;
  color: var(--text-secondary);
}

.proxy-legend > svg {
  width: 13px;
  height: 13px;
  color: var(--accent);
}

.proxy-panel {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.grid-proxy-addr {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 110px;
  gap: 12px;
}

.clear-proxy-pwd-btn {
  height: 20px;
  padding: 0 6px;
  font-size: var(--fs-2xs);
  color: var(--danger);
}

.proxy-jump-note {
  margin: 0;
}

.err-msg > svg {
  flex: none;
  width: 14px;
  height: 14px;
  margin-top: 2px;
}

.mono-inline {
  overflow-wrap: anywhere;
}

/* Phones (~300px form width): collapse multi-column rows */
@media (max-width: 480px) {
  .grid-two {
    grid-template-columns: minmax(0, 1fr);
  }

  /* Host address on its own row; port + username share the next one */
  .grid-host {
    grid-template-columns: 96px minmax(0, 1fr);
  }

  .grid-host > .field:first-child {
    grid-column: 1 / -1;
  }

  .grid-proxy-addr {
    grid-template-columns: minmax(0, 1fr) 96px;
  }

  /* Five auth/env modes: wrap to 3 + 2 instead of 5 vertical slivers */
  .auth-segmented,
  .env-segmented {
    flex-wrap: wrap;
  }

  .auth-segmented > label,
  .env-segmented > label {
    flex: 1 1 calc(33.333% - 2px);
    padding: 4px 8px;
  }

  .field > label,
  .label-row > label,
  .proxy-legend {
    flex-wrap: wrap;
    row-gap: 2px;
    min-width: 0;
  }

  .label-row {
    flex-wrap: wrap;
  }

  .import-btn,
  .clear-proxy-pwd-btn {
    flex: none;
  }
}
</style>
