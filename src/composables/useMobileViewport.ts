import { onBeforeUnmount, onMounted, ref } from "vue";
import {
  NATIVE_KEYBOARD_EVENT,
  parseNativeKeyboardState,
  readNativeKeyboardState,
  type NativeKeyboardState,
} from "@/api/mobile";

export const MOBILE_BREAKPOINT_PX = 768;
/** Touch screens this short are phones in landscape: keep the phone layout. */
export const MOBILE_LANDSCAPE_MAX_HEIGHT_PX = 540;
/**
 * Keep in sync with the `@media` blocks in `styles/components.css` that target
 * phones (portrait by width, landscape by short coarse-pointer viewport).
 */
export const MOBILE_MEDIA_QUERY = `(max-width: ${MOBILE_BREAKPOINT_PX}px), (pointer: coarse) and (max-height: ${MOBILE_LANDSCAPE_MAX_HEIGHT_PX}px)`;

function matchesMobileLayout(): boolean {
  if (typeof window === "undefined") {
    return false;
  }
  if (typeof window.matchMedia === "function") {
    return window.matchMedia(MOBILE_MEDIA_QUERY).matches;
  }
  return window.innerWidth <= MOBILE_BREAKPOINT_PX;
}

/**
 * Tracks responsive phone/tablet form factor, coarse touch pointers,
 * online/offline connectivity, and soft-keyboard viewport geometry via
 * `window.visualViewport` (critical on iOS WKWebView & Android WebView).
 */
export function useMobileViewport() {
  const isMobileLayout = ref(matchesMobileLayout());
  const isCoarsePointer = ref(
    typeof window !== "undefined"
      ? Boolean(window.matchMedia?.("(pointer: coarse)").matches)
      : false,
  );
  const isKeyboardOpen = ref(false);
  const keyboardInset = ref(0);
  const isOffline = ref(
    typeof navigator !== "undefined" ? navigator.onLine === false : false,
  );

  let widthMql: MediaQueryList | null = null;
  let pointerMql: MediaQueryList | null = null;
  // Tallest layout viewport seen at the current width (i.e. without a keyboard).
  let baselineHeight = 0;
  let baselineWidth = 0;
  // Authoritative IME state pushed by the Android host (null elsewhere).
  let nativeKeyboard: NativeKeyboardState | null = null;

  function isEditableFocused(): boolean {
    const el = document.activeElement as HTMLElement | null;
    if (!el || el === document.body) {
      return false;
    }
    if (el.isContentEditable) {
      return true;
    }
    if (el instanceof HTMLTextAreaElement) {
      return !el.readOnly;
    }
    if (el instanceof HTMLInputElement) {
      return !el.readOnly && !/^(button|checkbox|radio|range|color|file|submit|reset|image)$/i.test(el.type);
    }
    return false;
  }

  function applyViewportMetrics() {
    if (typeof window === "undefined") {
      return;
    }
    const root = document.documentElement;
    const vv = window.visualViewport;
    const layoutH = window.innerHeight;
    const layoutW = window.innerWidth;

    if (layoutW !== baselineWidth) {
      baselineWidth = layoutW;
      baselineHeight = 0;
    }
    baselineHeight = Math.max(baselineHeight, layoutH);

    let kbOpen = false;
    let inset = 0;
    if (nativeKeyboard) {
      // The Android host already shrank the WebView above the IME.
      kbOpen = nativeKeyboard.visible;
    } else if (vv) {
      // Keyboard overlaying the layout viewport (iOS / overlays-content) …
      const overlay = Math.max(0, Math.round(layoutH - vv.height - vv.offsetTop));
      // … or the whole WebView being resized (Android adjustResize / resizes-content).
      const resized = Math.max(0, Math.round(baselineHeight - layoutH));
      kbOpen = (overlay >= 110 || resized >= 110) && isEditableFocused();
      inset = kbOpen ? overlay : 0;
    }
    kbOpen = kbOpen && isMobileLayout.value;

    isKeyboardOpen.value = kbOpen;
    keyboardInset.value = kbOpen ? inset : 0;

    if (isMobileLayout.value && vv) {
      root.style.setProperty("--app-vh", `${Math.round(vv.height)}px`);
      root.style.setProperty("--kb-inset", `${keyboardInset.value}px`);
    } else {
      root.style.removeProperty("--app-vh");
      root.style.setProperty("--kb-inset", "0px");
    }
  }

  function handleNativeKeyboard(event: Event) {
    const next = parseNativeKeyboardState((event as CustomEvent).detail);
    if (next) {
      nativeKeyboard = next;
      applyViewportMetrics();
    }
  }

  function handleFocusChange() {
    // Focus moves do not always fire a resize; re-evaluate shortly after.
    window.setTimeout(applyViewportMetrics, 50);
  }

  function syncMediaQueries() {
    if (widthMql) {
      isMobileLayout.value = widthMql.matches;
    }
    if (pointerMql) {
      isCoarsePointer.value = pointerMql.matches;
    }
    applyViewportMetrics();
  }

  function handleOnline() {
    isOffline.value = false;
  }

  function handleOffline() {
    isOffline.value = true;
  }

  function handleOrientationChange() {
    baselineHeight = 0;
    applyViewportMetrics();
  }

  onMounted(() => {
    if (typeof window === "undefined") {
      return;
    }
    widthMql = window.matchMedia(MOBILE_MEDIA_QUERY);
    pointerMql = window.matchMedia("(pointer: coarse)");
    nativeKeyboard = readNativeKeyboardState();
    syncMediaQueries();

    widthMql.addEventListener("change", syncMediaQueries);
    pointerMql.addEventListener("change", syncMediaQueries);
    window.addEventListener("resize", applyViewportMetrics);
    window.addEventListener("orientationchange", handleOrientationChange);
    window.addEventListener("online", handleOnline);
    window.addEventListener("offline", handleOffline);
    window.addEventListener(NATIVE_KEYBOARD_EVENT, handleNativeKeyboard);
    document.addEventListener("focusin", handleFocusChange);
    document.addEventListener("focusout", handleFocusChange);
    window.visualViewport?.addEventListener("resize", applyViewportMetrics);
    window.visualViewport?.addEventListener("scroll", applyViewportMetrics);
  });

  onBeforeUnmount(() => {
    if (typeof window === "undefined") {
      return;
    }
    widthMql?.removeEventListener("change", syncMediaQueries);
    pointerMql?.removeEventListener("change", syncMediaQueries);
    window.removeEventListener("resize", applyViewportMetrics);
    window.removeEventListener("orientationchange", handleOrientationChange);
    window.removeEventListener("online", handleOnline);
    window.removeEventListener("offline", handleOffline);
    window.removeEventListener(NATIVE_KEYBOARD_EVENT, handleNativeKeyboard);
    document.removeEventListener("focusin", handleFocusChange);
    document.removeEventListener("focusout", handleFocusChange);
    window.visualViewport?.removeEventListener("resize", applyViewportMetrics);
    window.visualViewport?.removeEventListener("scroll", applyViewportMetrics);
    document.documentElement.style.removeProperty("--app-vh");
    document.documentElement.style.removeProperty("--kb-inset");
  });

  return {
    isMobileLayout,
    isCoarsePointer,
    isKeyboardOpen,
    keyboardInset,
    isOffline,
  };
}
