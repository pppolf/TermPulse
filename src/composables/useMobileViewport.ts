import { onBeforeUnmount, onMounted, ref } from "vue";

export const MOBILE_BREAKPOINT_PX = 768;

/**
 * Tracks responsive phone/tablet form factor, coarse touch pointers,
 * online/offline connectivity, and soft-keyboard viewport geometry via
 * `window.visualViewport` (critical on iOS WKWebView & Android WebView).
 */
export function useMobileViewport() {
  const isMobileLayout = ref(
    typeof window !== "undefined" ? window.innerWidth <= MOBILE_BREAKPOINT_PX : false,
  );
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
  let baselineHeight = 0;

  function applyViewportMetrics() {
    if (typeof window === "undefined") {
      return;
    }
    const root = document.documentElement;
    const vv = window.visualViewport;
    const layoutH = window.innerHeight;

    if (!vv) {
      isKeyboardOpen.value = false;
      keyboardInset.value = 0;
      root.style.removeProperty("--app-vh");
      root.style.setProperty("--kb-inset", "0px");
      return;
    }

    // Track the tallest layout viewport observed in the current orientation
    if (layoutH > baselineHeight || Math.abs(layoutH - baselineHeight) > 320) {
      baselineHeight = layoutH;
    }
    const visualH = Math.round(vv.height);
    const shrink = Math.max(0, Math.round(layoutH - vv.height - vv.offsetTop));
    const kbOpen = isMobileLayout.value && shrink >= 110;

    isKeyboardOpen.value = kbOpen;
    keyboardInset.value = kbOpen ? shrink : 0;

    if (isMobileLayout.value) {
      root.style.setProperty("--app-vh", `${visualH}px`);
      root.style.setProperty("--kb-inset", `${keyboardInset.value}px`);
    } else {
      root.style.removeProperty("--app-vh");
      root.style.setProperty("--kb-inset", "0px");
    }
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
    widthMql = window.matchMedia(`(max-width: ${MOBILE_BREAKPOINT_PX}px)`);
    pointerMql = window.matchMedia("(pointer: coarse)");
    syncMediaQueries();

    widthMql.addEventListener("change", syncMediaQueries);
    pointerMql.addEventListener("change", syncMediaQueries);
    window.addEventListener("resize", applyViewportMetrics);
    window.addEventListener("orientationchange", handleOrientationChange);
    window.addEventListener("online", handleOnline);
    window.addEventListener("offline", handleOffline);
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
