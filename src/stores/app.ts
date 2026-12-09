import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import { fetchHealthStatus, type HealthStatus } from "@/api/health";
import {
  activeLocale,
  detectedSystemLocale,
  setLocalePreference,
  useI18n,
  type LocalePreference,
} from "@/i18n";

export type AppearanceMode = "dark" | "light" | "system";

const APPEARANCE_KEY = "termpulse.appearance";

function readStoredAppearance(): AppearanceMode {
  try {
    const raw = globalThis.localStorage?.getItem(APPEARANCE_KEY);
    if (raw === "dark" || raw === "light" || raw === "system") {
      return raw;
    }
  } catch {
    // storage unavailable
  }
  // Terminal-first product: default to the dark UI.
  return "dark";
}

/** Apply the chosen appearance to <html data-theme>. */
export function applyAppearance(mode: AppearanceMode) {
  if (typeof document === "undefined") {
    return;
  }
  const root = document.documentElement;
  const current = root.getAttribute("data-theme");
  const next = mode === "system" ? null : mode;
  if (current === next) {
    return;
  }

  // Suspend transitions for the swap so every surface flips in the same frame
  // (otherwise transitioned backgrounds visibly lag behind text colors).
  const freeze = document.createElement("style");
  freeze.textContent =
    "*,*::before,*::after{transition:none!important;animation-duration:0s!important}";
  document.head.appendChild(freeze);

  if (next === null) {
    root.removeAttribute("data-theme");
  } else {
    root.setAttribute("data-theme", next);
  }

  // Force a style flush, then restore transitions in the next task.
  void getComputedStyle(root).backgroundColor;
  setTimeout(() => freeze.remove(), 30);
}

export const useAppStore = defineStore("app", () => {
  const health = ref<HealthStatus | null>(null);
  const errorMessage = ref<string | null>(null);
  const appearance = ref<AppearanceMode>(readStoredAppearance());
  const { localePreference: rawLocalePreference } = useI18n();
  const localePreference = computed<LocalePreference>({
    get: () => rawLocalePreference.value,
    set: (next) => setLocalePreference(next),
  });
  const locale = computed(() => activeLocale.value);
  const systemLocale = computed(() => detectedSystemLocale.value);

  applyAppearance(appearance.value);

  watch(appearance, (mode) => {
    applyAppearance(mode);
    try {
      globalThis.localStorage?.setItem(APPEARANCE_KEY, mode);
    } catch {
      // ignore persistence failures
    }
  });

  async function initHealth() {
    try {
      errorMessage.value = null;
      health.value = await fetchHealthStatus();
    } catch (err) {
      errorMessage.value = err instanceof Error ? err.message : String(err);
    }
  }

  return {
    health,
    errorMessage,
    appearance,
    localePreference,
    locale,
    systemLocale,
    initHealth,
  };
});
