<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import {
  CircleAlert,
  CircleCheck,
  CloudDownload,
  Copy,
  FingerprintPattern,
  LoaderCircle,
  Lock,
  Monitor,
  Moon,
  Settings,
  ShieldCheck,
  Smartphone,
  Sparkles,
  Sun,
  X,
} from "@lucide/vue";
import {
  AI_PROVIDER_PRESETS,
  aiHasApiKey,
  aiSetApiKey,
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

async function copyShellIntegration(shell: "bash" | "zsh") {
  const snippet =
    shell === "bash" ? SHELL_INTEGRATION_SNIPPET_BASH : SHELL_INTEGRATION_SNIPPET_ZSH;
  try {
    await navigator.clipboard.writeText(snippet);
    shellCopyNotice.value = `已复制 ${shell === "bash" ? "Bash" : "Zsh"} 集成命令，粘贴到远端 ~/.${shell}rc 即可生效`;
  } catch {
    shellCopyNotice.value = "复制失败：剪贴板不可用";
  }
}

async function testBiometricAuth() {
  biometricTestMessage.value = null;
  const ok = await promptBiometricAuth("测试 TermPulse 生物识别验证");
  biometricTestMessage.value = ok
    ? "生物识别验证成功"
    : "生物识别已取消或当前设备不支持";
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
    errorText.value = `自定义补全规则 JSON 校验失败：${err instanceof Error ? err.message : String(err)}`;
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
      errorText.value = `保存 AI API Key 到安全存储失败：${err instanceof Error ? err.message : String(err)}`;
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
        <h1 id="set-title" class="modal-title">终端与补全设置</h1>
        <p class="modal-subtitle">界面外观、终端显示与命令补全偏好</p>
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
      <section class="settings-section" aria-labelledby="set-sec-appearance">
        <h2 id="set-sec-appearance" class="section-title">界面外观</h2>
        <div class="field">
          <span id="set-appearance-label" class="field-label">主题模式</span>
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
            /><label for="set-appearance-dark"><Moon aria-hidden="true" /> 深色</label>
            <input
              id="set-appearance-light"
              v-model="appStore.appearance"
              type="radio"
              name="appearance"
              value="light"
            /><label for="set-appearance-light"><Sun aria-hidden="true" /> 浅色</label>
            <input
              id="set-appearance-system"
              v-model="appStore.appearance"
              type="radio"
              name="appearance"
              value="system"
            /><label for="set-appearance-system"><Monitor aria-hidden="true" /> 跟随系统</label>
          </div>
          <p class="field-hint">外观切换立即生效并自动记住，无需点击“保存设置”。</p>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-terminal">
        <h2 id="set-sec-terminal" class="section-title">终端</h2>
        <div class="grid-two">
          <div class="field">
            <label for="set-font">终端字号</label>
            <input
              id="set-font"
              v-model.number="fontSize"
              class="num"
              type="number"
              min="11"
              max="24"
            />
            <p class="field-hint">11–24 px</p>
          </div>
          <div class="field">
            <label for="set-scroll">回滚缓冲行数</label>
            <input
              id="set-scroll"
              v-model.number="scrollback"
              class="num"
              type="number"
              min="1000"
              max="50000"
              step="1000"
            />
            <p class="field-hint">1000–50000 行</p>
          </div>
        </div>

        <div class="field">
          <label for="set-theme">终端配色主题</label>
          <select id="set-theme" v-model="terminalTheme" name="terminal_theme">
            <option value="slate">Slate 深蓝（默认）</option>
            <option value="dracula">Dracula 紫夜</option>
            <option value="nord">Nord 北欧冷灰</option>
            <option value="onedark">One Dark 经典深色</option>
            <option value="solarized-light">Solarized Light 浅色护眼</option>
          </select>
        </div>

        <div class="check-row">
          <input id="set-webgl" v-model="enableWebgl" type="checkbox" />
          <label for="set-webgl">
            启用按需 WebGL GPU 渲染加速
            <small>仅激活标签启用，隐藏或 GPU 丢失时自动回退 DOM 渲染</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-copy-select" v-model="copyOnSelect" type="checkbox" />
          <label for="set-copy-select">
            选中终端文本自动复制到剪贴板
            <small>拖动选中终端内容后自动复制，适合高频日志排查</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-right-paste" v-model="rightClickPaste" type="checkbox" />
          <label for="set-right-paste">
            右键快捷复制 / 粘贴
            <small>开启后：有选区时右键复制，无选区时右键直接粘贴（仍受多行粘贴安全确认保护；按住 Shift+右键可打开右键菜单）</small>
          </label>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-security">
        <h2 id="set-sec-security" class="section-title">安全与凭据存储</h2>
        <div class="update-row">
          <div class="update-meta">
            <span class="update-ver">已知主机指纹（known_hosts）</span>
            <p class="field-hint">查看已信任的服务器 SHA256 主机密钥指纹，重装系统后可在此移除旧指纹。</p>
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
              管理指纹
            </button>
          </div>
        </div>
        <div class="update-row">
          <div class="update-meta">
            <span class="update-ver">
              凭据存储后端：
              <strong class="mono">
                {{
                  hostsStore.vault?.osKeyringAvailable && !hostsStore.vault?.usingFallback
                    ? "系统安全存储 (OS Keyring)"
                    : hostsStore.vault?.usingFallback
                      ? hostsStore.vault.unlocked
                        ? hostsStore.vault.legacyKeyDetected
                          ? "加密保险库（待升级主密码）"
                          : "加密保险库（已解锁）"
                        : "加密保险库（已锁定）"
                      : "系统安全存储"
                }}
              </strong>
            </span>
            <p class="field-hint">
              Windows / macOS / Linux 桌面默认使用系统 Keyring，iOS 使用 Keychain；Android 与无 Keyring 环境自动使用 Argon2id + AES-256-GCM 主密码保险库。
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
              保险库设置
            </button>
          </div>
        </div>
        <div v-if="hostsStore.vault?.usingFallback" class="field">
          <label for="set-vault-autolock">加密保险库空闲自动锁定（分钟）</label>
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
            默认 15 分钟无凭据读写后自动擦除内存主密码并锁库（不影响已建立的 SSH 会话；填 0 表示关闭自动锁定）。
          </p>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-mobile">
        <h2 id="set-sec-mobile" class="section-title">移动端弱网恢复与生物识别</h2>

        <div class="check-row">
          <input id="set-mobile-probe" v-model="mobileAutoProbeOnResume" type="checkbox" />
          <label for="set-mobile-probe">
            返回前台 / 切网后自动探活 SSH 连接
            <small>锁屏唤醒或 Wi-Fi/5G 切换后立即检测半开连接；若断线会明确提示并完整保留命令草稿，绝不自动发送旧草稿</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-mobile-keepalive" v-model="mobileKeepAliveNotification" type="checkbox" />
          <label for="set-mobile-keepalive">
            Android 前台通知保活服务（KeepAlive）
            <small>在 Android 端维持低优先级前台常驻通知，降低系统休眠回收活动 SSH 会话的概率</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-mobile-biometric" v-model="mobileBiometricUnlock" type="checkbox" />
          <label for="set-mobile-biometric">
            移动端生物识别恢复验证（指纹 / Face ID）
            <small>应用退至后台超过 1 分钟返回时，通过系统生物识别确认身份后再访问凭据保险库</small>
          </label>
        </div>

        <div v-if="biometricStatus?.available" class="update-row">
          <div class="update-meta">
            <span class="update-ver">
              当前设备支持生物识别（{{ biometricStatus.biometryType || "Biometric" }}）
            </span>
            <p v-if="biometricTestMessage" class="field-hint">{{ biometricTestMessage }}</p>
          </div>
          <div class="update-actions">
            <button type="button" class="btn btn-sm" @click="testBiometricAuth">
              <Smartphone :size="14" aria-hidden="true" />
              测试验证
            </button>
          </div>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-completion">
        <h2 id="set-sec-completion" class="section-title">补全与命令栏</h2>

        <div class="check-row">
          <input id="set-inline-popup" v-model="enableInlinePopup" type="checkbox" />
          <label for="set-inline-popup">
            终端内联补全菜单
            <small>在终端直接输入命令时自动弹出光标跟随的 Agent TUI 补全菜单（密码提示行自动静默）</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-ctrl-enter" v-model="ctrlEnterDirectRun" type="checkbox" />
          <label for="set-ctrl-enter">
            允许 <kbd class="kbd">Ctrl/Cmd</kbd> + <kbd class="kbd">Enter</kbd> 直接执行
            <small>在命令栏按 Ctrl/Cmd + Enter 直接填入并执行（普通 Enter 仍保持仅填入不执行）</small>
          </label>
        </div>

        <div class="check-row">
          <input id="set-def-hist" v-model="defaultHistoryEnabled" type="checkbox" />
          <label for="set-def-hist">
            新建主机时默认开启命令栏历史记录
            <small>仅记录命令栏提交的命令，原始终端按键与密码不会被记录</small>
          </label>
        </div>

        <div class="update-row">
          <div class="update-meta">
            <span class="update-ver">远端 Shell 集成（OSC 133 / 633）</span>
            <p class="field-hint">
              自动解析远端命令退出码与精确工作目录；若远端 Shell 未启用，可复制单行配置加入远端 rc 文件。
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
        <h2 id="set-sec-ai" class="section-title">AI 自然语言草稿（可选）</h2>

        <div class="check-row">
          <input id="set-ai-enabled" v-model="aiEnabled" type="checkbox" />
          <label for="set-ai-enabled">
            在命令栏启用 <kbd class="kbd">#</kbd> 自然语言生成命令草稿
            <small>
              仅提交你输入的描述 + 远端系统/目录，不上传终端历史与凭据；结果仅回填到草稿箱待审，绝不自动执行（桌面端可用）
            </small>
          </label>
        </div>

        <template v-if="aiEnabled">
          <div class="ai-presets">
            <span class="field-hint">快捷预设：</span>
            <button
              v-for="preset in AI_PROVIDER_PRESETS"
              :key="preset.id"
              type="button"
              class="btn btn-ghost btn-sm"
              @click="applyAiPreset(preset)"
            >
              <Sparkles :size="12" aria-hidden="true" />
              {{ preset.label }}
            </button>
          </div>

          <div class="grid-two">
            <div class="field">
              <label for="set-ai-url">OpenAI 兼容接口地址（Base URL）</label>
              <input
                id="set-ai-url"
                v-model="aiBaseUrl"
                class="mono"
                type="url"
                placeholder="https://api.openai.com/v1"
              />
            </div>
            <div class="field">
              <label for="set-ai-model">模型名称</label>
              <input
                id="set-ai-model"
                v-model="aiModel"
                class="mono"
                type="text"
                placeholder="gpt-4o-mini"
              />
            </div>
          </div>

          <div class="field">
            <label for="set-ai-key">
              API Key（仅加密保存于系统安全存储 / 保险库，零明文落盘）
            </label>
            <div class="input-group">
              <input
                id="set-ai-key"
                v-model="aiApiKeyInput"
                type="password"
                autocomplete="off"
                :placeholder="
                  aiHasStoredKey && !aiClearStoredKey
                    ? '已加密保存（留空保持不变，输入新值将覆盖）'
                    : '本地 Ollama 可留空；云端模型请填写 sk-…'
                "
              />
              <button
                v-if="aiHasStoredKey && !aiClearStoredKey"
                type="button"
                class="btn btn-sm"
                @click="aiClearStoredKey = true; aiApiKeyInput = ''"
              >
                清除密钥
              </button>
            </div>
            <p v-if="aiClearStoredKey" class="field-hint">
              将在点击“保存设置”后从安全存储中移除现有 API Key。
            </p>
          </div>
        </template>
      </section>

      <section class="settings-section" aria-labelledby="set-sec-updates">
        <h2 id="set-sec-updates" class="section-title">应用更新</h2>
        <div class="update-row">
          <div class="update-meta">
            <span class="update-ver">
              当前版本
              <strong class="mono">v{{ appStore.health?.coreVersion ?? "1.0.0" }}</strong>
            </span>
            <p class="field-hint">
              {{
                updaterStore.isMobileUpdater
                  ? "自动检查云端最新 Android APK（主源：云端镜像，备用：GitHub Releases），支持应用内下载、SHA-256 校验并调起系统安装。"
                  : "自动检查云端更新源（主源：云端镜像，备用：GitHub Releases），安装前自动校验 Minisign 签名。"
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
              升级至 v{{ updaterStore.targetVersion }}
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
              {{ updaterStore.status === "checking" ? "检查中…" : "检查更新" }}
            </button>
          </div>
        </div>
        <p
          v-if="updaterStore.status === 'up-to-date'"
          class="update-status is-ok"
          role="status"
        >
          <CircleCheck :size="14" aria-hidden="true" />
          当前已是最新版本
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
        <h2 id="set-sec-advanced" class="section-title">高级</h2>
        <div class="field">
          <label for="set-custom-specs">自定义命令补全规则</label>
          <textarea
            id="set-custom-specs"
            v-model="customSpecsJson"
            class="mono"
            rows="5"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
            placeholder='[{"name":"myctl","description":"内部CLI","subcommands":[{"name":"deploy","description":"发布"}]}]'
          />
          <p class="field-hint">JSON 数组，追加在内置运维命令之前；保存时会校验格式。</p>
        </div>
      </section>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert :size="14" aria-hidden="true" />
        {{ errorText }}
      </p>

      <footer class="actions">
        <button type="button" class="btn" @click="emit('close')">
          取消
        </button>
        <button type="submit" class="btn btn-primary">保存设置</button>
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
