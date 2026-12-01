<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch, type Component } from "vue";
import {
  ArrowDown,
  ArrowDownUp,
  ArrowUp,
  Ban,
  BrushCleaning,
  ChevronDown,
  ChevronRight,
  CircleAlert,
  CircleCheck,
  CircleX,
  CornerDownLeft,
  Download,
  Eye,
  EyeOff,
  File as FileIcon,
  FileArchive,
  FileBraces,
  FileCode,
  FileCog,
  FileImage,
  FileKey,
  FilePen,
  FilePlus,
  FileSymlink,
  FileTerminal,
  FileText,
  Folder,
  FolderInput,
  FolderOpen,
  FolderPlus,
  FolderSearch,
  FolderSymlink,
  FolderUp,
  Info,
  LoaderCircle,
  LocateFixed,
  Maximize2,
  Minimize2,
  PencilLine,
  RefreshCw,
  RotateCw,
  Search as SearchIcon,
  ServerOff,
  Trash2,
  Unplug,
  Upload,
  X,
} from "@lucide/vue";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import type { SftpEntry } from "@/api/completion";
import { isTauriRuntime } from "@/api/health";
import { formatIpcError } from "@/api/session";
import {
  sftpDelete,
  sftpHomeDir,
  sftpListDir,
  sftpMkdir,
  sftpRename,
  sftpStatLocalIsDir,
} from "@/api/sftp";
import { quoteShellPath } from "@/completion/quoting";
import { useTransfersStore, type TransferItem } from "@/stores/transfers";
import type { ErrorPayload } from "@/types/session";

const props = defineProps<{
  tabId: string;
  sessionId: string | null;
  isConnected: boolean;
  currentDir: string;
  remoteCwd?: string | null;
  followTerminalCwd?: boolean;
  maximized?: boolean;
}>();

const emit = defineEmits<{
  "update:currentDir": [dir: string];
  "update:followTerminalCwd": [follow: boolean];
  homeDirDetected: [homeDir: string];
  insertPathToCommand: [quotedPath: string];
  editFile: [remotePath: string];
  toggleMaximize: [];
  collapse: [];
}>();

const transfersStore = useTransfersStore();

const panelRef = ref<HTMLElement | null>(null);
const isDragOver = ref(false);
const entries = ref<SftpEntry[]>([]);
const truncated = ref(false);
const totalSeen = ref(0);
const loading = ref(false);
const sftpUnavailableReason = ref<string | null>(null);
const errorText = ref<string | null>(null);
const showHidden = ref(false);
const nameFilter = ref("");
const pathInput = ref(props.currentDir);
const transfersExpanded = ref(true);

// Inline forms for mkdir, new file, rename, delete
const creatingDir = ref(false);
const newDirName = ref("");
const creatingFile = ref(false);
const newFileName = ref("");
const renamingEntry = ref<SftpEntry | null>(null);
const renameValue = ref("");
const deletingEntry = ref<SftpEntry | null>(null);
const deleteDialogRef = ref<HTMLDialogElement | null>(null);

let unlistenDragDrop: (() => void) | null = null;
let isUnmounted = false;
let dirReqSeq = 0;

const visibleEntries = computed(() => {
  const base = showHidden.value
    ? entries.value
    : entries.value.filter((e) => !e.name.startsWith("."));
  const q = nameFilter.value.trim().toLowerCase();
  if (!q) {
    return base;
  }
  return base.filter((e) => e.name.toLowerCase().includes(q));
});

const tabTransfers = computed(() =>
  transfersStore.items.filter((i) => i.tabId === props.tabId),
);

const runningTransferCount = computed(
  () => tabTransfers.value.filter((i) => i.status === "running").length,
);

const breadcrumbs = computed(() => {
  const parts = props.currentDir.split("/").filter(Boolean);
  const crumbs: Array<{ label: string; path: string }> = [
    { label: "/", path: "/" },
  ];
  let acc = "";
  for (const part of parts) {
    acc += `/${part}`;
    crumbs.push({ label: part, path: acc });
  }
  return crumbs;
});

function joinPosix(dir: string, name: string): string {
  return dir === "/" ? `/${name}` : `${dir.replace(/\/+$/, "")}/${name}`;
}

function splitFileExtension(name: string): { stem: string; ext: string } {
  const dot = name.lastIndexOf(".");
  if (dot <= 0 || dot >= name.length - 1 || name.length - dot > 8) {
    return { stem: name, ext: "" };
  }
  return { stem: name.slice(0, dot), ext: name.slice(dot) };
}

function formatBytes(bytes: number | null): string {
  if (bytes === null) {
    return "—";
  }
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function formatSpeed(bps: number): string {
  if (bps <= 0) {
    return "";
  }
  return `${formatBytes(bps)}/s`;
}

function transferPercent(tx: TransferItem): number {
  if (tx.status === "completed") {
    return 100;
  }
  if (tx.totalBytes > 0) {
    return Math.min(100, Math.round((tx.transferredBytes / tx.totalBytes) * 100));
  }
  if (tx.filesTotal && tx.filesTotal > 0 && tx.filesDone !== undefined) {
    return Math.min(100, Math.round((tx.filesDone / tx.filesTotal) * 100));
  }
  return 0;
}

function formatMode(perms: number | null): string {
  if (perms === null) {
    return "—";
  }
  return (perms & 0o777).toString(8).padStart(3, "0");
}

// Presentational only: pick a Lucide icon for a directory entry by kind / extension.
const ICON_BY_EXT: Record<string, Component> = {};
for (const ext of ["zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "zst", "jar", "deb", "rpm"]) {
  ICON_BY_EXT[ext] = FileArchive;
}
for (const ext of ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "avif"]) {
  ICON_BY_EXT[ext] = FileImage;
}
for (const ext of [
  "js", "mjs", "cjs", "ts", "jsx", "tsx", "vue", "py", "go", "rs", "java", "kt", "c", "h",
  "cpp", "hpp", "cc", "cs", "rb", "php", "lua", "pl", "swift", "sql", "html", "htm", "css", "scss",
]) {
  ICON_BY_EXT[ext] = FileCode;
}
for (const ext of ["sh", "bash", "zsh", "fish", "ps1", "bat", "cmd"]) {
  ICON_BY_EXT[ext] = FileTerminal;
}
for (const ext of ["json", "jsonc", "json5"]) {
  ICON_BY_EXT[ext] = FileBraces;
}
for (const ext of ["yaml", "yml", "toml", "ini", "conf", "cfg", "env", "xml", "properties", "service"]) {
  ICON_BY_EXT[ext] = FileCog;
}
for (const ext of ["txt", "md", "log", "csv", "tsv", "rst", "out"]) {
  ICON_BY_EXT[ext] = FileText;
}
for (const ext of ["pem", "key", "crt", "cer", "pub", "p12", "pfx"]) {
  ICON_BY_EXT[ext] = FileKey;
}

function entryIcon(entry: SftpEntry): Component {
  if (entry.isDir) {
    return entry.kind === "symlink" ? FolderSymlink : Folder;
  }
  if (entry.kind === "symlink") {
    return FileSymlink;
  }
  const ext = splitFileExtension(entry.name).ext.slice(1).toLowerCase();
  if (ext && ICON_BY_EXT[ext]) {
    return ICON_BY_EXT[ext];
  }
  if (entry.name.startsWith(".")) {
    return FileCog;
  }
  return FileIcon;
}

async function loadDirectory(dirPath: string, bypassCache = true) {
  if (!props.sessionId || !props.isConnected || !isTauriRuntime()) {
    return;
  }
  const sid = props.sessionId;
  const reqSeq = ++dirReqSeq;
  loading.value = true;
  errorText.value = null;
  try {
    const res = await sftpListDir(sid, dirPath, 1000, bypassCache);
    if (reqSeq !== dirReqSeq || sid !== props.sessionId) {
      return;
    }
    sftpUnavailableReason.value = null;
    entries.value = res.entries;
    truncated.value = res.truncated;
    totalSeen.value = res.totalSeen;
    pathInput.value = res.dirPath;
    if (res.dirPath !== props.currentDir) {
      emit("update:currentDir", res.dirPath);
    }
  } catch (err) {
    if (reqSeq !== dirReqSeq || sid !== props.sessionId) {
      return;
    }
    const payload = err as Partial<ErrorPayload> | undefined;
    if (payload?.code === "SFTP_UNAVAILABLE") {
      sftpUnavailableReason.value =
        payload.message || "远端服务器已关闭 SFTP 子系统，SSH 终端仍可正常使用。";
      entries.value = [];
    } else {
      errorText.value = formatIpcError(err);
    }
  } finally {
    if (reqSeq === dirReqSeq) {
      loading.value = false;
    }
  }
}

async function initializeForSession() {
  if (!props.sessionId || !props.isConnected || !isTauriRuntime()) {
    dirReqSeq += 1;
    entries.value = [];
    sftpUnavailableReason.value = null;
    errorText.value = null;
    loading.value = false;
    return;
  }
  if (props.currentDir && props.currentDir !== "/") {
    await loadDirectory(props.currentDir, true);
    return;
  }
  const sid = props.sessionId;
  const reqSeq = ++dirReqSeq;
  loading.value = true;
  errorText.value = null;
  try {
    const home = await sftpHomeDir(sid);
    if (reqSeq !== dirReqSeq || sid !== props.sessionId) {
      return;
    }
    emit("homeDirDetected", home);
    emit("update:currentDir", home);
    await loadDirectory(home, true);
  } catch (err) {
    if (reqSeq !== dirReqSeq || sid !== props.sessionId) {
      return;
    }
    const payload = err as Partial<ErrorPayload> | undefined;
    if (payload?.code === "SFTP_UNAVAILABLE") {
      sftpUnavailableReason.value =
        payload.message || "远端服务器已关闭 SFTP 子系统，SSH 终端仍可正常使用。";
      entries.value = [];
      loading.value = false;
    } else {
      await loadDirectory("/", true);
    }
  }
}

watch(
  () => [props.sessionId, props.isConnected, props.tabId] as const,
  () => {
    nameFilter.value = "";
    void initializeForSession();
  },
  { immediate: true },
);

watch(
  () => props.currentDir,
  (nextDir) => {
    pathInput.value = nextDir;
  },
);

watch(
  () => [props.followTerminalCwd, props.remoteCwd] as const,
  ([follow, cwd]) => {
    if (
      follow &&
      cwd &&
      cwd !== props.currentDir &&
      props.isConnected &&
      !sftpUnavailableReason.value
    ) {
      void loadDirectory(cwd, true);
    }
  },
);

function isPointInsidePanel(physX: number, physY: number): boolean {
  const el = panelRef.value;
  if (!el) {
    return false;
  }
  const dpr = window.devicePixelRatio || 1;
  const x = physX / dpr;
  const y = physY / dpr;
  const rect = el.getBoundingClientRect();
  return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
}

async function handleDroppedPaths(paths: string[]) {
  if (!props.sessionId || !props.isConnected || sftpUnavailableReason.value) {
    return;
  }
  const sid = props.sessionId;
  const targetDir = props.currentDir;
  transfersExpanded.value = true;
  for (const localPath of paths) {
    try {
      const isDir = await sftpStatLocalIsDir(localPath);
      const parts = localPath.replace(/\\/g, "/").split("/").filter(Boolean);
      const name = parts[parts.length - 1] ?? "upload";
      const remotePath = joinPosix(targetDir, name);
      void transfersStore.startUpload({
        tabId: props.tabId,
        sessionId: sid,
        localPath,
        remotePath,
        isDir,
        conflictPolicy: "fail_if_exists",
        onComplete: () => {
          void loadDirectory(props.currentDir, true);
        },
      });
    } catch (err) {
      errorText.value = formatIpcError(err);
    }
  }
}

onMounted(async () => {
  if (!isTauriRuntime()) {
    return;
  }
  try {
    const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "leave") {
        isDragOver.value = false;
        return;
      }
      if (payload.type === "enter" || payload.type === "over") {
        isDragOver.value =
          props.isConnected &&
          !sftpUnavailableReason.value &&
          isPointInsidePanel(payload.position.x, payload.position.y);
        return;
      }
      if (payload.type === "drop") {
        const hit = isPointInsidePanel(payload.position.x, payload.position.y);
        isDragOver.value = false;
        if (hit && payload.paths.length > 0) {
          void handleDroppedPaths(payload.paths);
        }
      }
    });
    if (isUnmounted) {
      unlisten();
    } else {
      unlistenDragDrop = unlisten;
    }
  } catch {
    // ignore drag-drop setup error in non-desktop webviews
  }
});

onBeforeUnmount(() => {
  isUnmounted = true;
  unlistenDragDrop?.();
  unlistenDragDrop = null;
});

function goUp() {
  if (props.currentDir === "/") {
    return;
  }
  const idx = props.currentDir.lastIndexOf("/");
  const parent = idx <= 0 ? "/" : props.currentDir.slice(0, idx);
  void loadDirectory(parent, true);
}

function submitPathJump() {
  const target = pathInput.value.trim() || "/";
  void loadDirectory(target, true);
}

async function submitMkdir() {
  if (!props.sessionId || !newDirName.value.trim()) {
    return;
  }
  errorText.value = null;
  try {
    await sftpMkdir(
      props.sessionId,
      joinPosix(props.currentDir, newDirName.value.trim()),
    );
    newDirName.value = "";
    creatingDir.value = false;
    await loadDirectory(props.currentDir, true);
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}

function submitNewFileAndEdit() {
  const name = newFileName.value.trim();
  if (!props.sessionId || !name) {
    return;
  }
  const target = joinPosix(props.currentDir, name);
  newFileName.value = "";
  creatingFile.value = false;
  emit("editFile", target);
}

function beginRename(entry: SftpEntry) {
  creatingDir.value = false;
  creatingFile.value = false;
  renamingEntry.value = entry;
  renameValue.value = entry.name;
}

async function commitRename() {
  if (!props.sessionId || !renamingEntry.value || !renameValue.value.trim()) {
    return;
  }
  errorText.value = null;
  try {
    await sftpRename(
      props.sessionId,
      renamingEntry.value.fullPath,
      joinPosix(props.currentDir, renameValue.value.trim()),
    );
    renamingEntry.value = null;
    renameValue.value = "";
    await loadDirectory(props.currentDir, true);
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}

async function requestDelete(entry: SftpEntry) {
  deletingEntry.value = entry;
  await nextTick();
  const dialog = deleteDialogRef.value;
  if (dialog && !dialog.open) {
    dialog.showModal();
  }
}

async function handleDeleteDialogClose() {
  const dialog = deleteDialogRef.value;
  if (!dialog) {
    return;
  }
  const choice = dialog.returnValue;
  dialog.returnValue = "";
  const target = deletingEntry.value;
  deletingEntry.value = null;
  if (choice !== "delete" || !target || !props.sessionId) {
    return;
  }
  errorText.value = null;
  try {
    await sftpDelete(props.sessionId, target.fullPath, target.kind === "dir");
    await loadDirectory(props.currentDir, true);
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}

async function handleUpload(isDir: boolean) {
  if (!props.sessionId || !props.isConnected) {
    return;
  }
  const picked = await openDialog({
    multiple: !isDir,
    directory: isDir,
  });
  if (!picked) {
    return;
  }
  transfersExpanded.value = true;
  const paths = Array.isArray(picked) ? picked : [picked];
  for (const localPath of paths) {
    const parts = localPath.replace(/\\/g, "/").split("/").filter(Boolean);
    const name = parts[parts.length - 1] ?? "upload";
    const remotePath = joinPosix(props.currentDir, name);
    void transfersStore.startUpload({
      tabId: props.tabId,
      sessionId: props.sessionId,
      localPath,
      remotePath,
      isDir,
      conflictPolicy: "fail_if_exists",
      onComplete: () => {
        void loadDirectory(props.currentDir, true);
      },
    });
  }
}

async function handleDownload(entry: SftpEntry) {
  if (!props.sessionId || !props.isConnected) {
    return;
  }
  if (entry.isDir) {
    const pickedDir = await openDialog({
      directory: true,
      multiple: false,
    });
    if (!pickedDir || Array.isArray(pickedDir)) {
      return;
    }
    transfersExpanded.value = true;
    const targetDir = `${pickedDir.replace(/[\\/]+$/, "")}/${entry.name}`;
    void transfersStore.startDownload({
      tabId: props.tabId,
      sessionId: props.sessionId,
      remotePath: entry.fullPath,
      localPath: targetDir,
      isDir: true,
    });
    return;
  }
  const localPath = await saveDialog({ defaultPath: entry.name });
  if (!localPath) {
    return;
  }
  transfersExpanded.value = true;
  void transfersStore.startDownload({
    tabId: props.tabId,
    sessionId: props.sessionId,
    remotePath: entry.fullPath,
    localPath,
    isDir: false,
  });
}

function sendPathToCommand(entry: SftpEntry) {
  const raw = entry.isDir ? `${entry.fullPath}/` : entry.fullPath;
  emit("insertPathToCommand", quoteShellPath(raw, "none"));
}

defineExpose({
  refresh: () => loadDirectory(props.currentDir, true),
});
</script>

<template>
  <section
    ref="panelRef"
    class="file-panel"
    :class="{ 'drag-over': isDragOver }"
    aria-label="SFTP 远程文件面板"
  >
    <div v-if="isDragOver" class="drop-overlay" aria-live="polite">
      <div class="drop-card">
        <span class="drop-icon" aria-hidden="true"><Upload /></span>
        <strong>松开鼠标即可极速上传</strong>
        <span class="drop-hint">
          目标目录 <code>{{ props.currentDir }}</code>
        </span>
        <span class="drop-hint">支持多文件与文件夹并发上传</span>
      </div>
    </div>

    <header class="panel-header">
      <!-- Header strip: title + breadcrumb + panel controls -->
      <div class="header-strip">
        <div class="strip-left">
          <span class="panel-title">
            <FolderOpen aria-hidden="true" />
            远程文件
          </span>

          <nav class="breadcrumbs" aria-label="远程目录路径">
            <template v-for="(crumb, idx) in breadcrumbs" :key="crumb.path">
              <span v-if="idx > 1" class="crumb-sep" aria-hidden="true">/</span>
              <button
                type="button"
                class="crumb-btn"
                :class="{ 'is-current': idx === breadcrumbs.length - 1 }"
                @click="loadDirectory(crumb.path, true)"
              >
                {{ crumb.label }}
              </button>
            </template>
          </nav>

          <span v-if="props.isConnected && !sftpUnavailableReason" class="badge count-badge">
            {{ visibleEntries.length }} 项
          </span>
        </div>

        <div class="strip-right">
          <button
            type="button"
            class="btn btn-ghost btn-sm follow-btn"
            :aria-pressed="Boolean(props.followTerminalCwd)"
            title="默认开启：终端 cd 切换目录时自动同步切换远程文件面板路径"
            @click="emit('update:followTerminalCwd', !props.followTerminalCwd)"
          >
            <LocateFixed />
            跟随终端
          </button>

          <span class="tb-sep" aria-hidden="true" />

          <button
            type="button"
            class="btn btn-ghost btn-icon btn-sm"
            :aria-pressed="Boolean(props.maximized)"
            :title="props.maximized ? '还原文件面板高度' : '放大文件面板'"
            :aria-label="props.maximized ? '还原文件面板高度' : '放大文件面板'"
            @click="emit('toggleMaximize')"
          >
            <Minimize2 v-if="props.maximized" />
            <Maximize2 v-else />
          </button>

          <button
            type="button"
            class="btn btn-ghost btn-icon btn-sm"
            title="收起文件面板"
            aria-label="收起文件面板"
            @click="emit('collapse')"
          >
            <ChevronDown />
          </button>
        </div>
      </div>

      <!-- Toolbar: navigation, path, filter, actions -->
      <div class="toolbar">
        <div class="tb-group">
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            title="返回上级目录"
            aria-label="返回上级目录"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason) || props.currentDir === '/'"
            @click="goUp"
          >
            <ArrowUp />
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            :title="loading ? '刷新中…' : '刷新'"
            :aria-label="loading ? '刷新中…' : '刷新'"
            :disabled="!props.isConnected || loading"
            @click="loadDirectory(props.currentDir, true)"
          >
            <RefreshCw :class="{ spin: loading }" />
          </button>
        </div>

        <span class="tb-sep" aria-hidden="true" />

        <form class="path-form" @submit.prevent="submitPathJump">
          <label :for="`sftp-path-${props.tabId}`" class="visually-hidden">跳转目录</label>
          <div class="input-icon-wrap">
            <FolderInput aria-hidden="true" />
            <input
              :id="`sftp-path-${props.tabId}`"
              v-model="pathInput"
              type="text"
              class="path-input mono"
              placeholder="/path/to/dir"
              title="输入路径后按回车跳转"
              autocorrect="off"
              autocapitalize="none"
              spellcheck="false"
              :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            />
          </div>
        </form>

        <search class="filter-box">
          <label :for="`sftp-filter-${props.tabId}`" class="visually-hidden">筛选当前目录</label>
          <div class="input-icon-wrap">
            <SearchIcon aria-hidden="true" />
            <input
              :id="`sftp-filter-${props.tabId}`"
              v-model="nameFilter"
              type="search"
              class="filter-input"
              placeholder="筛选文件名…"
              title="筛选文件名（点击或双击文本文件可直接在线编辑并保存上传）"
              autocorrect="off"
              autocapitalize="none"
              spellcheck="false"
              :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            />
          </div>
        </search>

        <label
          class="btn btn-ghost btn-icon toggle-btn"
          :class="{ 'is-active': showHidden }"
          :title="showHidden ? '隐藏以 . 开头的文件' : '显示隐藏文件'"
        >
          <input v-model="showHidden" type="checkbox" class="visually-hidden" />
          <span class="visually-hidden">显示隐藏文件</span>
          <Eye v-if="showHidden" aria-hidden="true" />
          <EyeOff v-else aria-hidden="true" />
        </label>

        <span class="tb-sep" aria-hidden="true" />

        <div class="tb-group">
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            title="新建文件"
            aria-label="新建文件"
            :aria-pressed="creatingFile"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            @click="creatingDir = false; renamingEntry = null; creatingFile = !creatingFile"
          >
            <FilePlus />
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            title="新建目录"
            aria-label="新建目录"
            :aria-pressed="creatingDir"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            @click="creatingFile = false; renamingEntry = null; creatingDir = !creatingDir"
          >
            <FolderPlus />
          </button>
        </div>

        <span class="tb-sep" aria-hidden="true" />

        <div class="tb-group">
          <button
            type="button"
            class="btn btn-primary"
            title="上传文件"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            @click="handleUpload(false)"
          >
            <Upload />
            上传
          </button>
          <button
            type="button"
            class="btn btn-icon"
            title="上传目录"
            aria-label="上传目录"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            @click="handleUpload(true)"
          >
            <FolderUp />
          </button>
        </div>
      </div>
    </header>

    <form v-if="creatingDir" class="inline-form" @submit.prevent="submitMkdir">
      <FolderPlus class="inline-icon" aria-hidden="true" />
      <label for="new-remote-dir">新建目录</label>
      <input
        id="new-remote-dir"
        v-model="newDirName"
        type="text"
        required
        placeholder="例如 config"
        autocorrect="off"
        autocapitalize="none"
        spellcheck="false"
      />
      <button type="submit" class="btn btn-primary">创建目录</button>
      <button type="button" class="btn btn-ghost" @click="creatingDir = false">取消</button>
    </form>

    <form v-if="creatingFile" class="inline-form" @submit.prevent="submitNewFileAndEdit">
      <FilePlus class="inline-icon" aria-hidden="true" />
      <label for="new-remote-file">新建文件<span class="inline-hint">（保存后自动上传）</span></label>
      <input
        id="new-remote-file"
        v-model="newFileName"
        type="text"
        required
        placeholder="例如 .env 或 nginx.conf"
        autocorrect="off"
        autocapitalize="none"
        spellcheck="false"
      />
      <button type="submit" class="btn btn-primary">打开编辑器</button>
      <button type="button" class="btn btn-ghost" @click="creatingFile = false">取消</button>
    </form>

    <form v-if="renamingEntry" class="inline-form" @submit.prevent="commitRename">
      <PencilLine class="inline-icon" aria-hidden="true" />
      <label for="rename-remote-entry">重命名 <code>{{ renamingEntry.name }}</code> 为</label>
      <input
        id="rename-remote-entry"
        v-model="renameValue"
        type="text"
        required
        autocorrect="off"
        autocapitalize="none"
        spellcheck="false"
      />
      <button type="submit" class="btn btn-primary">确认重命名</button>
      <button type="button" class="btn btn-ghost" @click="renamingEntry = null">取消</button>
    </form>

    <div v-if="!props.isConnected" class="state-box">
      <div class="empty-state">
        <span class="empty-icon" aria-hidden="true"><Unplug /></span>
        <p>当前会话未连接，连接后自动浏览远程目录。</p>
      </div>
    </div>
    <div v-else-if="sftpUnavailableReason" class="state-box" role="status">
      <div class="empty-state is-warn">
        <span class="empty-icon" aria-hidden="true"><ServerOff /></span>
        <p class="state-title">SFTP 不可用</p>
        <p class="state-detail">{{ sftpUnavailableReason }}（SSH 终端继续正常工作）</p>
      </div>
    </div>
    <div v-else class="panel-content">
      <p v-if="errorText" class="callout callout-danger strip" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorText }}</span>
      </p>
      <p v-if="truncated" class="callout callout-info strip">
        <Info aria-hidden="true" />
        <span>当前目录共 {{ totalSeen }} 项，已截断显示前 {{ entries.length }} 项以保持流畅。</span>
      </p>

      <div
        tabindex="0"
        role="region"
        aria-label="远程目录文件表"
        class="table-wrapper"
      >
        <table class="file-table">
          <thead>
            <tr>
              <th class="col-name">名称</th>
              <th class="col-type">类型</th>
              <th class="col-size">大小</th>
              <th class="col-perm">权限</th>
              <th class="col-ops"><span class="visually-hidden">操作</span></th>
            </tr>
          </thead>
          <tbody>
            <tr v-if="loading && visibleEntries.length === 0">
              <td colspan="5" class="muted-cell">
                <div class="empty-state">
                  <span class="empty-icon" aria-hidden="true"><LoaderCircle class="spin" /></span>
                  <p>正在加载目录…</p>
                </div>
              </td>
            </tr>
            <tr v-else-if="visibleEntries.length === 0">
              <td colspan="5" class="muted-cell">
                <div class="empty-state">
                  <span class="empty-icon" aria-hidden="true">
                    <FolderSearch v-if="nameFilter.trim()" />
                    <FolderOpen v-else />
                  </span>
                  <p>
                    {{ nameFilter.trim() ? "没有匹配当前筛选条件的文件" : "目录为空（可直接拖入本地文件或文件夹上传）" }}
                  </p>
                </div>
              </td>
            </tr>
            <tr
              v-for="entry in visibleEntries"
              :key="entry.fullPath"
              class="file-row"
              @dblclick="!entry.isDir ? emit('editFile', entry.fullPath) : loadDirectory(entry.fullPath, true)"
            >
              <th scope="row" class="name-cell">
                <button
                  v-if="entry.isDir"
                  type="button"
                  class="entry-link dir"
                  @click="loadDirectory(entry.fullPath, true)"
                >
                  <component :is="entryIcon(entry)" class="entry-ico" aria-hidden="true" />
                  <span class="fname-wrap">
                    <span class="fname-stem">{{ entry.name }}</span>
                  </span>
                </button>
                <button
                  v-else
                  type="button"
                  class="entry-link file"
                  title="点击或双击在线编辑此文件"
                  @click="emit('editFile', entry.fullPath)"
                >
                  <component :is="entryIcon(entry)" class="entry-ico" aria-hidden="true" />
                  <span class="fname-wrap">
                    <span class="fname-stem">{{ splitFileExtension(entry.name).stem }}</span>{{ splitFileExtension(entry.name).ext }}
                  </span>
                </button>
              </th>
              <td data-label="类型" class="type-cell" :data-dir="entry.isDir">
                {{
                  entry.kind === "symlink"
                    ? entry.isDir
                      ? "软链目录"
                      : "软链"
                    : entry.kind === "dir"
                      ? "目录"
                      : "文件"
                }}
              </td>
              <td data-label="大小" class="num-cell size-cell">
                {{ entry.isDir ? "—" : formatBytes(entry.size) }}
              </td>
              <td data-label="权限" class="num-cell">
                {{ formatMode(entry.permissions) }}
              </td>
              <td data-label="操作" class="ops-cell">
                <div class="row-actions">
                  <button
                    v-if="!entry.isDir"
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn is-edit"
                    title="编辑"
                    aria-label="编辑"
                    @click="emit('editFile', entry.fullPath)"
                  >
                    <FilePen />
                  </button>
                  <button
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn"
                    :title="entry.isDir ? '下载目录' : '下载'"
                    :aria-label="entry.isDir ? '下载目录' : '下载'"
                    @click="handleDownload(entry)"
                  >
                    <Download />
                  </button>
                  <button
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn"
                    title="填路径到命令行"
                    aria-label="填路径到命令行"
                    @click="sendPathToCommand(entry)"
                  >
                    <CornerDownLeft />
                  </button>
                  <button
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn"
                    title="重命名"
                    aria-label="重命名"
                    @click="beginRename(entry)"
                  >
                    <PencilLine />
                  </button>
                  <button
                    type="button"
                    class="btn btn-danger-ghost btn-icon btn-sm row-btn"
                    title="删除"
                    aria-label="删除"
                    @click="requestDelete(entry)"
                  >
                    <Trash2 />
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <!-- Collapsible transfer drawer -->
    <div v-if="tabTransfers.length > 0" class="transfer-drawer" aria-label="文件传输队列">
      <div class="transfer-head">
        <button
          type="button"
          class="tx-toggle"
          :aria-expanded="transfersExpanded"
          @click="transfersExpanded = !transfersExpanded"
        >
          <ChevronRight class="tx-chevron" aria-hidden="true" />
          <ArrowDownUp class="tx-head-icon" aria-hidden="true" />
          <strong>传输队列</strong>
          <span class="badge badge-pill" :class="{ 'badge-accent': runningTransferCount > 0 }">
            {{
              runningTransferCount > 0
                ? `${runningTransferCount} 进行中 / 共 ${tabTransfers.length}`
                : `${tabTransfers.length} 项`
            }}
          </span>
        </button>
        <button type="button" class="btn btn-ghost btn-sm" @click="transfersStore.clearFinished()">
          <BrushCleaning />
          清理已完成
        </button>
      </div>

      <ul v-show="transfersExpanded" class="transfer-list">
        <li v-for="tx in tabTransfers" :key="tx.transferId" class="tx-item" :data-status="tx.status">
          <span
            class="tx-dir"
            :data-dir="tx.direction"
            aria-hidden="true"
          >
            <ArrowUp v-if="tx.direction === 'upload'" />
            <ArrowDown v-else />
          </span>

          <div class="tx-main">
            <div class="tx-line">
              <strong class="tx-name" :title="tx.remotePath">{{ tx.fileName }}</strong>
              <span class="tx-kind">
                {{
                  tx.direction === "upload"
                    ? tx.isDir
                      ? "上传目录"
                      : "上传"
                    : tx.isDir
                      ? "下载目录"
                      : "下载"
                }}
              </span>
              <span
                v-if="tx.filesTotal !== undefined"
                class="tx-files-meta"
                :title="tx.currentFile"
              >
                {{ tx.filesDone ?? 0 }} / {{ tx.filesTotal }} 文件<template v-if="tx.currentFile && tx.status === 'running'"> · {{ tx.currentFile }}</template>
              </span>
              <span class="tx-stat" :data-status="tx.status">
                <template v-if="tx.status === 'running'">
                  {{ formatBytes(tx.transferredBytes) }} / {{ formatBytes(tx.totalBytes) }}
                  <span v-if="tx.speedBps > 0" class="tx-speed">
                    · {{ formatSpeed(tx.speedBps) }}
                  </span>
                </template>
                <template v-else-if="tx.status === 'completed'">
                  {{ formatBytes(tx.transferredBytes) }}
                  <span v-if="tx.speedBps > 0" class="tx-speed">
                    ({{ formatSpeed(tx.speedBps) }})
                  </span>
                </template>
                <template v-else>
                  <span class="tx-error" :title="tx.error || tx.status">{{ tx.error || tx.status }}</span>
                </template>
              </span>
            </div>

            <div
              class="meter tx-meter"
              role="progressbar"
              aria-valuemin="0"
              aria-valuemax="100"
              :aria-valuenow="transferPercent(tx)"
              :data-status="tx.status"
              :aria-label="`${tx.fileName} 传输进度`"
              :style="{ '--value': `${transferPercent(tx)}%` }"
            />
          </div>

          <div class="tx-ops">
            <span v-if="tx.status === 'running'" class="badge badge-accent tx-badge">
              <LoaderCircle class="spin" aria-hidden="true" />
              {{ transferPercent(tx) }}%
            </span>
            <span v-else-if="tx.status === 'completed'" class="badge badge-success tx-badge">
              <CircleCheck aria-hidden="true" />
              已完成
            </span>
            <span v-else-if="tx.status === 'cancelled'" class="badge badge-warn tx-badge">
              <Ban aria-hidden="true" />
              已取消
            </span>
            <span v-else class="badge badge-danger tx-badge">
              <CircleX aria-hidden="true" />
              {{ tx.status === "conflict" ? "冲突" : "失败" }}
            </span>

            <button
              v-if="tx.status === 'running'"
              type="button"
              class="btn btn-danger-ghost btn-icon btn-sm"
              title="取消传输"
              aria-label="取消传输"
              @click="transfersStore.cancel(tx.transferId)"
            >
              <X />
            </button>
            <button
              v-if="tx.status === 'failed' || tx.status === 'cancelled'"
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              title="重试"
              aria-label="重试"
              @click="transfersStore.retry(tx.transferId, () => loadDirectory(props.currentDir, true))"
            >
              <RotateCw />
            </button>
          </div>
        </li>
      </ul>
    </div>

    <dialog
      ref="deleteDialogRef"
      class="modal-dialog modal-sm"
      aria-labelledby="del-file-title"
      @close="handleDeleteDialogClose"
    >
      <header class="modal-header">
        <div class="modal-header-icon is-danger" aria-hidden="true"><Trash2 /></div>
        <div class="modal-heading">
          <h1 id="del-file-title" class="modal-title">
            确认删除远程{{ deletingEntry?.isDir ? "目录" : "文件" }}？
          </h1>
          <p class="modal-subtitle">此操作不可撤销</p>
        </div>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          title="关闭"
          aria-label="关闭"
          @click="deleteDialogRef?.close('cancel')"
        >
          <X />
        </button>
      </header>
      <div class="modal-body">
        <p class="del-path">
          将永久删除
          <code class="del-code">{{ deletingEntry?.fullPath }}</code>
          <span v-if="deletingEntry?.isDir">（包含其下所有子文件与子目录）</span>
        </p>
      </div>
      <form method="dialog" class="modal-actions">
        <button type="submit" value="cancel" class="btn" autofocus>取消</button>
        <button type="submit" value="delete" class="btn btn-danger">
          <Trash2 />
          确认删除
        </button>
      </form>
    </dialog>
  </section>
</template>

<style scoped>
/* ================= Panel shell ================= */
.file-panel {
  position: relative;
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--bg-surface);
  color: var(--text-primary);
}

.file-panel.drag-over {
  outline: 2px dashed var(--accent);
  outline-offset: -3px;
}

.drop-overlay {
  position: absolute;
  inset: 0;
  z-index: 10;
  display: grid;
  place-items: center;
  background: color-mix(in srgb, var(--bg-surface) 86%, transparent);
  backdrop-filter: blur(3px);
  pointer-events: none;
}

.drop-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 20px 32px;
  border: 1.5px dashed color-mix(in srgb, var(--accent) 60%, transparent);
  border-radius: var(--radius-lg);
  background: var(--bg-overlay);
  box-shadow: var(--shadow-md);
  color: var(--text-primary);
  font-size: var(--fs-lg);
}

.drop-icon {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  margin-bottom: 6px;
  border-radius: var(--radius-lg);
  background: var(--accent-soft);
  color: var(--accent);
}

.drop-icon > svg {
  width: 20px;
  height: 20px;
}

.drop-hint {
  font-size: var(--fs-sm);
  color: var(--text-muted);
}

.drop-hint code {
  font-family: var(--font-mono);
  color: var(--text-secondary);
}

/* ================= Header strip ================= */
.panel-header {
  display: flex;
  flex-direction: column;
  flex: none;
}

.header-strip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 36px;
  padding: 4px 8px 4px 12px;
  background: color-mix(in srgb, var(--bg-elevated) 45%, var(--bg-surface));
  border-bottom: 1px solid var(--border-subtle);
}

.strip-left,
.strip-right {
  display: flex;
  align-items: center;
  gap: 8px;
  min-inline-size: 0;
}

.strip-left {
  flex: 1 1 auto;
}

.strip-right {
  flex: none;
  gap: 2px;
}

.panel-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex: none;
  font-size: var(--fs-sm);
  font-weight: 600;
  color: var(--text-secondary);
}

.panel-title > svg {
  width: 14px;
  height: 14px;
  color: var(--accent);
}

.breadcrumbs {
  display: flex;
  align-items: center;
  gap: 1px;
  min-inline-size: 0;
  overflow-x: auto;
  scrollbar-width: none;
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
}

.crumb-sep {
  color: var(--text-faint);
  user-select: none;
}

.crumb-btn {
  flex: none;
  height: 22px;
  padding: 0 5px;
  border: 0;
  border-radius: var(--radius-xs);
  background: transparent;
  color: var(--text-muted);
  font: inherit;
  white-space: nowrap;
  cursor: pointer;
  outline-offset: -2px;
  transition:
    background-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out);
}

.crumb-btn:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}

.crumb-btn.is-current {
  color: var(--text-primary);
  font-weight: 500;
}

.count-badge {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.follow-btn[aria-pressed="true"] {
  background: var(--accent-soft);
  color: var(--accent);
}

.follow-btn[aria-pressed="true"]:hover:not(:disabled) {
  background: var(--accent-soft-strong);
  color: var(--accent);
}

.tb-sep {
  flex: none;
  width: 1px;
  height: 18px;
  margin: 0 4px;
  background: var(--border-color);
}

/* ================= Toolbar ================= */
.toolbar {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border-subtle);
}

.tb-group {
  display: flex;
  align-items: center;
  gap: 2px;
  flex: none;
}

.tb-group .btn-primary {
  margin-inline-end: 4px;
}

.path-form {
  flex: 2 1 220px;
  min-width: 160px;
}

.path-input {
  font-variant-numeric: tabular-nums;
}

.filter-box {
  flex: 1 1 160px;
  min-width: 140px;
}

.toggle-btn {
  flex: none;
}

.toggle-btn:has(input:focus-visible) {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

/* ================= Inline forms ================= */
.inline-form {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  padding: 7px 12px;
  font-size: var(--fs-sm);
  background: color-mix(in srgb, var(--accent-soft) 60%, var(--bg-surface));
  border-bottom: 1px solid var(--border-subtle);
}

.inline-icon {
  width: 15px;
  height: 15px;
  flex: none;
  color: var(--accent);
}

.inline-form label {
  flex: none;
  font-weight: 500;
  color: var(--text-secondary);
}

.inline-form label code {
  font-family: var(--font-mono);
  color: var(--text-primary);
}

.inline-hint {
  font-weight: 400;
  color: var(--text-faint);
}

.inline-form input {
  flex: 0 1 300px;
  min-width: 180px;
  width: auto;
}

/* ================= States ================= */
.state-box {
  flex: 1;
  display: grid;
  place-items: center;
  padding: 16px;
}

.empty-state.is-warn > .empty-icon {
  border-color: transparent;
  background: var(--warn-bg);
  color: var(--warn);
}

.state-title {
  font-weight: 600;
  color: var(--text-primary);
}

.state-detail {
  max-width: 520px;
  font-size: var(--fs-sm);
  color: var(--text-muted);
}

.panel-content {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.callout.strip {
  margin: 8px 10px 0;
  padding: 6px 10px;
}

/* ================= File table ================= */
.table-wrapper {
  flex: 1 1 auto;
  min-height: 0;
  overflow: auto;
  max-inline-size: 100%;
  container-type: inline-size;
  outline-offset: -2px;
}

.file-table {
  width: 100%;
  table-layout: fixed;
  border-collapse: separate;
  border-spacing: 0;
  font-size: var(--fs-md);
}

.col-type {
  width: 84px;
}

.col-size {
  width: 96px;
}

.col-perm {
  width: 64px;
}

.col-ops {
  width: 148px;
}

.file-table thead {
  position: sticky;
  inset-block-start: 0;
  z-index: 1;
}

.file-table thead th {
  height: 28px;
  padding: 0 12px;
  background: color-mix(in srgb, var(--bg-elevated) 55%, var(--bg-surface));
  border-bottom: 1px solid var(--border-color);
  font-size: var(--fs-xs);
  font-weight: 500;
  color: var(--text-faint);
  text-align: start;
  white-space: nowrap;
}

.file-table thead th.col-size {
  text-align: end;
}

.file-table tbody th,
.file-table tbody td {
  height: 30px;
  padding: 0 12px;
  text-align: start;
  border-bottom: 1px solid var(--border-subtle);
  white-space: nowrap;
  font-weight: 400;
}

.file-row {
  transition: background-color var(--dur-fast) var(--ease-out);
}

.file-row:hover {
  background: var(--bg-hover);
}

.file-row:focus-within {
  background: var(--accent-soft);
}

.name-cell {
  min-inline-size: 0;
  overflow: hidden;
}

.entry-link {
  display: flex;
  align-items: center;
  gap: 8px;
  max-width: 100%;
  min-inline-size: 0;
  height: 24px;
  padding: 0 4px;
  margin-inline-start: -4px;
  border: 0;
  border-radius: var(--radius-xs);
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  text-align: start;
  cursor: pointer;
  outline-offset: -2px;
}

.entry-link.dir {
  font-weight: 500;
}

.entry-link:hover .fname-wrap {
  color: var(--accent);
}

.entry-ico {
  flex: none;
  width: 15px;
  height: 15px;
  color: var(--text-faint);
}

.entry-link.dir .entry-ico {
  color: var(--accent);
}

.fname-wrap {
  display: flex;
  min-inline-size: 0;
  white-space: nowrap;
  transition: color var(--dur-fast) var(--ease-out);
}

.fname-stem {
  overflow: hidden;
  text-overflow: ellipsis;
}

.type-cell {
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

.type-cell[data-dir="true"] {
  color: var(--text-muted);
}

.num-cell {
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
}

.file-table tbody td.size-cell {
  text-align: end;
}

.row-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 2px;
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease-out);
}

.file-row:hover .row-actions,
.file-row:focus-within .row-actions {
  opacity: 1;
}

.row-btn.btn-icon.btn-sm {
  width: 24px;
  height: 24px;
  border-radius: var(--radius-sm);
}

.row-btn.is-edit {
  color: var(--accent);
}

.muted-cell {
  text-align: center;
}

.file-table tbody td.muted-cell {
  height: auto;
  border-bottom: 0;
  white-space: normal;
}

@container (width < 600px) {
  .file-table,
  .file-table thead,
  .file-table tbody,
  .file-table tr,
  .file-table th,
  .file-table td {
    display: block;
    width: auto;
  }

  .file-table thead {
    display: none;
  }

  .file-table tr {
    padding: 6px 10px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .file-table tbody th,
  .file-table tbody td {
    height: auto;
    padding: 2px 0;
    border-bottom: 0;
  }

  .file-table tbody td.size-cell {
    text-align: start;
  }

  .file-table td:not(.muted-cell)::before {
    content: attr(data-label) "：";
    font-family: var(--font-sans);
    color: var(--text-faint);
  }

  .row-actions {
    justify-content: flex-start;
    opacity: 1;
  }
}

/* ================= Transfer drawer ================= */
.transfer-drawer {
  flex: none;
  display: flex;
  flex-direction: column;
  max-height: 184px;
  border-top: 1px solid var(--border-color);
  background: color-mix(in srgb, var(--bg-elevated) 40%, var(--bg-surface));
}

.transfer-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: 34px;
  padding: 4px 8px 4px 6px;
  flex: none;
}

.tx-toggle {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: var(--control-h-sm);
  padding: 0 8px 0 4px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  font-size: var(--fs-sm);
  cursor: pointer;
  transition: background-color var(--dur-fast) var(--ease-out);
}

.tx-toggle:hover {
  background: var(--bg-hover);
}

.tx-toggle strong {
  font-weight: 600;
}

.tx-chevron {
  width: 14px;
  height: 14px;
  color: var(--text-faint);
  transition: transform var(--dur) var(--ease-out);
}

.tx-toggle[aria-expanded="true"] .tx-chevron {
  transform: rotate(90deg);
}

.tx-head-icon {
  width: 14px;
  height: 14px;
  color: var(--text-muted);
}

.transfer-list {
  margin: 0;
  padding: 0 8px 8px;
  list-style: none;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
}

.tx-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 6px;
  border-top: 1px solid var(--border-subtle);
  border-radius: var(--radius-sm);
}

.tx-item:first-child {
  border-top: 0;
}

.tx-item:hover {
  background: var(--bg-hover);
}

.tx-dir {
  display: grid;
  place-items: center;
  flex: none;
  width: 24px;
  height: 24px;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--accent);
}

.tx-dir[data-dir="download"] {
  background: var(--success-bg);
  color: var(--success);
}

.tx-dir > svg {
  width: 14px;
  height: 14px;
}

.tx-main {
  flex: 1 1 auto;
  min-inline-size: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.tx-line {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-inline-size: 0;
  font-size: var(--fs-sm);
}

.tx-name {
  min-inline-size: 0;
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 500;
}

.tx-kind {
  flex: none;
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

.tx-files-meta {
  flex: 1 1 auto;
  min-inline-size: 0;
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tx-stat {
  margin-inline-start: auto;
  flex: none;
  max-width: 50%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
}

.tx-error {
  font-family: var(--font-sans);
  color: var(--danger);
}

.tx-stat[data-status="cancelled"] .tx-error {
  color: var(--warn);
}

.tx-speed {
  color: var(--accent);
}

.tx-meter {
  height: 3px;
}

.tx-meter[data-status="completed"] {
  --meter-color: var(--success);
}

.tx-meter[data-status="failed"],
.tx-meter[data-status="conflict"] {
  --meter-color: var(--danger-solid);
}

.tx-meter[data-status="cancelled"] {
  --meter-color: var(--warn);
}

.tx-ops {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}

.tx-badge {
  font-variant-numeric: tabular-nums;
}

/* ================= Delete dialog ================= */
.del-path {
  margin: 0;
  font-size: var(--fs-md);
  color: var(--text-secondary);
  line-height: 1.6;
}

.del-code {
  display: block;
  margin: 6px 0 4px;
  padding: 6px 10px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
  color: var(--text-primary);
  font-size: var(--fs-sm);
  word-break: break-all;
}
</style>
