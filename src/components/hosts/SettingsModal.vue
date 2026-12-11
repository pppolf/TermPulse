<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  CircleAlert,
  CircleCheck,
  CloudDownload,
  Copy,
  FingerprintPattern,
  Globe,
  Languages,
  LoaderCircle,
  Lock,
  Monitor,
  Moon,
  Settings,
  ShieldCheck,
  Smartphone,
  Sparkles,
  Sun,
  TriangleAlert,
  X,
} from "@lucide/vue";
import {
  AI_PROVIDER_PRESETS,
  aiHasApiKey,
  aiSetApiKey,
  getAiProviderLabel,
  type AiProviderPreset,
} from "@/api/ai";
import { isTauriRuntime } from "@/api/health";
import {
  checkBiometricAvailability,
  promptBiometricAuth,
  type BiometricAvailability,
} from "@/api/mobile";
import {
  SHELL_INTEGRATION_SNIPPET_BASH,
  SHELL_INTEGRATION_SNIPPET_ZSH,
} from "@/completion/shellIntegration";
import { parseCustomCommandSpecs } from "@/completion/specs";
import { useI18n } from "@/i18n";
import { useAppStore } from "@/stores/app";
import { useHostsStore } from "@/stores/hosts";
import { useUpdaterStore } from "@/stores/updater";
import type { TerminalThemeId } from "@/types/host";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
  openKnownHosts: [];
  openVault: [];
}>();

const { t } = useI18n();
const hostsStore = useHostsStore();
// Appearance applies immediately via the app store (not part of the Save form).
const appStore = useAppStore();
const updaterStore = useUpdaterStore();
const dialogRef = ref<HTMLDialogElement | null>(null);

const fontSize = ref(14);
const scrollback = ref(10000);
const terminalTheme = ref<TerminalThemeId>("slate");
const enableWebgl = ref(false);
const enableInlinePopup = ref(true);
const ctrlEnterDirectRun = ref(false);
const defaultHistoryEnabled = ref(false);
const copyOnSelect = ref(false);
const rightClickPaste = ref(false);
const mobileAutoProbeOnResume = ref(true);
const mobileKeepAliveNotification = ref(true);
const mobileBiometricUnlock = ref(false);
const vaultAutoLockMinutes = ref(15);
const aiEnabled = ref(false);
const aiBaseUrl = ref("https://api.openai.com/v1");
const aiModel = ref("gpt-4o-mini");
const aiApiKeyInput = ref("");
const aiHasStoredKey = ref(false);
const aiClearStoredKey = ref(false);
const shellCopyNotice = ref<string | null>(null);
const biometricStatus = ref<BiometricAvailability | null>(null);
const biometricTestMessage = ref<string | null>(null);
const customSpecsJson = ref("");
const errorText = ref<string | null>(null);

function applyAiPreset(preset: AiProviderPreset) {
  aiBaseUrl.value = preset.baseUrl;
  aiModel.value = preset.model;
}

const aiUrlSecurityWarning = computed<{ kind: "lan" | "public"; text: string } | null>(() => {
  const raw = aiBaseUrl.value.trim();
  if (!raw.toLowerCase().startsWith("http://")) {
    return null;
  }
  try {
    const parsed = new URL(raw);
    const host = parsed.hostname.toLowerCase().replace(/^\[|\]$/g, "");
    if (host === "localhost" || host === "127.0.0.1" || host === "::1" || host.endsWith(".localhost")) {
      return null;
    }
    const isPrivateLan =
      /^10\./.test(host) ||
      /^192\.168\./.test(host) ||
      /^172\.(1[6-9]|2\d|3[0-1])\./.test(host) ||
      /^169\.254\./.test(host) ||
      /^100\.(6[4-9]|[7-9]\d|1[0-1]\d|12[0-7])\./.test(host) ||
      /^f[cd][0-9a-f]{2}:/i.test(host) ||
      /^fe[89ab][0-9a-f]:/i.test(host) ||
      host.endsWith(".local") ||
      host.endsWith(".lan") ||
      host.endsWith(".internal") ||
      host.endsWith(".home.arpa") ||
      (!host.includes(".") && !host.includes(":"));
    if (isPrivateLan) {
      return { kind: "lan", text: t("settings.aiHttpLanWarn") };
    }
    return { kind: "public", text: t("settings.aiHttpPublicWarn") };
  } catch {
    return null;
  }
});

async function copyShellIntegration(shell: "bash" | "zsh") {
  const snippet =
    shell === "bash" ? SHELL_INTEGRATION_SNIPPET_BASH : SHELL_INTEGRATION_SNIPPET_ZSH;
  try {
    await navigator.clipboard.writeText(snippet);
    shellCopyNotice.value = t("settings.shellCopied", {
      shell: shell === "bash" ? "Bash" : "Zsh",
      rc: shell,
    });
  } catch {
    shellCopyNotice.value = t("settings.copyFailed");
  }
}

async function testBiometricAuth() {
  biometricTestMessage.value = null;
  const ok = await promptBiometricAuth(t("settings.biometricPromptReason"));
  biometricTestMessage.value = ok
    ? t("settings.biometricSuccess")
    : t("settings.biometricFailed");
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
      biometricTestMessage.value = null;
      const cur = hostsStore.settings;
      fontSize.value = cur.fontSize;
      scrollback.value = cur.scrollback;
      terminalTheme.value = cur.terminalTheme;
      enableWebgl.value = cur.enableWebgl;
      enableInlinePopup.value = cur.enableInlinePopup;
      ctrlEnterDirectRun.value = cur.ctrlEnterDirectRun;
      defaultHistoryEnabled.value = cur.defaultHistoryEnabled;
      copyOnSelect.value = cur.copyOnSelect;
      rightClickPaste.value = cur.rightClickPaste;
      mobileAutoProbeOnResume.value = cur.mobileAutoProbeOnResume;
      mobileKeepAliveNotification.value = cur.mobileKeepAliveNotification;
      mobileBiometricUnlock.value = cur.mobileBiometricUnlock;
      vaultAutoLockMinutes.value = cur.vaultAutoLockMinutes;
      aiEnabled.value = cur.aiEnabled;
      aiBaseUrl.value = cur.aiBaseUrl;
      aiModel.value = cur.aiModel;
      aiApiKeyInput.value = "";
      aiClearStoredKey.value = false;
      shellCopyNotice.value = null;
      customSpecsJson.value = cur.customSpecsJson;
      void hostsStore.refreshVaultStatus();
      if (isTauriRuntime()) {
        void aiHasApiKey()
          .then((has) => {
            aiHasStoredKey.value = has;
          })
          .catch(() => {
            aiHasStoredKey.value = false;
          });
      }
      void checkBiometricAvailability().then((status) => {
        biometricStatus.value = status;
      });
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

async function handleSave() {
  errorText.value = null;
  try {
    parseCustomCommandSpecs(customSpecsJson.value);
  } catch (err) {
    errorText.value = t("settings.customSpecsError", {
      message: err instanceof Error ? err.message : String(err),
    });
    return;
  }

  if (isTauriRuntime()) {
    try {
      if (aiClearStoredKey.value) {
        aiHasStoredKey.value = await aiSetApiKey(null);
      } else if (aiApiKeyInput.value.trim()) {
        aiHasStoredKey.value = await aiSetApiKey(aiApiKeyInput.value.trim());
      }
    } catch (err) {
      errorText.value = t("settings.aiKeySaveError", {
        message: err instanceof Error ? err.message : String(err),
      });
      return;
    }
  }

  await hostsStore.saveSettings({
    fontSize: Math.min(24, Math.max(11, Number(fontSize.value) || 14)),
    scrollback: Math.min(50000, Math.max(1000, Number(scrollback.value) || 10000)),
    terminalTheme: terminalTheme.value,
    enableWebgl: enableWebgl.value,
    enableInlinePopup: enableInlinePopup.value,
    ctrlEnterDirectRun: ctrlEnterDirectRun.value,
    defaultHistoryEnabled: defaultHistoryEnabled.value,
    copyOnSelect: copyOnSelect.value,
    rightClickPaste: rightClickPaste.value,
    mobileAutoProbeOnResume: mobileAutoProbeOnResume.value,
    mobileKeepAliveNotification: mobileKeepAliveNotification.value,
    mobileBiometricUnlock: mobileBiometricUnlock.value,
    vaultAutoLockMinutes: Math.min(
      1440,
      Math.max(0, Math.round(Number(vaultAutoLockMinutes.value) || 0)),
    ),
    aiEnabled: aiEnabled.value,
    aiBaseUrl: aiBaseUrl.value.trim() || "https://api.openai.com/v1",
    aiModel: aiModel.value.trim() || "gpt-4o-mini",
    customSpecsJson: customSpecsJson.value.trim(),
  });
  aiApiKeyInput.value = "";
  aiClearStoredKey.value = false;
  void hostsStore.refreshVaultStatus();
  emit("close");
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog"
    aria-labelledby="set-title"
    @close="handleClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon" aria-hidden="true">
        <Settings />
      </div>
      <div class="modal-heading">
        <h1 id="set-title" class="modal-title">{{ t("settings.title") }}</h1>
        <p class="modal-subtitle">{{ t("settings.subtitle") }}</p>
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
      <section class="settings-section" aria-labelledby="set-sec-appearance">
        <h2 id="set-sec-appearance" class="section-title">{{ t("settings.sec.appearance") }}</h2>
        <div class="field">
          <span id="set-appearance-label" class="field-label">{{ t("settings.themeMode") }}</span>
          <div
            class="segmented segmented-block"
            role="radiogroup"
            aria-labelledby="set-appearance-label"
          >
            <input
              id="set-appearance-dark"
              v-model="appStore.appearance"
              type="radio"
              name="appearance"
              value="dark"
            /><label for="set-appearance-dark"><Moon aria-hidden="true" /> {{ t("settings.theme.dark") }}</label>
            <input
              id="set-appearance-light"
              v-model="appStore.appearance"
              type="radio"
              name="appearance"
              value="light"
            /><label for="set-appearance-light"><Sun aria-hidden="true" /> {{ t("settings.theme.light") }}</label>
            <input
              id="set-appearance-system"
              v-model="appStore.appearance"
              type="radio"
              name="appearance"
              value="system"
            /><label for="set-appearance-system"><Monitor aria-hidden="true" /> {{ t("settings.theme.system") }}</label>
          </div>
          <p class="field-hint">{{ t("settings.themeHint") }}</p>
        </div>

        <div class="field">
          <span id="set-language-label" class="field-label">{{ t("settings.language") }}</span>
          <div
            class="segmented segmented-block"
            role="radiogroup"
            aria-labelledby="set-language-label"
          >
            <input
              id="set-lang-system"
              v-model="appStore.localePreference"
              type="radio"
              name="interface_language"
              value="system"
            /><label for="set-lang-system"><Monitor aria-hidden="true" /> {{ t("lang.system") }}</label>
            <input
              id="set-lang-en"
              v-model="appStore.localePreference"
              type="radio"
              name="interface_language"
              value="en"
            /><label for="set-lang-en"><Globe aria-hidden="true" /> {{ t("lang.en") }}</label>
            <input
              id="set-lang-zh"
              v-model="appStore.localePreference"
              type="radio"
              name="interface_language"
              value="zh-CN"
            /><label for="set-lang-zh"><Languages aria-hidden="true" /> {{ t("lang.zh-CN") }}</label>
          </div>
          <p class="field-hint">
            {{
              t("settings.languageHint", {
                detected: t(appStore.systemLocale === "zh-CN" ? "lang.zh-CN" : "lang.en"),
              })
            }}
          </p>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-terminal">
        <h2 id="set-sec-terminal" class="section-title">{{ t("settings.sec.terminal") }}</h2>
        <div class="grid-two">
          <div class="field">
            <label for="set-font">{{ t("settings.fontSize") }}</label>
            <input
              id="set-font"
              v-model.number="fontSize"
              class="num"
              type="number"
              min="11"
              max="24"
            />
            <p class="field-hint">{{ t("settings.fontSizeHint") }}</p>
          </div>
          <div class="field">
            <label for="set-scroll">{{ t("settings.scrollback") }}</label>
            <input
              id="set-scroll"
              v-model.number="scrollback"
              class="num"
              type="number"
              min="1000"
              max="50000"
              step="1000"
            />
            <p class="field-hint">{{ t("settings.scrollbackHint") }}</p>
          </div>
        </div>

        <div class="field">
          <label for="set-theme">{{ t("settings.terminalTheme") }}</label>
          <select id="set-theme" v-model="terminalTheme" name="terminal_theme">
            <option value="slate">{{ t("settings.terminalTheme.slate") }}</option>
            <option value="dracula">{{ t("settings.terminalTheme.dracula") }}</option>
            <option value="nord">{{ t("settings.terminalTheme.nord") }}</option>
            <option value="onedark">{{ t("settings.terminalTheme.onedark") }}</option>
            <option value="solarized-light">{{ t("settings.terminalTheme.solarizedLight") }}</option>
          </select>
        </div>

        <div class="check-row">
          <input id="set-webgl" v-model="enableWebgl" type="checkbox" />
          <label for="set-webgl">
            {{ t("settings.webgl") }}
            <small>{{ t("settings.webglHint") }}</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-copy-select" v-model="copyOnSelect" type="checkbox" />
          <label for="set-copy-select">
            {{ t("settings.copyOnSelect") }}
            <small>{{ t("settings.copyOnSelectHint") }}</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-right-paste" v-model="rightClickPaste" type="checkbox" />
          <label for="set-right-paste">
            {{ t("settings.rightClickPaste") }}
            <small>{{ t("settings.rightClickPasteHint") }}</small>
          </label>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-security">
        <h2 id="set-sec-security" class="section-title">{{ t("settings.sec.security") }}</h2>
        <div class="update-row">
          <div class="update-meta">
            <span class="update-ver">{{ t("settings.knownHosts") }}</span>
            <p class="field-hint">{{ t("settings.knownHostsHint") }}</p>
          </div>
          <div class="update-actions">
            <button
              type="button"
              class="btn btn-sm"
              @click="
                emit('close');
                emit('openKnownHosts');
              "
            >
              <FingerprintPattern :size="14" aria-hidden="true" />
              {{ t("settings.manageFingerprints") }}
            </button>
          </div>
        </div>
        <div class="update-row">
          <div class="update-meta">
            <span class="update-ver">
              {{ t("settings.credBackend") }}
              <strong class="mono">
                {{
                  hostsStore.vault?.osKeyringAvailable && !hostsStore.vault?.usingFallback
                    ? t("settings.backend.osKeyring")
                    : hostsStore.vault?.osKeyringAvailable && hostsStore.vault?.usingFallback
                      ? hostsStore.vault.unlocked
                        ? t("settings.backend.hybridUnlocked", {
                            count: hostsStore.vault.vaultEntryCount ?? 0,
                          })
                        : t("settings.backend.hybridLocked")
                      : hostsStore.vault?.usingFallback
                        ? hostsStore.vault.unlocked
                          ? hostsStore.vault.legacyKeyDetected
                            ? t("settings.backend.vaultLegacy")
                            : t("settings.backend.vaultUnlocked")
                          : t("settings.backend.vaultLocked")
                        : t("settings.backend.systemDefault")
                }}
              </strong>
            </span>
            <p class="field-hint">
              {{ t("settings.credBackendHint") }}
            </p>
          </div>
          <div class="update-actions">
            <button
              type="button"
              class="btn btn-sm"
              @click="
                emit('close');
                emit('openVault');
              "
            >
              <Lock v-if="hostsStore.vault?.usingFallback && !hostsStore.vault?.unlocked" :size="14" aria-hidden="true" />
              <ShieldCheck v-else :size="14" aria-hidden="true" />
              {{ t("settings.vaultSettings") }}
            </button>
          </div>
        </div>
        <div v-if="hostsStore.vault?.usingFallback" class="field">
          <label for="set-vault-autolock">{{ t("settings.vaultAutoLock") }}</label>
          <input
            id="set-vault-autolock"
            v-model.number="vaultAutoLockMinutes"
            class="num"
            type="number"
            min="0"
            max="1440"
            step="5"
          />
          <p class="field-hint">
            {{ t("settings.vaultAutoLockHint") }}
          </p>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-mobile">
        <h2 id="set-sec-mobile" class="section-title">{{ t("settings.sec.mobile") }}</h2>

        <div class="check-row">
          <input id="set-mobile-probe" v-model="mobileAutoProbeOnResume" type="checkbox" />
          <label for="set-mobile-probe">
            {{ t("settings.mobileProbe") }}
            <small>{{ t("settings.mobileProbeHint") }}</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-mobile-keepalive" v-model="mobileKeepAliveNotification" type="checkbox" />
          <label for="set-mobile-keepalive">
            {{ t("settings.mobileKeepAlive") }}
            <small>{{ t("settings.mobileKeepAliveHint") }}</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-mobile-biometric" v-model="mobileBiometricUnlock" type="checkbox" />
          <label for="set-mobile-biometric">
            {{ t("settings.mobileBiometric") }}
            <small>{{ t("settings.mobileBiometricHint") }}</small>
          </label>
        </div>

        <div v-if="biometricStatus?.available" class="update-row">
          <div class="update-meta">
            <span class="update-ver">
              {{ t("settings.biometricAvailable", { type: biometricStatus.biometryType || "Biometric" }) }}
            </span>
            <p v-if="biometricTestMessage" class="field-hint">{{ biometricTestMessage }}</p>
          </div>
          <div class="update-actions">
            <button type="button" class="btn btn-sm" @click="testBiometricAuth">
              <Smartphone :size="14" aria-hidden="true" />
              {{ t("settings.testBiometric") }}
            </button>
          </div>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-completion">
        <h2 id="set-sec-completion" class="section-title">{{ t("settings.sec.completion") }}</h2>

        <div class="check-row">
          <input id="set-inline-popup" v-model="enableInlinePopup" type="checkbox" />
          <label for="set-inline-popup">
            {{ t("settings.inlinePopup") }}
            <small>{{ t("settings.inlinePopupHint") }}</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-ctrl-enter" v-model="ctrlEnterDirectRun" type="checkbox" />
          <label for="set-ctrl-enter">
            {{ t("settings.ctrlEnterBefore") }} <kbd class="kbd">Ctrl/Cmd</kbd> + <kbd class="kbd">Enter</kbd> {{ t("settings.ctrlEnterAfter") }}
            <small>{{ t("settings.ctrlEnterHint") }}</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-def-hist" v-model="defaultHistoryEnabled" type="checkbox" />
          <label for="set-def-hist">
            {{ t("settings.defaultHistory") }}
            <small>{{ t("settings.defaultHistoryHint") }}</small>
          </label>
        </div>

        <div class="update-row">
          <div class="update-meta">
            <span class="update-ver">{{ t("settings.shellIntegration") }}</span>
            <p class="field-hint">
              {{ t("settings.shellIntegrationHint") }}
            </p>
            <p v-if="shellCopyNotice" class="field-hint">{{ shellCopyNotice }}</p>
          </div>
          <div class="update-actions">
            <button
              type="button"
              class="btn btn-sm"
              @click="void copyShellIntegration('bash')"
            >
              <Copy :size="13" aria-hidden="true" />
              Bash
            </button>
            <button
              type="button"
              class="btn btn-sm"
              @click="void copyShellIntegration('zsh')"
            >
              <Copy :size="13" aria-hidden="true" />
              Zsh
            </button>
          </div>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-ai">
        <h2 id="set-sec-ai" class="section-title">{{ t("settings.sec.ai") }}</h2>

        <div class="check-row">
          <input id="set-ai-enabled" v-model="aiEnabled" type="checkbox" />
          <label for="set-ai-enabled">
            {{ t("settings.aiEnablePrefix") }} <kbd class="kbd">#</kbd> {{ t("settings.aiEnableSuffix") }}
            <small>
              {{ t("settings.aiEnableHint") }}
            </small>
          </label>
        </div>

        <template v-if="aiEnabled">
          <div class="ai-presets">
            <span class="field-hint">{{ t("settings.aiPresets") }}</span>
            <button
              v-for="preset in AI_PROVIDER_PRESETS"
              :key="preset.id"
              type="button"
              class="btn btn-ghost btn-sm"
              @click="applyAiPreset(preset)"
            >
              <Sparkles :size="12" aria-hidden="true" />
              {{ getAiProviderLabel(preset) }}
            </button>
          </div>

          <div class="grid-two">
            <div class="field">
              <label for="set-ai-url">{{ t("settings.aiBaseUrl") }}</label>
              <input
                id="set-ai-url"
                v-model="aiBaseUrl"
                class="mono"
                type="url"
                placeholder="https://api.openai.com/v1"
              />
            </div>
            <div class="field">
              <label for="set-ai-model">{{ t("settings.aiModel") }}</label>
              <input
                id="set-ai-model"
                v-model="aiModel"
                class="mono"
                type="text"
                placeholder="gpt-4o-mini"
              />
            </div>
          </div>
          <p
            v-if="aiUrlSecurityWarning"
            :class="aiUrlSecurityWarning.kind === 'public' ? 'err-msg' : 'callout callout-warn'"
            role="status"
          >
            <TriangleAlert :size="14" aria-hidden="true" />
            <span>{{ aiUrlSecurityWarning.text }}</span>
          </p>

          <div class="field">
            <label for="set-ai-key">
              {{ t("settings.aiApiKey") }}
            </label>
            <div class="input-group">
              <input
                id="set-ai-key"
                v-model="aiApiKeyInput"
                type="password"
                autocomplete="off"
                :placeholder="
                  aiHasStoredKey && !aiClearStoredKey
                    ? t('settings.aiApiKeyStoredPlaceholder')
                    : t('settings.aiApiKeyEmptyPlaceholder')
                "
              />
              <button
                v-if="aiHasStoredKey && !aiClearStoredKey"
                type="button"
                class="btn btn-sm"
                @click="aiClearStoredKey = true; aiApiKeyInput = ''"
              >
                {{ t("settings.aiClearKey") }}
              </button>
            </div>
            <p v-if="aiClearStoredKey" class="field-hint">
              {{ t("settings.aiClearKeyHint") }}
            </p>
          </div>
        </template>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-updates">
        <h2 id="set-sec-updates" class="section-title">{{ t("settings.sec.updates") }}</h2>
        <div class="update-row">
          <div class="update-meta">
            <span class="update-ver">
              {{ t("settings.currentVersion") }}
              <strong class="mono">v{{ appStore.health?.coreVersion ?? "1.0.0" }}</strong>
            </span>
            <p class="field-hint">
              {{
                updaterStore.isMobileUpdater
                  ? t("settings.updateHintMobile")
                  : t("settings.updateHintDesktop")
              }}
            </p>
          </div>
          <div class="update-actions">
            <button
              v-if="updaterStore.hasUpdate"
              type="button"
              class="btn btn-primary btn-sm"
              @click="
                emit('close');
                updaterStore.openModal();
              "
            >
              <CloudDownload :size="14" aria-hidden="true" />
              {{ t("settings.upgradeTo", { version: updaterStore.targetVersion ?? "" }) }}
            </button>
            <button
              v-else
              type="button"
              class="btn btn-sm"
              :disabled="updaterStore.status === 'checking'"
              @click="updaterStore.checkForUpdates({ silent: false })"
            >
              <LoaderCircle
                v-if="updaterStore.status === 'checking'"
                :size="14"
                class="spin"
                aria-hidden="true"
              />
              <CloudDownload v-else :size="14" aria-hidden="true" />
              {{ updaterStore.status === "checking" ? t("settings.checkingUpdates") : t("settings.checkUpdates") }}
            </button>
          </div>
        </div>
        <p
          v-if="updaterStore.status === 'up-to-date'"
          class="update-status is-ok"
          role="status"
        >
          <CircleCheck :size="14" aria-hidden="true" />
          {{ t("settings.upToDate") }}
        </p>
        <p
          v-else-if="updaterStore.status === 'error' && updaterStore.errorMessage"
          class="err-msg"
          role="alert"
        >
          <CircleAlert :size="14" aria-hidden="true" />
          {{ updaterStore.errorMessage }}
        </p>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-advanced">
        <h2 id="set-sec-advanced" class="section-title">{{ t("settings.sec.advanced") }}</h2>
        <div class="field">
          <label for="set-custom-specs">{{ t("settings.customSpecs") }}</label>
          <textarea
            id="set-custom-specs"
            v-model="customSpecsJson"
            class="mono"
            rows="5"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
            :placeholder="t('settings.customSpecsPlaceholder')"
          />
          <p class="field-hint">{{ t("settings.customSpecsHint") }}</p>
        </div>
      </section>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert :size="14" aria-hidden="true" />
        {{ errorText }}
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('close')">
          {{ t("common.cancel") }}
        </button>
        <button type="submit" class="btn btn-primary">{{ t("settings.save") }}</button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.settings-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.settings-section + .settings-section {
  padding-top: 16px;
  border-top: 1px solid var(--border-subtle);
}

.grid-two {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.num {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.check-row .kbd {
  vertical-align: 1px;
}

.err-msg > svg {
  flex: none;
  margin-top: 2px;
}

.update-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.update-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.update-ver {
  font-size: var(--fs-md);
  color: var(--text-primary);
}

.update-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: none;
}

.ai-presets {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}

.update-status {
  margin: 0;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: var(--fs-sm);
}

.update-status.is-ok {
  color: var(--success);
}

/* Narrow phones: stack each info row above its action button so the
   description is not squeezed into a ~150px column. */
@media (max-width: 480px) {
  .update-row {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }

  .update-actions {
    align-self: flex-start;
    max-width: 100%;
  }
}
</style>
