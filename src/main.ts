import { createApp } from "vue";
import { createPinia } from "pinia";
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "./styles/tokens.css";
import "./styles/components.css";
import { initLocale } from "./i18n";
import App from "./App.vue";

/**
 * Suppresses native browser chrome behaviors (right-click "Back/Reload/Print/Inspect"
 * context menu and accidental browser reload/navigation/save-page shortcuts) so the
 * Tauri WebView behaves like a native desktop SSH app across Windows, macOS, and Linux,
 * while preserving terminal Ctrl+R / Ctrl+P inside `.xterm`.
 */
function installDesktopWebviewGuards() {
  if (typeof document === "undefined" || typeof window === "undefined") {
    return;
  }

  document.addEventListener("contextmenu", (event) => {
    event.preventDefault();
  });

  window.addEventListener("keydown", (event) => {
    const key = event.key.toLowerCase();
    const target = event.target as HTMLElement | null;
    const insideTerminal = Boolean(target?.closest(".xterm"));

    // Block browser refresh & history navigation that would tear down live SSH sessions
    if (
      event.key === "F5" ||
      (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight"))
    ) {
      event.preventDefault();
      return;
    }

    // Outside xterm, also block browser reload (Ctrl+R), print (Ctrl+P), and save-page (Ctrl+S)
    if (!insideTerminal && (event.ctrlKey || event.metaKey)) {
      if (key === "r" || key === "p" || key === "s") {
        event.preventDefault();
      }
    }
  });
}

installDesktopWebviewGuards();

// Pre-load the bundled UI / terminal fonts so xterm measures glyphs correctly
// on first open. Never block startup for long if fonts are unavailable.
async function preloadFonts() {
  if (typeof document === "undefined" || !document.fonts) {
    return;
  }
  const loads = Promise.all([
    document.fonts.load('400 13px "Inter Variable"'),
    document.fonts.load('400 14px "JetBrains Mono Variable"'),
    document.fonts.load('700 14px "JetBrains Mono Variable"'),
  ]).catch(() => undefined);
  await Promise.race([loads, new Promise((r) => setTimeout(r, 600))]);
}

void Promise.allSettled([preloadFonts(), initLocale()]).finally(() => {
  const app = createApp(App);
  app.use(createPinia());
  app.mount("#app");
});
