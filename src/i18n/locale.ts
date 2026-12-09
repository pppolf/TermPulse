export type AppLocale = "en" | "zh-CN";
export type LocalePreference = "system" | AppLocale;

export const LOCALE_STORAGE_KEY = "termpulse.locale";
export const DEFAULT_LOCALE: AppLocale = "en";

/**
 * Normalizes a BCP-47 or POSIX locale string (e.g. `zh_CN.UTF-8`, `en_US@euro`,
 * `zh-Hans-CN`, `C.UTF-8`, `zh_CN:en`) to a lowercase hyphen-separated tag.
 */
export function normalizeLocaleTag(raw: string | null | undefined): string {
  if (!raw || typeof raw !== "string") {
    return "";
  }
  const firstEntry = raw.split(":")[0]?.trim() ?? "";
  if (!firstEntry) {
    return "";
  }
  const withoutEncoding = firstEntry.split(".")[0]?.split("@")[0]?.trim() ?? "";
  return withoutEncoding.replace(/_/g, "-").toLowerCase();
}

/**
 * Maps any OS/browser locale tag to a supported `AppLocale`.
 * Chinese locales (`zh`, `zh-CN`, `zh-Hans`, `zh-TW`, `zh-HK`, `zh-SG`, ...)
 * map to `zh-CN`; everything else (including `C`, `POSIX`, `en-*`, and other
 * languages) falls back to English (`en`).
 */
export function resolveLocaleTag(raw: string | null | undefined): AppLocale {
  const normalized = normalizeLocaleTag(raw);
  if (normalized === "zh" || normalized.startsWith("zh-")) {
    return "zh-CN";
  }
  return DEFAULT_LOCALE;
}

export interface SystemLocaleSources {
  /** Locale reported by the native host (e.g. Linux LC_ALL / LC_MESSAGES / LANG). */
  osLocale?: string | null;
  navigatorLanguages?: readonly string[] | null;
  navigatorLanguage?: string | null;
}

/**
 * Resolves the effective system language from native OS locale and/or
 * browser/WebView `navigator.languages`. Always falls back to English (`en`)
 * outside a Chinese locale.
 */
export function resolveSystemLocale(sources?: SystemLocaleSources): AppLocale {
  const osLocale = sources?.osLocale?.trim();
  if (osLocale) {
    return resolveLocaleTag(osLocale);
  }

  const navLanguages =
    sources?.navigatorLanguages !== undefined
      ? sources.navigatorLanguages
      : typeof navigator !== "undefined" && Array.isArray(navigator.languages)
        ? navigator.languages
        : null;

  if (navLanguages && navLanguages.length > 0) {
    const primary = navLanguages.find((entry) => typeof entry === "string" && entry.trim().length > 0);
    if (primary) {
      return resolveLocaleTag(primary);
    }
  }

  const navLanguage =
    sources?.navigatorLanguage !== undefined
      ? sources.navigatorLanguage
      : typeof navigator !== "undefined"
        ? navigator.language
        : null;

  if (navLanguage && navLanguage.trim()) {
    return resolveLocaleTag(navLanguage);
  }

  return DEFAULT_LOCALE;
}

export function isLocalePreference(value: unknown): value is LocalePreference {
  return value === "system" || value === "en" || value === "zh-CN";
}

export function readStoredLocalePreference(): LocalePreference {
  try {
    const raw = globalThis.localStorage?.getItem(LOCALE_STORAGE_KEY);
    if (isLocalePreference(raw)) {
      return raw;
    }
  } catch {
    // storage unavailable
  }
  return "system";
}

export function writeStoredLocalePreference(pref: LocalePreference): void {
  try {
    globalThis.localStorage?.setItem(LOCALE_STORAGE_KEY, pref);
  } catch {
    // ignore persistence failures
  }
}

export function applyDocumentLang(locale: AppLocale): void {
  if (typeof document === "undefined") {
    return;
  }
  if (document.documentElement.lang !== locale) {
    document.documentElement.lang = locale;
  }
}
