<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Command,
  Lock,
} from "@lucide/vue";
import type { MobileAuxKeyId, ModifierMode } from "@/utils/mobileKeys";
import { useI18n } from "@/i18n";

const { t } = useI18n();

const props = withDefaults(
  defineProps<{
    ctrlMode: ModifierMode;
    altMode: ModifierMode;
    commandBarOpen: boolean;
    disabled?: boolean;
  }>(),
  {
    disabled: false,
  },
);

const emit = defineEmits<{
  keyPress: [key: MobileAuxKeyId];
  toggleCtrl: [lock: boolean];
  toggleAlt: [lock: boolean];
  toggleCommandBar: [];
}>();

let lastCtrlTapAt = 0;
let lastAltTapAt = 0;
let repeatDelayTimer: ReturnType<typeof setTimeout> | null = null;
let repeatIntervalTimer: ReturnType<typeof setInterval> | null = null;
const activeRepeatKey = ref<MobileAuxKeyId | null>(null);

function stopRepeat() {
  if (repeatDelayTimer) {
    clearTimeout(repeatDelayTimer);
    repeatDelayTimer = null;
  }
  if (repeatIntervalTimer) {
    clearInterval(repeatIntervalTimer);
    repeatIntervalTimer = null;
  }
  activeRepeatKey.value = null;
}

onBeforeUnmount(() => {
  stopRepeat();
});

function handleCtrlDown(event: PointerEvent) {
  event.preventDefault();
  if (props.disabled) {
    return;
  }
  const now = Date.now();
  const isDoubleTap = now - lastCtrlTapAt < 340;
  lastCtrlTapAt = isDoubleTap ? 0 : now;
  emit("toggleCtrl", isDoubleTap);
}

function handleAltDown(event: PointerEvent) {
  event.preventDefault();
  if (props.disabled) {
    return;
  }
  const now = Date.now();
  const isDoubleTap = now - lastAltTapAt < 340;
  lastAltTapAt = isDoubleTap ? 0 : now;
  emit("toggleAlt", isDoubleTap);
}

function handleKeyDown(key: MobileAuxKeyId, repeatable: boolean, event: PointerEvent) {
  event.preventDefault();
  if (props.disabled) {
    return;
  }
  stopRepeat();
  emit("keyPress", key);
  if (!repeatable) {
    return;
  }
  activeRepeatKey.value = key;
  repeatDelayTimer = setTimeout(() => {
    repeatIntervalTimer = setInterval(() => {
      if (!props.disabled) {
        emit("keyPress", key);
      } else {
        stopRepeat();
      }
    }, 80);
  }, 360);
}

function handleToggleCommandBar(event: PointerEvent) {
  event.preventDefault();
  emit("toggleCommandBar");
}
</script>

<template>
  <div
    class="mobile-aux-bar"
    role="toolbar"
    :aria-label="t('mobileAux.toolbarAria')"
    @pointerup="stopRepeat"
    @pointercancel="stopRepeat"
    @pointerleave="stopRepeat"
  >
    <div class="aux-scroll">
      <button
        type="button"
        class="aux-key"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.sendEsc')"
        @pointerdown="handleKeyDown('esc', false, $event)"
      >
        Esc
      </button>

      <button
        type="button"
        class="aux-key aux-mod"
        :class="{
          'is-oneshot': props.ctrlMode === 'oneshot',
          'is-locked': props.ctrlMode === 'locked',
        }"
        :disabled="props.disabled"
        :aria-pressed="props.ctrlMode !== 'off'"
        :aria-label="
          props.ctrlMode === 'locked'
            ? t('mobileAux.ctrlLocked')
            : props.ctrlMode === 'oneshot'
              ? t('mobileAux.ctrlOneshot')
              : t('mobileAux.ctrlOff')
        "
        :title="t('mobileAux.ctrlTitle')"
        @pointerdown="handleCtrlDown"
      >
        <span>Ctrl</span>
        <Lock v-if="props.ctrlMode === 'locked'" class="mod-lock-ico" aria-hidden="true" />
        <span v-else-if="props.ctrlMode === 'oneshot'" class="mod-dot" aria-hidden="true" />
      </button>

      <button
        type="button"
        class="aux-key"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.sendTab')"
        @pointerdown="handleKeyDown('tab', false, $event)"
      >
        Tab
      </button>

      <button
        type="button"
        class="aux-key aux-danger"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.sendCtrlCAria')"
        :title="t('mobileAux.sendCtrlCTitle')"
        @pointerdown="handleKeyDown('ctrl_c', false, $event)"
      >
        ^C
      </button>

      <span class="aux-sep" aria-hidden="true" />

      <button
        type="button"
        class="aux-key aux-arrow"
        :class="{ 'is-repeating': activeRepeatKey === 'left' }"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.arrowLeft')"
        @pointerdown="handleKeyDown('left', true, $event)"
      >
        <ArrowLeft aria-hidden="true" />
      </button>
      <button
        type="button"
        class="aux-key aux-arrow"
        :class="{ 'is-repeating': activeRepeatKey === 'right' }"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.arrowRight')"
        @pointerdown="handleKeyDown('right', true, $event)"
      >
        <ArrowRight aria-hidden="true" />
      </button>
      <button
        type="button"
        class="aux-key aux-arrow"
        :class="{ 'is-repeating': activeRepeatKey === 'up' }"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.arrowUp')"
        @pointerdown="handleKeyDown('up', true, $event)"
      >
        <ArrowUp aria-hidden="true" />
      </button>
      <button
        type="button"
        class="aux-key aux-arrow"
        :class="{ 'is-repeating': activeRepeatKey === 'down' }"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.arrowDown')"
        @pointerdown="handleKeyDown('down', true, $event)"
      >
        <ArrowDown aria-hidden="true" />
      </button>

      <span class="aux-sep" aria-hidden="true" />

      <button
        type="button"
        class="aux-key aux-mod"
        :class="{
          'is-oneshot': props.altMode === 'oneshot',
          'is-locked': props.altMode === 'locked',
        }"
        :disabled="props.disabled"
        :aria-pressed="props.altMode !== 'off'"
        :aria-label="t('mobileAux.altAria')"
        @pointerdown="handleAltDown"
      >
        <span>Alt</span>
        <Lock v-if="props.altMode === 'locked'" class="mod-lock-ico" aria-hidden="true" />
        <span v-else-if="props.altMode === 'oneshot'" class="mod-dot" aria-hidden="true" />
      </button>

      <button
        type="button"
        class="aux-key aux-sym"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.symPipe')"
        @pointerdown="handleKeyDown('pipe', false, $event)"
      >
        |
      </button>
      <button
        type="button"
        class="aux-key aux-sym"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.symSlash')"
        @pointerdown="handleKeyDown('slash', false, $event)"
      >
        /
      </button>
      <button
        type="button"
        class="aux-key aux-sym"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.symDash')"
        @pointerdown="handleKeyDown('dash', false, $event)"
      >
        -
      </button>
      <button
        type="button"
        class="aux-key aux-sym"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.symTilde')"
        @pointerdown="handleKeyDown('tilde', false, $event)"
      >
        ~
      </button>
      <button
        type="button"
        class="aux-key"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.homeKey')"
        @pointerdown="handleKeyDown('home', false, $event)"
      >
        Home
      </button>
      <button
        type="button"
        class="aux-key"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.endKey')"
        @pointerdown="handleKeyDown('end', false, $event)"
      >
        End
      </button>
      <button
        type="button"
        class="aux-key"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.pgUp')"
        @pointerdown="handleKeyDown('pgup', false, $event)"
      >
        PgUp
      </button>
      <button
        type="button"
        class="aux-key"
        :disabled="props.disabled"
        :aria-label="t('mobileAux.pgDn')"
        @pointerdown="handleKeyDown('pgdn', false, $event)"
      >
        PgDn
      </button>
    </div>

    <div class="aux-pin">
      <button
        type="button"
        class="aux-key aux-cmd-toggle"
        :class="{ 'is-active': props.commandBarOpen }"
        :aria-pressed="props.commandBarOpen"
        :aria-label="props.commandBarOpen ? t('mobileAux.cmdBarCollapse') : t('mobileAux.cmdBarExpand')"
        :title="t('mobileAux.cmdBarTitle')"
        @pointerdown="handleToggleCommandBar"
      >
        <Command aria-hidden="true" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.mobile-aux-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px max(8px, var(--safe-right)) 5px max(8px, var(--safe-left));
  background: var(--bg-page);
  border-top: 1px solid var(--border-color);
  flex: none;
  user-select: none;
  touch-action: manipulation;
}

.aux-scroll {
  display: flex;
  align-items: center;
  gap: 5px;
  flex: 1 1 auto;
  min-width: 0;
  overflow-x: auto;
  overscroll-behavior-x: contain;
  scrollbar-width: none;
  -webkit-overflow-scrolling: touch;
}

.aux-scroll::-webkit-scrollbar {
  display: none;
}

.aux-pin {
  flex: none;
  display: flex;
  align-items: center;
  padding-inline-start: 6px;
  border-inline-start: 1px solid var(--border-subtle);
}

.aux-key {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 3px;
  flex: none;
  min-width: 40px;
  height: 36px;
  padding: 0 10px;
  border: 1px solid var(--border-color);
  border-bottom-width: 2px;
  border-radius: var(--radius-sm);
  background: var(--bg-elevated);
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: 12.5px;
  font-weight: 600;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  touch-action: manipulation;
  transition:
    background-color var(--dur-fast) var(--ease-out),
    border-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out),
    transform 60ms ease-out;
}

.aux-key:active:not(:disabled),
.aux-key.is-repeating {
  transform: translateY(1px);
  background: var(--bg-active);
}

.aux-key:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.aux-key > svg {
  width: 15px;
  height: 15px;
}

.aux-arrow {
  min-width: 38px;
  padding: 0 8px;
}

.aux-sym {
  min-width: 36px;
  padding: 0 8px;
  font-size: 14px;
}

.aux-danger {
  color: var(--danger);
  border-color: color-mix(in srgb, var(--danger) 35%, var(--border-color));
  background: color-mix(in srgb, var(--danger-bg) 70%, var(--bg-elevated));
}

.aux-mod.is-oneshot {
  border-color: var(--accent);
  background: var(--accent-soft-strong);
  color: var(--accent);
}

.aux-mod.is-locked {
  border-color: var(--accent-solid);
  background: var(--accent-solid);
  color: var(--accent-contrast);
}

.mod-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

.mod-lock-ico {
  width: 11px !important;
  height: 11px !important;
}

.aux-sep {
  flex: none;
  width: 1px;
  height: 18px;
  margin: 0 1px;
  background: var(--border-subtle);
}

.aux-cmd-toggle {
  min-width: 40px;
  padding: 0;
  color: var(--text-muted);
}

.aux-cmd-toggle.is-active {
  border-color: color-mix(in srgb, var(--accent) 50%, var(--border-color));
  background: var(--accent-soft);
  color: var(--accent);
}

@media (pointer: coarse) {
  .aux-key {
    min-width: 44px;
    height: 40px;
  }

  .aux-arrow,
  .aux-sym {
    min-width: 42px;
  }
}

@media (pointer: coarse) and (max-height: 540px) {
  .mobile-aux-bar {
    padding-block: 3px;
  }

  .aux-key {
    height: 34px;
  }
}
</style>
