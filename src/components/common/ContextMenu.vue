<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, useId, watch, type Component } from "vue";
import { useI18n } from "@/i18n";

const { t } = useI18n();

export type ContextMenuEntry =
  | {
      type: "separator";
      id: string;
    }
  | {
      type?: "action";
      id: string;
      label: string;
      icon?: Component;
      shortcut?: string;
      disabled?: boolean;
      danger?: boolean;
      onSelect: () => void | Promise<void>;
    };

const props = defineProps<{
  ariaLabel?: string;
}>();

const menuId = `ctx-menu-${useId()}`;
const anchorRef = ref<HTMLSpanElement | null>(null);
const popoverRef = ref<HTMLDivElement | null>(null);
const groupRef = ref<HTMLDivElement | null>(null);

const items = ref<ContextMenuEntry[]>([]);
const lastPoint = ref<{ x: number; y: number }>({ x: 0, y: 0 });
const fallbackOpen = ref(false);

let restoreFocusEl: HTMLElement | null = null;
let skipFocusRestore = false;

const supportsNativePopover =
  typeof HTMLElement !== "undefined" && Object.hasOwn(HTMLElement.prototype, "popover");
const supportsNativeFocusgroup =
  typeof HTMLElement !== "undefined" && "focusGroup" in HTMLElement.prototype;

function supportsAnchorWithSource(): boolean {
  if (typeof CSS === "undefined" || typeof ToggleEvent === "undefined") {
    return false;
  }
  return (
    CSS.supports("position-area: block-end") &&
    "source" in ToggleEvent.prototype
  );
}

function getEnabledMenuButtons(): HTMLButtonElement[] {
  const group = groupRef.value;
  if (!group) {
    return [];
  }
  return Array.from(group.querySelectorAll<HTMLButtonElement>("button")).filter(
    (btn) => !btn.disabled && btn.getAttribute("aria-disabled") !== "true",
  );
}

function applyFocusgroupFallbackRoles() {
  if (supportsNativeFocusgroup) {
    return;
  }
  const group = groupRef.value;
  if (!group) {
    return;
  }
  group.setAttribute("role", "menu");
  for (const btn of group.querySelectorAll<HTMLButtonElement>("button:not([role])")) {
    btn.setAttribute("role", "menuitem");
  }
}

function positionWithViewportClamp() {
  const popover = popoverRef.value;
  if (!popover) {
    return;
  }
  const margin = 8;
  const rect = popover.getBoundingClientRect();
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  let left = lastPoint.value.x;
  let top = lastPoint.value.y;

  if (left + rect.width + margin > vw) {
    left = Math.max(margin, lastPoint.value.x - rect.width);
  }
  if (top + rect.height + margin > vh) {
    top = Math.max(margin, lastPoint.value.y - rect.height);
  }
  left = Math.min(Math.max(margin, left), Math.max(margin, vw - rect.width - margin));
  top = Math.min(Math.max(margin, top), Math.max(margin, vh - rect.height - margin));

  popover.style.left = `${Math.round(left)}px`;
  popover.style.top = `${Math.round(top)}px`;
}

function close(options?: { restoreFocus?: boolean }) {
  skipFocusRestore = options?.restoreFocus === false;
  const popover = popoverRef.value;
  if (!popover) {
    return;
  }
  if (supportsNativePopover) {
    if (popover.matches(":popover-open")) {
      popover.hidePopover();
    }
  } else {
    fallbackOpen.value = false;
    popover.classList.remove(":popover-open");
    handleClosedState();
  }
}

function handleClosedState() {
  const target = restoreFocusEl;
  restoreFocusEl = null;
  if (!skipFocusRestore && target && document.contains(target)) {
    target.focus({ preventScroll: true });
  }
  skipFocusRestore = false;
}

async function openAt(
  clientX: number,
  clientY: number,
  entries: ContextMenuEntry[],
  previousFocus?: HTMLElement | null,
) {
  const popover = popoverRef.value;
  const anchor = anchorRef.value;
  if (!popover || !anchor || entries.length === 0) {
    return;
  }

  // Collapse leading/trailing or duplicate separators cleanly
  const normalized: ContextMenuEntry[] = [];
  for (const entry of entries) {
    if (entry.type === "separator") {
      if (normalized.length === 0 || normalized[normalized.length - 1].type === "separator") {
        continue;
      }
    }
    normalized.push(entry);
  }
  while (normalized.length > 0 && normalized[normalized.length - 1].type === "separator") {
    normalized.pop();
  }
  if (normalized.length === 0) {
    return;
  }

  items.value = normalized;
  lastPoint.value = { x: clientX, y: clientY };
  restoreFocusEl = previousFocus ?? (document.activeElement as HTMLElement | null);
  skipFocusRestore = false;

  await nextTick();
  applyFocusgroupFallbackRoles();

  anchor.style.left = `${Math.round(clientX)}px`;
  anchor.style.top = `${Math.round(clientY)}px`;

  if (supportsNativePopover) {
    if (popover.matches(":popover-open")) {
      popover.hidePopover();
    }
    if (!supportsAnchorWithSource()) {
      popover.style.left = `${Math.round(clientX)}px`;
      popover.style.top = `${Math.round(clientY)}px`;
    } else {
      popover.style.removeProperty("left");
      popover.style.removeProperty("top");
    }
    try {
      (popover as unknown as { showPopover: (opts?: { source?: Element }) => void }).showPopover({
        source: anchor,
      });
    } catch {
      popover.showPopover();
    }
  } else {
    fallbackOpen.value = true;
    popover.classList.add(":popover-open");
    await nextTick();
    positionWithViewportClamp();
    const first = getEnabledMenuButtons()[0];
    first?.focus({ preventScroll: true });
  }
}

function handleToggle(event: Event) {
  const toggleEv = event as ToggleEvent;
  if (toggleEv.newState === "open") {
    if (!supportsAnchorWithSource()) {
      positionWithViewportClamp();
    }
    requestAnimationFrame(() => {
      const first = getEnabledMenuButtons()[0];
      first?.focus({ preventScroll: true });
    });
  } else {
    handleClosedState();
  }
}

function handleMenuKeydown(event: KeyboardEvent) {
  if (event.key === "Tab") {
    close({ restoreFocus: false });
    return;
  }
  if (event.key === "Escape" && !supportsNativePopover) {
    event.preventDefault();
    close({ restoreFocus: true });
    return;
  }

  if (
    !supportsNativeFocusgroup &&
    (event.key === "ArrowDown" ||
      event.key === "ArrowUp" ||
      event.key === "Home" ||
      event.key === "End")
  ) {
    const buttons = getEnabledMenuButtons();
    if (buttons.length === 0) {
      return;
    }
    const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
    let nextIdx = 0;
    if (event.key === "Home") {
      nextIdx = 0;
    } else if (event.key === "End") {
      nextIdx = buttons.length - 1;
    } else if (current < 0) {
      nextIdx = event.key === "ArrowUp" ? buttons.length - 1 : 0;
    } else {
      const delta = event.key === "ArrowUp" ? -1 : 1;
      nextIdx = (current + delta + buttons.length) % buttons.length;
    }
    event.preventDefault();
    event.stopImmediatePropagation();
    buttons[nextIdx].focus({ preventScroll: true });
  }
}

function handleItemPointerMove(event: PointerEvent) {
  const btn = event.currentTarget as HTMLButtonElement | null;
  if (!btn || btn.disabled) {
    return;
  }
  if (document.activeElement !== btn) {
    btn.focus({ preventScroll: true });
  }
}

async function handleActivate(entry: Extract<ContextMenuEntry, { label: string }>) {
  if (entry.disabled) {
    return;
  }
  // Close popover before invoking action so modal dialogs or focus changes inside the action
  // are never overwritten by focus restoration.
  close({ restoreFocus: false });
  await entry.onSelect();
}

function handleDocumentPointerDown(event: PointerEvent) {
  if (supportsNativePopover || !fallbackOpen.value) {
    return;
  }
  const popover = popoverRef.value;
  if (popover && !popover.contains(event.target as Node)) {
    close({ restoreFocus: false });
  }
}

function handleDocumentFocusIn(event: FocusEvent) {
  const popover = popoverRef.value;
  if (!popover) {
    return;
  }
  const open = supportsNativePopover ? popover.matches(":popover-open") : fallbackOpen.value;
  if (open && !popover.contains(event.target as Node)) {
    close({ restoreFocus: false });
  }
}

watch(items, async () => {
  await nextTick();
  applyFocusgroupFallbackRoles();
});

onMounted(() => {
  applyFocusgroupFallbackRoles();
  document.addEventListener("pointerdown", handleDocumentPointerDown, true);
  document.addEventListener("focusin", handleDocumentFocusIn);
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", handleDocumentPointerDown, true);
  document.removeEventListener("focusin", handleDocumentFocusIn);
});

defineExpose({
  openAt,
  close,
});
</script>

<template>
  <span ref="anchorRef" class="ctx-menu-anchor" aria-hidden="true" />
  <div
    :id="menuId"
    ref="popoverRef"
    popover="auto"
    class="ctx-menu-popover"
    @toggle="handleToggle"
    @contextmenu.prevent
  >
    <div
      ref="groupRef"
      focusgroup="menu nomemory"
      :aria-label="props.ariaLabel || t('common.contextMenu')"
      class="ctx-menu-list"
      @keydown="handleMenuKeydown"
    >
      <template v-for="entry in items" :key="entry.id">
        <hr v-if="entry.type === 'separator'" />
        <button
          v-else
          type="button"
          :disabled="entry.disabled"
          :class="{ 'is-danger': entry.danger }"
          @pointermove="handleItemPointerMove"
          @click="handleActivate(entry)"
        >
          <span class="ctx-menu-icon" aria-hidden="true">
            <component :is="entry.icon" v-if="entry.icon" />
          </span>
          <span class="ctx-menu-label">{{ entry.label }}</span>
          <span v-if="entry.shortcut" class="ctx-menu-hint" aria-hidden="true">
            {{ entry.shortcut }}
          </span>
        </button>
      </template>
    </div>
  </div>
</template>

<style scoped>
/* The menu must always fit on screen (phones, landscape phones, short
   windows): cap its height to the viewport / the side it opens on and
   scroll inside. Harmless on desktop where menus are short. */
.ctx-menu-popover[popover] {
  max-block-size: calc(100dvh - 16px);
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
}

@supports (position-area: block-end) {
  @media (max-width: 768px), (max-height: 600px) {
    .ctx-menu-popover[popover] {
      /* Small screens: open towards the side with more room and never
         exceed it (desktop keeps the default flip behaviour). */
      position-try-order: most-block-size;
      max-block-size: min(calc(100% - 8px), calc(100dvh - 16px));
    }
  }
}

/* Phones: wrap long labels instead of truncating them and drop
   keyboard-shortcut hints that only steal width. */
@media (max-width: 768px) {
  .ctx-menu-popover[popover] {
    min-inline-size: min(240px, calc(100vw - 16px));
  }

  .ctx-menu-popover .ctx-menu-list > button {
    white-space: normal;
    line-height: 1.35;
  }

  .ctx-menu-label {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .ctx-menu-hint {
    display: none;
  }
}
</style>
