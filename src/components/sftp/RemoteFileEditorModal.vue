<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import {
  AArrowDown,
  AArrowUp,
  CircleAlert,
  CircleCheck,
  FileCode,
  LoaderCircle,
  RefreshCw,
  Save,
  ShieldCheck,
  TextWrap,
  TriangleAlert,
  X,
} from "@lucide/vue";
import { formatIpcError } from "@/api/session";
import { sftpReadTextFile, sftpWriteTextFile } from "@/api/sftp";
import type { ErrorPayload } from "@/types/session";

const props = defineProps<{
  sessionId: string | null;
  remotePath: string | null;
}>();

const emit = defineEmits<{
  close: [];
  saved: [remotePath: string];
}>();

const dialogRef = ref<HTMLDialogElement | null>(null);
const textareaRef = ref<HTMLTextAreaElement | null>(null);
const gutterRef = ref<HTMLDivElement | null>(null);

const loading = ref(false);
const saving = ref(false);
const isNewFile = ref(false);
const content = ref("");
const originalContent = ref("");
const permissions = ref<number | null>(null);
const errorText = ref<string | null>(null);
const savedNotice = ref<string | null>(null);
const confirmDiscard = ref(false);
const wordWrap = ref(false);
const fontSize = ref(13);
const cursorLine = ref(1);
const cursorCol = ref(1);

let savedNoticeTimer: ReturnType<typeof setTimeout> | null = null;
let loadSeq = 0;

const isOpen = computed(() => Boolean(props.sessionId && props.remotePath));
const isDirty = computed(() => content.value !== originalContent.value);

const lineCount = computed(() => {
  if (!content.value) {
    return 1;
  }
  return content.value.split("\n").length;
});

const lineNumbersText = computed(() => {
  const count = lineCount.value;
  const nums = new Array<string>(count);
  for (let i = 0; i < count; i += 1) {
    nums[i] = String(i + 1);
  }
  return nums.join("\n");
});

const byteSize = computed(() => new TextEncoder().encode(content.value).length);

const fileName = computed(() => {
  if (!props.remotePath) {
    return "";
  }
  const parts = props.remotePath.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? props.remotePath;
});

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatMode(perms: number | null): string | null {
  if (perms === null) {
    return null;
  }
  return (perms & 0o777).toString(8).padStart(3, "0");
}

function updateCursorPos() {
  const el = textareaRef.value;
  if (!el) {
    return;
  }
  const pos = el.selectionStart ?? 0;
  const before = content.value.slice(0, pos);
  const lines = before.split("\n");
  cursorLine.value = lines.length;
  cursorCol.value = lines[lines.length - 1].length + 1;
}

function syncGutterScroll() {
  if (gutterRef.value && textareaRef.value) {
    gutterRef.value.scrollTop = textareaRef.value.scrollTop;
  }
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
    await nextTick();
    updateCursorPos();
    textareaRef.value?.focus();
  } catch (err) {
    if (seq === loadSeq) {
      const payload = err as Partial<ErrorPayload> | undefined;
      if (payload?.code === "SFTP_NOT_FOUND") {
        // Brand-new file: start with an empty buffer and allow saving directly to server
        isNewFile.value = true;
        content.value = "";
        originalContent.value = "";
        permissions.value = null;
        await nextTick();
        textareaRef.value?.focus();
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
      ? `已原子保存并上传 (${formatBytes(out.bytesWritten)}) ✓`
      : `已保存并上传 (${formatBytes(out.bytesWritten)}) ✓`;
    if (savedNoticeTimer) {
      clearTimeout(savedNoticeTimer);
    }
    savedNoticeTimer = setTimeout(() => {
      savedNotice.value = null;
    }, 3500);
    emit("saved", props.remotePath);
  } catch (err) {
    errorText.value = `保存上传失败：${formatIpcError(err)}`;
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

function handleEditorKeydown(event: KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
    event.preventDefault();
    void handleSave();
    return;
  }

  if (event.key === "Tab") {
    event.preventDefault();
    const el = textareaRef.value;
    if (!el) {
      return;
    }
    const start = el.selectionStart;
    const end = el.selectionEnd;
    const indent = "  ";
    content.value =
      content.value.slice(0, start) + indent + content.value.slice(end);
    void nextTick(() => {
      el.setSelectionRange(start + indent.length, start + indent.length);
      updateCursorPos();
    });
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
          <h1 id="remote-editor-title" class="ed-title">{{ fileName || "在线编辑远程文件" }}</h1>
          <span v-if="isNewFile" class="badge badge-accent">新建文件</span>
          <span
            v-else-if="formatMode(permissions)"
            class="badge mode-badge"
            title="文件权限"
          >
            {{ formatMode(permissions) }}
          </span>
          <span v-if="isDirty" class="badge badge-warn">
            <span class="dirty-dot" aria-hidden="true" />
            未保存
          </span>
          <span v-else-if="savedNotice" class="badge badge-success" role="status">
            <CircleCheck aria-hidden="true" />
            {{ savedNotice.replace(/\s*✓$/, "") }}
          </span>
        </div>
        <code v-if="props.remotePath" class="ed-path" :title="props.remotePath">{{ props.remotePath }}</code>
      </div>

      <div class="ed-actions">
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          :aria-pressed="wordWrap"
          :title="wordWrap ? '自动换行：开' : '自动换行：关'"
          aria-label="自动换行"
          @click="wordWrap = !wordWrap"
        >
          <TextWrap />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          title="减小字号"
          aria-label="减小编辑器字号"
          @click="fontSize = Math.max(11, fontSize - 1)"
        >
          <AArrowDown />
        </button>
        <span class="font-size num" aria-hidden="true">{{ fontSize }}px</span>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          title="增大字号"
          aria-label="增大编辑器字号"
          @click="fontSize = Math.min(22, fontSize + 1)"
        >
          <AArrowUp />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          title="从服务器重新加载"
          aria-label="重载"
          :disabled="loading || saving"
          @click="loadFromServer"
        >
          <RefreshCw :class="{ spin: loading }" />
        </button>
        <span class="ed-sep" aria-hidden="true" />
        <button
          type="button"
          class="btn btn-primary btn-sm"
          title="保存并上传 (Ctrl+S)"
          :disabled="loading || saving || Boolean(errorText && !isNewFile && !originalContent && !content)"
          @click="handleSave"
        >
          <LoaderCircle v-if="saving" class="spin" aria-hidden="true" />
          <Save v-else aria-hidden="true" />
          {{ saving ? "保存上传中…" : "保存并上传" }}
          <kbd v-if="!saving" class="save-kbd">Ctrl S</kbd>
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          title="关闭"
          aria-label="关闭"
          @click="requestClose"
        >
          <X />
        </button>
      </div>
    </header>

    <div v-if="confirmDiscard" class="discard-bar" role="alert">
      <TriangleAlert class="bar-icon" aria-hidden="true" />
      <span class="bar-text">当前文件有未保存修改，确定放弃修改并关闭编辑器？</span>
      <div class="discard-ops">
        <button type="button" class="btn btn-sm" @click="confirmDiscard = false">
          继续编辑
        </button>
        <button type="button" class="btn btn-primary btn-sm" @click="handleSave">
          立即保存
        </button>
        <button type="button" class="btn btn-danger btn-sm" @click="emit('close')">
          放弃修改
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
        正在从服务器读取文件内容…
      </div>
      <div v-else class="code-shell" :style="{ fontSize: `${fontSize}px` }">
        <div
          v-if="!wordWrap"
          ref="gutterRef"
          class="line-gutter"
          aria-hidden="true"
        >{{ lineNumbersText }}</div>
        <textarea
          ref="textareaRef"
          v-model="content"
          class="code-textarea bare"
          :class="{ wrapped: wordWrap }"
          aria-label="远程文件内容编辑器"
          autocorrect="off"
          autocapitalize="none"
          spellcheck="false"
          :wrap="wordWrap ? 'soft' : 'off'"
          @scroll="syncGutterScroll"
          @click="updateCursorPos"
          @keyup="updateCursorPos"
          @input="updateCursorPos"
          @keydown="handleEditorKeydown"
        />
      </div>
    </div>

    <footer class="ed-footer">
      <span class="num">行 {{ cursorLine }}, 列 {{ cursorCol }}</span>
      <span class="num">共 {{ lineCount }} 行 · {{ formatBytes(byteSize) }} · UTF-8</span>
      <span class="ed-tip">
        <ShieldCheck aria-hidden="true" />
        保存时经 .part 临时文件原子替换目标文件，自动保留原文件权限（如脚本 +x）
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
  gap: 2px;
  flex: none;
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

.code-shell {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 0;
  display: flex;
  font-family: var(--font-mono);
  font-variant-ligatures: none;
  line-height: 1.6;
}

.line-gutter {
  flex: 0 0 auto;
  min-width: 52px;
  padding: 12px 12px 12px 10px;
  text-align: end;
  color: var(--text-faint);
  background: color-mix(in srgb, var(--bg-page) 60%, var(--bg-sunken));
  border-inline-end: 1px solid var(--border-subtle);
  white-space: pre;
  overflow: hidden;
  user-select: none;
  font-variant-numeric: tabular-nums;
}

.code-textarea {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 0;
  margin: 0;
  padding: 12px 16px;
  border: 0;
  border-radius: 0;
  outline: none;
  resize: none;
  background: transparent;
  color: var(--text-primary);
  caret-color: var(--accent);
  font: inherit;
  line-height: inherit;
  tab-size: 2;
  white-space: pre;
  overflow: auto;
}

.code-textarea:focus-visible {
  outline: none;
}

.code-textarea.wrapped {
  white-space: pre-wrap;
  word-break: break-word;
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
</style>
