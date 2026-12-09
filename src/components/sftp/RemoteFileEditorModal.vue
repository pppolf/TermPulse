<script setup lang="ts">
import { computed, defineAsyncComponent, nextTick, onBeforeUnmount, ref, watch } from "vue";
import {
  AArrowDown,
  AArrowUp,
  CircleAlert,
  CircleCheck,
  Code,
  FileCode,
  LoaderCircle,
  RefreshCw,
  Save,
  Search,
  ShieldCheck,
  TextWrap,
  TriangleAlert,
  X,
} from "@lucide/vue";
import { formatIpcError } from "@/api/session";
import { sftpReadTextFile, sftpWriteTextFile } from "@/api/sftp";
import { useI18n } from "@/i18n";
import { useAppStore } from "@/stores/app";
import type { ErrorPayload } from "@/types/session";
import {
  detectEditorLanguage,
  EDITOR_LANGUAGE_OPTIONS,
  getEditorLanguageLabel,
  type EditorLanguageId,
} from "@/utils/editorLanguages";
import { formatBytes } from "@/utils/sftpFormat";

const { t } = useI18n();

const CodeMirrorSurface = defineAsyncComponent(
  () => import("@/components/sftp/CodeMirrorSurface.vue"),
);

const props = defineProps<{
  sessionId: string | null;
  remotePath: string | null;
}>();

const emit = defineEmits<{
  close: [];
  saved: [remotePath: string];
}>();

const appStore = useAppStore();
const dialogRef = ref<HTMLDialogElement | null>(null);
const editorSurfaceRef = ref<{ focus: () => void; openSearch: () => void } | null>(null);

const loading = ref(false);
const saving = ref(false);
const isNewFile = ref(false);
const content = ref("");
const originalContent = ref("");
const permissions = ref<number | null>(null);
const languageId = ref<EditorLanguageId>("plain");
const errorText = ref<string | null>(null);
const savedNotice = ref<string | null>(null);
const confirmDiscard = ref(false);
const wordWrap = ref(false);
const fontSize = ref(13);
const cursorLine = ref(1);
const cursorCol = ref(1);
const lineCount = ref(1);
const selectedChars = ref(0);

let savedNoticeTimer: ReturnType<typeof setTimeout> | null = null;
let loadSeq = 0;

const isOpen = computed(() => Boolean(props.sessionId && props.remotePath));
const isDirty = computed(() => content.value !== originalContent.value);

const isDarkAppearance = computed(() => {
  if (appStore.appearance === "system") {
    return (
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-color-scheme: dark)").matches
    );
  }
  return appStore.appearance === "dark";
});

const byteSize = computed(() => new TextEncoder().encode(content.value).length);

const fileName = computed(() => {
  if (!props.remotePath) {
    return "";
  }
  const parts = props.remotePath.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? props.remotePath;
});

function formatMode(perms: number | null): string | null {
  if (perms === null) {
    return null;
  }
  return (perms & 0o777).toString(8).padStart(3, "0");
}

function handleCursorChange(info: {
  line: number;
  col: number;
  lineCount: number;
  selectedChars: number;
}) {
  cursorLine.value = info.line;
  cursorCol.value = info.col;
  lineCount.value = info.lineCount;
  selectedChars.value = info.selectedChars;
}

async function loadFromServer() {
  if (!props.sessionId || !props.remotePath) {
    return;
  }
  const seq = ++loadSeq;
  loading.value = true;
  isNewFile.value = false;
  errorText.value = null;
  savedNotice.value = null;
  confirmDiscard.value = false;
  try {
    const file = await sftpReadTextFile(props.sessionId, props.remotePath);
    if (seq !== loadSeq) {
      return;
    }
    content.value = file.content;
    originalContent.value = file.content;
    permissions.value = file.permissions;
    languageId.value = detectEditorLanguage(props.remotePath, file.content.slice(0, 160));
    lineCount.value = file.content ? file.content.split("\n").length : 1;
    cursorLine.value = 1;
    cursorCol.value = 1;
    selectedChars.value = 0;
    await nextTick();
    editorSurfaceRef.value?.focus();
  } catch (err) {
    if (seq === loadSeq) {
      const payload = err as Partial<ErrorPayload> | undefined;
      if (payload?.code === "SFTP_NOT_FOUND") {
        isNewFile.value = true;
        content.value = "";
        originalContent.value = "";
        permissions.value = null;
        languageId.value = detectEditorLanguage(props.remotePath);
        lineCount.value = 1;
        cursorLine.value = 1;
        cursorCol.value = 1;
        selectedChars.value = 0;
        await nextTick();
        editorSurfaceRef.value?.focus();
      } else {
        errorText.value = formatIpcError(err);
      }
    }
  } finally {
    if (seq === loadSeq) {
      loading.value = false;
    }
  }
}

watch(
  () => [props.sessionId, props.remotePath] as const,
  async ([sid, path]) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (sid && path) {
      content.value = "";
      originalContent.value = "";
      permissions.value = null;
      languageId.value = detectEditorLanguage(path);
      errorText.value = null;
      savedNotice.value = null;
      confirmDiscard.value = false;
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
      await loadFromServer();
    } else if (dialog.open) {
      dialog.close("");
    }
  },
  { immediate: true },
);

async function handleSave() {
  if (!props.sessionId || !props.remotePath || saving.value || loading.value) {
    return;
  }
  saving.value = true;
  errorText.value = null;
  savedNotice.value = null;
  try {
    const out = await sftpWriteTextFile(
      props.sessionId,
      props.remotePath,
      content.value,
    );
    originalContent.value = content.value;
    isNewFile.value = false;
    confirmDiscard.value = false;
    savedNotice.value = out.atomicReplaced
      ? t("editor.savedAtomic", { size: formatBytes(out.bytesWritten) })
      : t("editor.savedNormal", { size: formatBytes(out.bytesWritten) });
    if (savedNoticeTimer) {
      clearTimeout(savedNoticeTimer);
    }
    savedNoticeTimer = setTimeout(() => {
      savedNotice.value = null;
    }, 3500);
    emit("saved", props.remotePath);
  } catch (err) {
    errorText.value = t("editor.saveFailed", { error: formatIpcError(err) });
  } finally {
    saving.value = false;
  }
}

function requestClose() {
  if (isDirty.value && !confirmDiscard.value) {
    confirmDiscard.value = true;
    return;
  }
  confirmDiscard.value = false;
  emit("close");
}

function handleDialogCancel(event: Event) {
  if (isDirty.value) {
    event.preventDefault();
    confirmDiscard.value = true;
  }
}

function handleDialogClose() {
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  if (isOpen.value) {
    emit("close");
  }
}

onBeforeUnmount(() => {
  if (savedNoticeTimer) {
    clearTimeout(savedNoticeTimer);
  }
});
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-xl editor-dialog"
    aria-labelledby="remote-editor-title"
    @cancel="handleDialogCancel"
    @close="handleDialogClose"
  >
    <header class="ed-header">
      <div class="ed-file-icon" aria-hidden="true">
        <FileCode />
      </div>
      <div class="ed-title-block">
        <div class="ed-title-line">
          <h1 id="remote-editor-title" class="ed-title">{{ fileName || t("editor.defaultTitle") }}</h1>
          <span v-if="isNewFile" class="badge badge-accent">{{ t("editor.newFileBadge") }}</span>
          <span
            v-else-if="formatMode(permissions)"
            class="badge mode-badge"
            :title="t('editor.permTitle')"
          >
            {{ formatMode(permissions) }}
          </span>
          <span v-if="isDirty" class="badge badge-warn">
            <span class="dirty-dot" aria-hidden="true" />
            {{ t("editor.unsavedBadge") }}
          </span>
          <span v-else-if="savedNotice" class="badge badge-success" role="status">
            <CircleCheck aria-hidden="true" />
            {{ savedNotice }}
          </span>
        </div>
        <code v-if="props.remotePath" class="ed-path" :title="props.remotePath">{{ props.remotePath }}</code>
      </div>

      <div class="ed-actions">
        <label class="lang-picker" :title="t('editor.syntaxLabel')">
          <Code aria-hidden="true" />
          <span class="visually-hidden">{{ t("editor.syntaxLabel") }}</span>
          <select v-model="languageId" class="lang-select" :aria-label="t('editor.syntaxLabel')">
            <option
              v-for="opt in EDITOR_LANGUAGE_OPTIONS"
              :key="opt.id"
              :value="opt.id"
            >
              {{ getEditorLanguageLabel(opt) }}
            </option>
          </select>
        </label>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :title="t('editor.findReplaceTitle')"
          :aria-label="t('editor.findReplaceAria')"
          :disabled="loading"
          @click="editorSurfaceRef?.openSearch()"
        >
          <Search />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :aria-pressed="wordWrap"
          :title="wordWrap ? t('editor.wrapOn') : t('editor.wrapOff')"
          :aria-label="t('editor.wrapAria')"
          @click="wordWrap = !wordWrap"
        >
          <TextWrap />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :title="t('editor.fontDecrease')"
          :aria-label="t('editor.fontDecreaseAria')"
          @click="fontSize = Math.max(11, fontSize - 1)"
        >
          <AArrowDown />
        </button>
        <span class="font-size num" aria-hidden="true">{{ fontSize }}px</span>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :title="t('editor.fontIncrease')"
          :aria-label="t('editor.fontIncreaseAria')"
          @click="fontSize = Math.min(22, fontSize + 1)"
        >
          <AArrowUp />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :title="t('editor.reloadTitle')"
          :aria-label="t('editor.reloadAria')"
          :disabled="loading || saving"
          @click="loadFromServer"
        >
          <RefreshCw :class="{ spin: loading }" />
        </button>
        <span class="ed-sep" aria-hidden="true" />
        <button
          type="button"
          class="btn btn-primary btn-sm ed-save-btn"
          :title="t('editor.saveTitle')"
          :disabled="loading || saving || Boolean(errorText && !isNewFile && !originalContent && !content)"
          @click="handleSave"
        >
          <LoaderCircle v-if="saving" class="spin" aria-hidden="true" />
          <Save v-else aria-hidden="true" />
          <span class="btn-label">{{ saving ? t("editor.saving") : t("editor.saveBtn") }}</span>
          <kbd v-if="!saving" class="save-kbd">Ctrl S</kbd>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          :title="t('common.close')"
          :aria-label="t('common.close')"
          @click="requestClose"
        >
          <X />
        </button>
      </div>
    </header>

    <div v-if="confirmDiscard" class="discard-bar" role="alert">
      <TriangleAlert class="bar-icon" aria-hidden="true" />
      <span class="bar-text">{{ t("editor.discardPrompt") }}</span>
      <div class="discard-ops">
        <button type="button" class="btn btn-sm" @click="confirmDiscard = false">
          {{ t("editor.continueEdit") }}
        </button>
        <button type="button" class="btn btn-primary btn-sm" @click="handleSave">
          {{ t("editor.saveNow") }}
        </button>
        <button type="button" class="btn btn-danger btn-sm" @click="emit('close')">
          {{ t("editor.discardBtn") }}
        </button>
      </div>
    </div>

    <p v-if="errorText" class="ed-error" role="alert">
      <CircleAlert class="bar-icon" aria-hidden="true" />
      <span>{{ errorText }}</span>
    </p>

    <div class="ed-body">
      <div v-if="loading" class="ed-loading">
        <LoaderCircle class="spin" aria-hidden="true" />
        {{ t("editor.loading") }}
      </div>
      <CodeMirrorSurface
        v-else-if="isOpen"
        ref="editorSurfaceRef"
        v-model="content"
        :language-id="languageId"
        :word-wrap="wordWrap"
        :font-size="fontSize"
        :is-dark="isDarkAppearance"
        @save="handleSave"
        @cursor-change="handleCursorChange"
      />
    </div>

    <footer class="ed-footer">
      <span class="num">
        {{ t("editor.cursorPos", { line: cursorLine, col: cursorCol }) }}<template v-if="selectedChars > 0">{{ t("editor.selectedChars", { count: selectedChars }) }}</template>
      </span>
      <span class="num">{{ t("editor.lineStats", { lines: lineCount, size: formatBytes(byteSize) }) }}</span>
      <span class="ed-tip">
        <ShieldCheck aria-hidden="true" />
        {{ t("editor.footerTip") }}
      </span>
    </footer>
  </dialog>
</template>

<style scoped>
dialog.editor-dialog {
  height: min(760px, calc(100vh - 48px));
}

/* ---------- Header ---------- */
.ed-header {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px 10px 16px;
  border-bottom: 1px solid var(--border-subtle);
  flex: none;
}

.ed-file-icon {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  flex: none;
  border-radius: var(--radius-md);
  background: var(--accent-soft);
  color: var(--accent);
}

.ed-file-icon > svg {
  width: 16px;
  height: 16px;
}

.ed-title-block {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.ed-title-line {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.ed-title {
  margin: 0;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-lg);
  font-weight: 600;
  letter-spacing: -0.005em;
  line-height: 1.35;
}

.mode-badge {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.dirty-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}

.ed-path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-faint);
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  line-height: 1.4;
}

.ed-actions {
  display: flex;
  align-items: center;
  gap: 3px;
  flex: none;
}

.lang-picker {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: var(--control-h-sm);
  padding: 0 6px;
  margin-inline-end: 2px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-sm);
  background: var(--bg-sunken);
  color: var(--text-muted);
}

.lang-picker > svg {
  width: 13px;
  height: 13px;
  flex: none;
  color: var(--accent);
}

.lang-select {
  height: 100%;
  padding: 0 2px;
  border: 0;
  background: transparent;
  color: var(--text-primary);
  font-family: var(--font-sans);
  font-size: var(--fs-xs);
  cursor: pointer;
}

.lang-select:focus-visible {
  outline: none;
}

.font-size {
  min-width: 34px;
  color: var(--text-faint);
  font-size: var(--fs-xs);
  text-align: center;
}

.ed-sep {
  width: 1px;
  height: 18px;
  margin: 0 6px;
  background: var(--border-color);
}

.save-kbd {
  margin-inline-start: 2px;
  padding: 1px 4px;
  border-radius: var(--radius-xs);
  background: color-mix(in srgb, var(--accent-contrast) 18%, transparent);
  color: inherit;
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-weight: 500;
  line-height: 1.3;
  opacity: 0.9;
}

.ed-header .modal-close {
  margin: 0 0 0 4px;
}

/* ---------- Bars ---------- */
.discard-bar,
.ed-error {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 0;
  padding: 8px 16px;
  border-bottom: 1px solid var(--border-subtle);
  font-size: var(--fs-sm);
  flex: none;
}

.discard-bar {
  background: var(--warn-bg);
  color: var(--text-primary);
}

.discard-bar .bar-icon {
  color: var(--warn);
}

.ed-error {
  background: var(--danger-bg);
  color: var(--danger);
}

.bar-icon {
  flex: none;
  width: 15px;
  height: 15px;
}

.bar-text {
  flex: 1 1 auto;
  min-width: 0;
}

.discard-ops {
  display: flex;
  gap: 6px;
  flex: none;
}

/* ---------- Editor surface ---------- */
.ed-body {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  background: var(--bg-sunken);
  color: var(--text-primary);
  overflow: hidden;
}

.ed-loading {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  font-size: var(--fs-md);
  color: var(--text-muted);
}

.ed-loading > svg {
  width: 16px;
  height: 16px;
  color: var(--accent);
}

/* ---------- Status bar ---------- */
.ed-footer {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 5px 16px;
  border-top: 1px solid var(--border-subtle);
  background: var(--bg-surface);
  color: var(--text-faint);
  font-size: var(--fs-xs);
  flex: none;
}

.num {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.ed-tip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  margin-inline-start: auto;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ed-tip > svg {
  flex: none;
  width: 12px;
  height: 12px;
  color: var(--success);
}

/* ================= Phones =================
   Full-screen sheet. Header becomes:
   Row 1: [title + badges / full path]            [save][close]
   Row 2: [language][search][wrap][A-][size][A+][reload]   (wraps if still too narrow) */
@media (max-width: 768px), (pointer: coarse) and (max-height: 540px) {
  dialog.modal-dialog.editor-dialog {
    width: 100dvw;
    max-width: 100dvw;
    height: var(--app-vh, 100dvh);
    max-height: var(--app-vh, 100dvh);
    margin: 0;
    border: 0;
    border-radius: 0;
  }

  .ed-header {
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 6px 3px;
    padding: 8px 6px 8px 12px;
  }

  .ed-file-icon {
    display: none;
  }

  .ed-title-block {
    order: -3;
    flex: 1 1 0;
    padding-top: 2px;
  }

  .ed-title-line {
    flex-wrap: wrap;
    row-gap: 2px;
  }

  .ed-title {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .ed-path {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  /* Flatten the action cluster so save/close can stay on the title row */
  .ed-actions {
    display: contents;
  }

  .ed-save-btn {
    order: -2;
    flex: none;
    width: var(--control-h-sm);
    padding: 0;
  }

  .ed-header .modal-close {
    order: -1;
    margin: 0;
  }

  /* Forced line break: tools go to their own row */
  .ed-header::after {
    content: "";
    order: -1;
    flex: 1 0 100%;
    height: 0;
  }

  .ed-save-btn .btn-label {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
    border: 0;
  }

  .save-kbd,
  .ed-sep {
    display: none;
  }

  .lang-picker {
    align-self: center;
    height: var(--control-h-sm);
    max-width: 100px;
    min-width: 0;
    margin-inline-end: 2px;
  }

  .lang-select {
    min-width: 0;
    max-width: 100%;
    text-overflow: ellipsis;
  }

  .font-size {
    align-self: center;
    min-width: 30px;
  }

  .discard-bar,
  .ed-error {
    flex-wrap: wrap;
    gap: 8px;
    padding: 8px 12px;
  }

  .bar-text,
  .ed-error > span {
    flex: 1 1 calc(100% - 30px);
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .discard-ops {
    flex: 1 1 100%;
    flex-wrap: wrap;
  }

  .discard-ops .btn {
    flex: 1 1 auto;
  }

  .ed-footer {
    flex-wrap: wrap;
    gap: 2px 12px;
    padding: 5px 12px;
  }

  .ed-tip {
    display: none;
  }
}

@media (max-width: 359px) {
  /* Keep the tool row on one line on the narrowest phones; the A-/A+ buttons remain */
  .font-size {
    display: none;
  }
}
</style>
