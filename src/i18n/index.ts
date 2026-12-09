import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "@/api/health";
import {
  applyDocumentLang,
  isLocalePreference,
  readStoredLocalePreference,
  resolveSystemLocale,
  writeStoredLocalePreference,
  type AppLocale,
  type LocalePreference,
} from "./locale";
import { enMessages, type MessageKey } from "./messages/en";
import { zhCNMessages } from "./messages/zh-CN";

export {
  DEFAULT_LOCALE,
  LOCALE_STORAGE_KEY,
  applyDocumentLang,
  isLocalePreference,
  normalizeLocaleTag,
  readStoredLocalePreference,
  resolveLocaleTag,
  resolveSystemLocale,
  writeStoredLocalePreference,
  type AppLocale,
  type LocalePreference,
  type SystemLocaleSources,
} from "./locale";
export type { MessageKey } from "./messages/en";

const MESSAGES: Record<AppLocale, Record<MessageKey, string>> = {
  en: enMessages,
  "zh-CN": zhCNMessages,
};

export const localePreference = ref<LocalePreference>(readStoredLocalePreference());
const osSystemLocale = ref<string | null>(null);
const browserLanguageTick = ref(0);
let initialized = false;
let languageChangeBound = false;

export const detectedSystemLocale = computed<AppLocale>(() => {
  void browserLanguageTick.value;
  return resolveSystemLocale({ osLocale: osSystemLocale.value });
});

export const activeLocale = computed<AppLocale>(() =>
  localePreference.value === "system"
    ? detectedSystemLocale.value
    : localePreference.value,
);

watch(
  activeLocale,
  (locale) => {
    applyDocumentLang(locale);
  },
  { immediate: true },
);

watch(localePreference, (pref) => {
  writeStoredLocalePreference(pref);
});

export function setLocalePreference(next: LocalePreference): void {
  if (!isLocalePreference(next)) {
    return;
  }
  localePreference.value = next;
}

export function toggleQuickLocale(): void {
  localePreference.value = activeLocale.value === "zh-CN" ? "en" : "zh-CN";
}

export function setOsSystemLocale(raw: string | null): void {
  osSystemLocale.value = raw && raw.trim() ? raw.trim() : null;
}

/**
 * Initializes system locale detection (including Linux `LANG` / `LC_*` via
 * Rust `app_platform_info` in Tauri runtime) and listens for live browser/OS
 * language changes. Safe to call multiple times and never throws.
 */
export async function initLocale(): Promise<AppLocale> {
  if (typeof window !== "undefined" && !languageChangeBound) {
    languageChangeBound = true;
    window.addEventListener("languagechange", () => {
      browserLanguageTick.value += 1;
    });
  }

  if (!initialized) {
    initialized = true;
    localePreference.value = readStoredLocalePreference();
    if (isTauriRuntime()) {
      try {
        const info = await Promise.race([
          invoke<{ systemLocale?: string | null }>("app_platform_info"),
          new Promise<null>((resolve) => setTimeout(() => resolve(null), 250)),
        ]);
        if (info?.systemLocale) {
          setOsSystemLocale(info.systemLocale);
        }
      } catch {
        // Fall back to navigator.languages / English default
      }
    }
  }

  applyDocumentLang(activeLocale.value);
  return activeLocale.value;
}

export function formatMessage(
  template: string,
  params?: Record<string, string | number>,
): string {
  if (!params) {
    return template;
  }
  return template.replace(/\{([a-zA-Z0-9_]+)\}/g, (match, name: string) => {
    const val = params[name];
    return val === undefined ? match : String(val);
  });
}

export function t(
  key: MessageKey,
  params?: Record<string, string | number>,
): string {
  const dict = MESSAGES[activeLocale.value] ?? MESSAGES.en;
  const template = dict[key] ?? MESSAGES.en[key] ?? key;
  return formatMessage(template, params);
}

export function useI18n() {
  return {
    t,
    locale: activeLocale,
    localePreference,
    detectedSystemLocale,
    setLocalePreference,
    toggleQuickLocale,
  };
}
