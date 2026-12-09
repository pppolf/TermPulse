<script setup lang="ts">
import { computed } from "vue";
import {
  ChevronDown,
  CloudDownload,
  Lock,
  Moon,
  MoreHorizontal,
  RotateCw,
  Settings,
  SquareTerminal,
  Sun,
  WifiOff,
  Zap,
} from "@lucide/vue";
import { useI18n } from "@/i18n";
import type { SessionTab } from "@/stores/sessions";

const { t } = useI18n();

export type MobileView = "hosts" | "terminal" | "files" | "monitor";

const props = defineProps<{
  activeView: MobileView;
  activeTab: SessionTab | null;
  sessionCount: number;
  isOffline: boolean;
  isDark: boolean;
  activeForwardCount: number;
  showVaultBadge: boolean;
  vaultLegacy: boolean;
  hasUpdate?: boolean;
  updateVersion?: string | null;
}>();

const emit = defineEmits<{
  openSessionSheet: [];
  quickConnect: [];
  reconnect: [];
  toggleAppearance: [];
  openVault: [];
  openUpdate: [];
  openSettings: [];
}>();

const stateLabel = computed(() => {
  const tab = props.activeTab;
  if (!tab) {
    return "";
  }
  switch (tab.state) {
    case "connecting":
      return t("state.connecting");
    case "verifying_host_key":
      return t("state.verifyingHostKey");
    case "authenticating":
      return t("state.authenticating");
    case "connected":
      return tab.isReconnectSession ? t("state.connectedNewShort") : t("state.connected");
    case "disconnected":
      return t("state.disconnected");
  }
});

const viewHeading = computed(() => {
  switch (props.activeView) {
    case "hosts":
      return "TermPulse";
    case "files":
      return t("mobileTop.headingFiles");
    case "monitor":
      return t("mobileTop.headingMonitor");
    default:
      return t("mobileTop.headingTerminal");
  }
});
</script>

<template>
  <header class="mobile-topbar">
    <!-- Left / Primary Identity or Active Session Switcher -->
    <div class="mtop-main">
      <button
        v-if="props.activeTab && props.activeView !== 'hosts'"
        type="button"
        class="session-pill"
        :aria-label="t('mobileTop.sessionPillAria', { title: props.activeTab.title })"
        @click="emit('openSessionSheet')"
      >
        <span
          class="status-dot"
          :data-state="props.activeTab.state"
          aria-hidden="true"
        />
        <span class="session-pill-text">
          <span class="session-pill-name">{{ props.activeTab.title }}</span>
          <span class="session-pill-sub">
            {{ stateLabel }}
            <template v-if="props.activeForwardCount > 0">
              · {{ t("mobileTop.forwardsCount", { count: props.activeForwardCount }) }}
            </template>
          </span>
        </span>
        <span v-if="props.sessionCount > 1" class="badge badge-accent session-count">
          {{ props.sessionCount }}
        </span>
        <ChevronDown class="pill-chevron" aria-hidden="true" />
      </button>

      <div v-else class="mtop-brand">
        <span class="mtop-mark" aria-hidden="true">
          <SquareTerminal :stroke-width="2.25" />
        </span>
        <strong class="mtop-title">{{ viewHeading }}</strong>
      </div>

      <span
        v-if="props.isOffline"
        class="badge badge-danger badge-pill offline-badge"
        role="status"
        :aria-label="t('mobileTop.offlineAria')"
        :title="t('mobileTop.offlineAria')"
      >
        <WifiOff aria-hidden="true" />
        <span class="offline-text">{{ t("mobileTop.offlineShort") }}</span>
      </span>
    </div>

    <!-- Right contextual actions -->
    <div class="mtop-actions">
      <button
        v-if="props.hasUpdate && props.activeView === 'hosts'"
        type="button"
        class="btn btn-sm mtop-update-btn"
        :aria-label="t('mobileTop.updateAria', { version: props.updateVersion || '' })"
        :title="t('mobileTop.updateAria', { version: props.updateVersion || '' })"
        @click="emit('openUpdate')"
      >
        <CloudDownload aria-hidden="true" />
        <span class="mtop-btn-label">{{ t("mobileTop.updateShort") }}</span>
      </button>

      <button
        v-if="props.showVaultBadge"
        type="button"
        class="btn btn-sm mtop-vault-btn"
        :aria-label="props.vaultLegacy ? t('mobileTop.vaultUpgradeAria') : t('mobileTop.vaultUnlockAria')"
        :title="props.vaultLegacy ? t('mobileTop.vaultUpgradeAria') : t('mobileTop.vaultUnlockAria')"
        @click="emit('openVault')"
      >
        <Lock aria-hidden="true" />
        <span class="mtop-btn-label">{{ props.vaultLegacy ? t("mobileTop.vaultUpgradeShort") : t("mobileTop.vaultUnlockShort") }}</span>
      </button>

      <button
        v-if="props.activeTab && props.activeTab.state === 'disconnected' && props.activeView !== 'hosts'"
        type="button"
        class="btn btn-primary btn-sm mtop-reconnect"
        @click="emit('reconnect')"
      >
        <RotateCw aria-hidden="true" />
        <span>{{ t("mobileTop.reconnectShort") }}</span>
      </button>

      <button
        type="button"
        class="btn btn-ghost btn-icon mtop-icon-btn"
        :aria-label="t('mobileSheet.quickConnect')"
        :title="t('mobileSheet.quickConnect')"
        @click="emit('quickConnect')"
      >
        <Zap aria-hidden="true" />
      </button>

      <button
        v-if="props.activeView === 'hosts'"
        type="button"
        class="btn btn-ghost btn-icon mtop-icon-btn"
        :aria-label="props.isDark ? t('mobileTop.switchLight') : t('mobileTop.switchDark')"
        @click="emit('toggleAppearance')"
      >
        <Sun v-if="props.isDark" aria-hidden="true" />
        <Moon v-else aria-hidden="true" />
      </button>

      <button
        v-if="props.activeView === 'hosts'"
        type="button"
        class="btn btn-ghost btn-icon mtop-icon-btn"
        :aria-label="t('mobileSheet.appSettings')"
        @click="emit('openSettings')"
      >
        <Settings aria-hidden="true" />
      </button>

      <button
        v-else
        type="button"
        class="btn btn-ghost btn-icon mtop-icon-btn"
        :aria-label="t('mobileTop.sessionMenuAria')"
        @click="emit('openSessionSheet')"
      >
        <MoreHorizontal aria-hidden="true" />
      </button>
    </div>
  </header>
</template>

<style scoped>
.mobile-topbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: calc(var(--mobile-topbar-h) + var(--safe-top));
  padding: var(--safe-top) max(8px, var(--safe-right)) 0 max(10px, var(--safe-left));
  background: var(--bg-page);
  border-bottom: 1px solid var(--border-subtle);
  flex: none;
}

.mtop-main {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: 1 1 auto;
  min-width: 0;
}

.mtop-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.mtop-mark {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  flex: none;
  border-radius: 7px;
  color: #fff;
  background: linear-gradient(135deg, #7c87ff 0%, #5865f2 55%, #3b3fc4 100%);
}

.mtop-mark :deep(svg) {
  width: 15px;
  height: 15px;
}

.mtop-title {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-xl);
  font-weight: 650;
  letter-spacing: -0.01em;
}

.session-pill {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  max-width: 100%;
  min-width: 0;
  min-height: 36px;
  padding: 4px 8px 4px 10px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  color: var(--text-primary);
  font: inherit;
  text-align: start;
  overflow: hidden;
  cursor: pointer;
}

.session-pill:active {
  background: var(--bg-active);
}

.session-pill-text {
  display: flex;
  flex-direction: column;
  min-width: 0;
  line-height: 1.2;
}

.session-pill-name {
  font-size: var(--fs-md);
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.session-pill-sub {
  font-size: var(--fs-2xs);
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.session-count {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.pill-chevron {
  flex: none;
  width: 14px;
  height: 14px;
  color: var(--text-faint);
}

.offline-badge {
  flex: none;
}

.mtop-actions {
  display: flex;
  align-items: center;
  gap: 2px;
  flex: none;
}

.mtop-icon-btn {
  width: 38px;
  height: 38px;
}

.mtop-icon-btn :deep(svg) {
  width: 18px;
  height: 18px;
}

.mtop-vault-btn {
  border-color: color-mix(in srgb, var(--warn) 38%, transparent);
  background: var(--warn-bg);
  color: var(--warn);
}

.mtop-update-btn {
  border-color: transparent;
  background: var(--accent-soft);
  color: var(--accent);
}

.mtop-reconnect {
  padding-inline: 10px;
}

@media (pointer: coarse) {
  .mtop-icon-btn {
    width: 40px;
    height: 40px;
  }

  .session-pill {
    min-height: 40px;
  }
}

/* Narrow Android phones (320-400px): compact badges/buttons so brand and session pill
   never collapse or overlap when offline + vault + reconnect appear together. */
@media (max-width: 400px) {
  .mobile-topbar {
    gap: 4px;
    padding-inline: max(6px, var(--safe-left)) max(6px, var(--safe-right));
  }

  .mtop-main {
    gap: 4px;
  }

  .mtop-brand {
    gap: 6px;
  }

  .mtop-title {
    font-size: var(--fs-lg);
  }

  .session-pill {
    gap: 5px;
    padding: 4px 6px 4px 8px;
  }

  .offline-badge {
    padding: 0 5px;
  }

  .offline-text,
  .mtop-vault-btn .mtop-btn-label,
  .mtop-update-btn .mtop-btn-label {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .mtop-vault-btn,
  .mtop-update-btn {
    width: 34px;
    height: 34px;
    padding: 0;
  }

  .mtop-reconnect {
    height: 34px;
    padding-inline: 8px;
    gap: 4px;
    font-size: var(--fs-xs);
  }

  .mtop-icon-btn {
    width: 36px;
    height: 36px;
  }
}

@media (max-width: 340px) {
  .session-count {
    display: none;
  }
}

@media (pointer: coarse) and (max-height: 540px) {
  .mtop-icon-btn {
    width: 40px;
    height: 36px;
  }

  .session-pill {
    min-height: 34px;
    padding-block: 2px;
  }
}
</style>
