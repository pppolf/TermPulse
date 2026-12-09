import { afterEach, describe, expect, it } from "vitest";
import {
  activeLocale,
  detectedSystemLocale,
  localePreference,
  setLocalePreference,
  setOsSystemLocale,
  t,
  toggleQuickLocale,
} from "@/i18n";
import {
  DEFAULT_LOCALE,
  normalizeLocaleTag,
  resolveLocaleTag,
  resolveSystemLocale,
} from "@/i18n/locale";
import { enMessages, type MessageKey } from "@/i18n/messages/en";
import { zhCNMessages } from "@/i18n/messages/zh-CN";

const CJK_RE = /[\u4e00-\u9fff]/;
// Match single-brace i18n interpolation placeholders like `{count}`, ignoring literal snippet tokens like `{{var}}`.
const PLACEHOLDER_RE = /(?<!\{)\{([a-zA-Z0-9_]+)\}(?!\})/g;

function extractPlaceholders(template: string): string[] {
  const vars = new Set<string>();
  for (const match of template.matchAll(PLACEHOLDER_RE)) {
    vars.add(match[1]);
  }
  return [...vars].sort();
}

describe("locale detection and normalization", () => {
  it("normalizes POSIX and BCP-47 locale tags", () => {
    expect(normalizeLocaleTag("zh_CN.UTF-8")).toBe("zh-cn");
    expect(normalizeLocaleTag("zh_TW.UTF-8@euro")).toBe("zh-tw");
    expect(normalizeLocaleTag("en_US.utf8")).toBe("en-us");
    expect(normalizeLocaleTag("zh_CN:en_US")).toBe("zh-cn");
    expect(normalizeLocaleTag("C.UTF-8")).toBe("c");
    expect(normalizeLocaleTag("POSIX")).toBe("posix");
    expect(normalizeLocaleTag("  ")).toBe("");
    expect(normalizeLocaleTag(null)).toBe("");
  });

  it("maps Chinese locales to zh-CN and everything else to en", () => {
    expect(resolveLocaleTag("zh")).toBe("zh-CN");
    expect(resolveLocaleTag("zh-CN")).toBe("zh-CN");
    expect(resolveLocaleTag("zh_CN.UTF-8")).toBe("zh-CN");
    expect(resolveLocaleTag("zh-Hans-CN")).toBe("zh-CN");
    expect(resolveLocaleTag("zh-TW")).toBe("zh-CN");
    expect(resolveLocaleTag("zh-HK")).toBe("zh-CN");

    expect(resolveLocaleTag("en")).toBe("en");
    expect(resolveLocaleTag("en_US.UTF-8")).toBe("en");
    expect(resolveLocaleTag("en-GB")).toBe("en");
    expect(resolveLocaleTag("ja_JP.UTF-8")).toBe("en");
    expect(resolveLocaleTag("de_DE.UTF-8")).toBe("en");
    expect(resolveLocaleTag("fr-FR")).toBe("en");
    expect(resolveLocaleTag("C")).toBe("en");
    expect(resolveLocaleTag("C.UTF-8")).toBe("en");
    expect(resolveLocaleTag("POSIX")).toBe("en");
    expect(resolveLocaleTag("")).toBe("en");
    expect(resolveLocaleTag(undefined)).toBe("en");
  });

  it("prefers OS locale over browser navigator languages and defaults to en", () => {
    expect(
      resolveSystemLocale({ osLocale: "en_US.UTF-8", navigatorLanguages: ["zh-CN"] }),
    ).toBe("en");
    expect(
      resolveSystemLocale({ osLocale: "zh_CN.UTF-8", navigatorLanguages: ["en-US"] }),
    ).toBe("zh-CN");
    // Explicit POSIX C / C.UTF-8 OS locale must still resolve to English
    expect(
      resolveSystemLocale({ osLocale: "C.UTF-8", navigatorLanguages: ["zh-CN"] }),
    ).toBe("en");
    expect(
      resolveSystemLocale({ osLocale: "C", navigatorLanguages: ["zh-CN"] }),
    ).toBe("en");
    expect(
      resolveSystemLocale({
        osLocale: null,
        navigatorLanguages: ["ja-JP", "zh-CN"],
        navigatorLanguage: "zh-CN",
      }),
    ).toBe("en");
    expect(
      resolveSystemLocale({
        osLocale: null,
        navigatorLanguages: ["zh-Hans-CN", "en-US"],
        navigatorLanguage: "en-US",
      }),
    ).toBe("zh-CN");
    expect(
      resolveSystemLocale({
        osLocale: null,
        navigatorLanguages: [],
        navigatorLanguage: null,
      }),
    ).toBe(DEFAULT_LOCALE);
  });
});

describe("reactive i18n runtime", () => {
  afterEach(() => {
    setOsSystemLocale(null);
    setLocalePreference("system");
  });

  it("follows system locale by default and reacts to OS locale updates", () => {
    setLocalePreference("system");

    setOsSystemLocale("en_US.UTF-8");
    expect(detectedSystemLocale.value).toBe("en");
    expect(activeLocale.value).toBe("en");
    expect(t("app.welcome.title")).toBe("Welcome to TermPulse");

    setOsSystemLocale("zh_CN.UTF-8");
    expect(detectedSystemLocale.value).toBe("zh-CN");
    expect(activeLocale.value).toBe("zh-CN");
    expect(t("app.welcome.title")).toBe("欢迎使用 TermPulse");

    setOsSystemLocale("de_DE.UTF-8");
    expect(detectedSystemLocale.value).toBe("en");
    expect(activeLocale.value).toBe("en");

    setOsSystemLocale("C.UTF-8");
    expect(detectedSystemLocale.value).toBe("en");
    expect(activeLocale.value).toBe("en");
  });

  it("supports explicit switching, quick toggle, and placeholder interpolation", () => {
    setLocalePreference("zh-CN");
    expect(localePreference.value).toBe("zh-CN");
    expect(activeLocale.value).toBe("zh-CN");
    expect(t("sftp.itemCount", { count: 12 })).toBe("12 项");

    toggleQuickLocale();
    expect(localePreference.value).toBe("en");
    expect(activeLocale.value).toBe("en");
    expect(t("sftp.itemCount", { count: 12 })).toBe("12 items");

    toggleQuickLocale();
    expect(activeLocale.value).toBe("zh-CN");
  });
});

describe("message catalog integrity", () => {
  const enKeys = Object.keys(enMessages) as MessageKey[];
  const zhKeys = Object.keys(zhCNMessages) as MessageKey[];

  it("maintains exact key parity between English and Chinese catalogs", () => {
    expect([...zhKeys].sort()).toEqual([...enKeys].sort());
  });

  it("has non-empty strings and matching placeholders for every key", () => {
    for (const key of enKeys) {
      const enVal = enMessages[key];
      const zhVal = zhCNMessages[key];
      expect(enVal.trim().length, `empty en value for ${key}`).toBeGreaterThan(0);
      expect(zhVal.trim().length, `empty zh-CN value for ${key}`).toBeGreaterThan(0);
      expect(
        extractPlaceholders(zhVal),
        `placeholder mismatch for ${key}`,
      ).toEqual(extractPlaceholders(enVal));
    }
  });

  it("keeps English catalog free of unexpected CJK characters", () => {
    const allowedChineseInEn = new Set<MessageKey>([
      "lang.zh-CN",
      "app.palette.langZhTitle",
    ]);
    for (const key of enKeys) {
      if (allowedChineseInEn.has(key)) {
        continue;
      }
      expect(
        CJK_RE.test(enMessages[key]),
        `unexpected CJK in enMessages["${key}"]: ${enMessages[key]}`,
      ).toBe(false);
    }
  });
});
