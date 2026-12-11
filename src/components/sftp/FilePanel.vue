<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  ArrowLeft,
  ArrowUp,
  ChevronDown,
  CircleAlert,
  Copy,
  CornerDownLeft,
  Download,
  Eye,
  EyeOff,
  FilePen,
  FilePlus,
  FolderInput,
  FolderOpen,
  FolderPlus,
  FolderSearch,
  FolderUp,
  Info,
  ListChecks,
  LoaderCircle,
  LocateFixed,
  Maximize2,
  Minimize2,
  MoreVertical,
  PencilLine,
  RefreshCw,
  Search as SearchIcon,
  ServerOff,
  Shield,
  Star,
  Trash2,
  Unplug,
  Upload,
  X,
} from "@lucide/vue";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import type { SftpEntry } from "@/api/completion";
import { isTauriRuntime } from "@/api/health";
import { extractUploadFileName, sftpDefaultDownloadPath } from "@/api/mobile";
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
import {
  joinSafeLocalDownloadPath,
  sanitizeSuggestedFileName,
} from "@/utils/sftpPath";
import ContextMenu, { type ContextMenuEntry } from "@/components/common/ContextMenu.vue";
import ChmodModal from "@/components/sftp/ChmodModal.vue";
import TransferQueuePanel from "@/components/sftp/TransferQueuePanel.vue";
import { useI18n } from "@/i18n";
import { useTransfersStore } from "@/stores/transfers";
import type { ErrorPayload } from "@/types/session";
import {
  entryIcon,
  formatBytes,
  formatMode,
  formatModifiedAt,
  formatModifiedAtIso,
  joinPosix,
  loadSftpBookmarks,
  normalizeBookmarkPath,
  removeSftpBookmark,
  sortSftpEntries,
  splitFileExtension,
  toggleSftpBookmark,
  type SftpSortDirection,
  type SftpSortKey,
} from "@/utils/sftpFormat";

const props = defineProps<{
  tabId: string;
  hostScopeKey?: string;
  sessionId: string | null;
  isConnected: boolean;
  currentDir: string;
  remoteCwd?: string | null;
  followTerminalCwd?: boolean;
  maximized?: boolean;
  mobileStandalone?: boolean;
}>();

const emit = defineEmits<{
  "update:currentDir": [dir: string];
  "update:followTerminalCwd": [follow: boolean];
  homeDirDetected: [homeDir: string];
  insertPathToCommand: [quotedPath: string];
  editFile: [remotePath: string];
  toggleMaximize: [];
  collapse: [];
  backToTerminal: [];
}>();

const { locale, t } = useI18n();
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
const deletingEntries = ref<SftpEntry[]>([]);
const deleteDialogRef = ref<HTMLDialogElement | null>(null);
const chmodEntries = ref<SftpEntry[]>([]);
const contextMenuRef = ref<InstanceType<typeof ContextMenu> | null>(null);

// Multi-select state for batch operations (download / chmod / delete)
const selectedPaths = ref<Set<string>>(new Set());
let lastSelectedIndex = -1;

// Column sort state & accessible live announcement
const sortKey = ref<SftpSortKey>("name");
const sortDirection = ref<SftpSortDirection>("ascending");
const sortAnnouncement = ref("");

function sortColumnLabel(col: SftpSortKey): string {
  switch (col) {
    case "name":
      return t("sftp.sort.name");
    case "kind":
      return t("sftp.sort.kind");
    case "size":
      return t("sftp.sort.size");
    case "modifiedAt":
      return t("sftp.sort.modifiedAt");
  }
}

function handleSortColumn(col: SftpSortKey) {
  if (sortKey.value === col) {
    sortDirection.value =
      sortDirection.value === "ascending" ? "descending" : "ascending";
  } else {
    sortKey.value = col;
    sortDirection.value = "ascending";
  }
  const dirLabel =
    sortDirection.value === "ascending" ? t("sftp.sort.asc") : t("sftp.sort.desc");
  sortAnnouncement.value = t("sftp.sortAnnounce", {
    col: sortColumnLabel(col),
    dir: dirLabel,
    count: visibleEntries.value.length,
  });
}

// Per-host directory bookmarks
const bookmarkPopoverId = computed(() => `sftp-bookmarks-${props.tabId}`);
const bookmarkPopoverRef = ref<HTMLElement | null>(null);
const bookmarkScopeKey = computed(() => props.hostScopeKey?.trim() || props.tabId);
const bookmarks = ref<string[]>([]);

watch(
  bookmarkScopeKey,
  (scope) => {
    bookmarks.value = loadSftpBookmarks(scope);
  },
  { immediate: true },
);

const isCurrentDirBookmarked = computed(() =>
  bookmarks.value.includes(normalizeBookmarkPath(props.currentDir)),
);

function handleToggleCurrentBookmark() {
  bookmarks.value = toggleSftpBookmark(bookmarkScopeKey.value, props.currentDir);
}

function handleRemoveBookmark(path: string) {
  bookmarks.value = removeSftpBookmark(bookmarkScopeKey.value, path);
}

function handleJumpBookmark(path: string) {
  const pop = bookmarkPopoverRef.value as (HTMLElement & { hidePopover?: () => void }) | null;
  try {
    pop?.hidePopover?.();
  } catch {
    // ignore if popover is not open
  }
  void loadDirectory(path, true);
}

let unlistenDragDrop: (() => void) | null = null;
let isUnmounted = false;
let dirReqSeq = 0;

const visibleEntries = computed(() => {
  const base = showHidden.value
    ? entries.value
    : entries.value.filter((e) => !e.name.startsWith("."));
  const q = nameFilter.value.trim().toLowerCase();
  const filtered = q
    ? base.filter((e) => e.name.toLowerCase().includes(q))
    : base;
  return sortSftpEntries(filtered, sortKey.value, sortDirection.value);
});

const selectedEntries = computed(() =>
  visibleEntries.value.filter((e) => selectedPaths.value.has(e.fullPath)),
);

const allVisibleSelected = computed(
  () =>
    visibleEntries.value.length > 0 &&
    selectedEntries.value.length === visibleEntries.value.length,
);

const someVisibleSelected = computed(
  () => selectedEntries.value.length > 0 && !allVisibleSelected.value,
);

function clearSelection() {
  if (selectedPaths.value.size > 0) {
    selectedPaths.value = new Set();
  }
  lastSelectedIndex = -1;
}

function toggleSelectAll() {
  if (allVisibleSelected.value) {
    clearSelection();
  } else {
    selectedPaths.value = new Set(visibleEntries.value.map((e) => e.fullPath));
    lastSelectedIndex = visibleEntries.value.length - 1;
  }
}

function toggleSelectEntry(entry: SftpEntry, index: number, shiftKey = false) {
  const next = new Set(selectedPaths.value);
  if (shiftKey && lastSelectedIndex >= 0 && lastSelectedIndex < visibleEntries.value.length) {
    const start = Math.min(lastSelectedIndex, index);
    const end = Math.max(lastSelectedIndex, index);
    const shouldSelect = !next.has(entry.fullPath);
    for (let i = start; i <= end; i += 1) {
      const item = visibleEntries.value[i];
      if (!item) {
        continue;
      }
      if (shouldSelect) {
        next.add(item.fullPath);
      } else {
        next.delete(item.fullPath);
      }
    }
  } else if (next.has(entry.fullPath)) {
    next.delete(entry.fullPath);
  } else {
    next.add(entry.fullPath);
  }
  selectedPaths.value = next;
  lastSelectedIndex = index;
}

function handleTableKeydown(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null;
  if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) {
    return;
  }
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "a") {
    if (visibleEntries.value.length > 0) {
      event.preventDefault();
      selectedPaths.value = new Set(visibleEntries.value.map((e) => e.fullPath));
    }
  } else if (event.key === "Escape" && selectedPaths.value.size > 0) {
    event.preventDefault();
    clearSelection();
  }
}

const tabTransfers = computed(() =>
  transfersStore.items.filter((i) => i.tabId === props.tabId),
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

// Keep the current (deepest) crumb in view when the path is wider than the header strip (phones / narrow panels).
const breadcrumbsRef = ref<HTMLElement | null>(null);
let breadcrumbsObserver: ResizeObserver | null = null;

function pinBreadcrumbsToEnd() {
  const nav = breadcrumbsRef.value;
  if (nav && nav.scrollWidth > nav.clientWidth) {
    nav.scrollLeft = nav.scrollWidth;
  }
}

watch(
  breadcrumbs,
  async () => {
    await nextTick();
    pinBreadcrumbsToEnd();
  },
  { immediate: true },
);

watch(breadcrumbsRef, (nav) => {
  breadcrumbsObserver?.disconnect();
  breadcrumbsObserver = null;
  if (nav && typeof ResizeObserver !== "undefined") {
    breadcrumbsObserver = new ResizeObserver(() => pinBreadcrumbsToEnd());
    breadcrumbsObserver.observe(nav);
  }
});

onBeforeUnmount(() => {
  breadcrumbsObserver?.disconnect();
  breadcrumbsObserver = null;
});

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
    const prevDir = props.currentDir;
    entries.value = res.entries;
    truncated.value = res.truncated;
    totalSeen.value = res.totalSeen;
    pathInput.value = res.dirPath;
    if (res.dirPath !== prevDir) {
      clearSelection();
      emit("update:currentDir", res.dirPath);
    } else if (selectedPaths.value.size > 0) {
      // Prune removed paths after in-place refresh
      const liveSet = new Set(res.entries.map((e) => e.fullPath));
      const next = new Set<string>();
      for (const p of selectedPaths.value) {
        if (liveSet.has(p)) {
          next.add(p);
        }
      }
      selectedPaths.value = next;
    }
  } catch (err) {
    if (reqSeq !== dirReqSeq || sid !== props.sessionId) {
      return;
    }
    const payload = err as Partial<ErrorPayload> | undefined;
    if (payload?.code === "SFTP_UNAVAILABLE") {
      sftpUnavailableReason.value = payload.message || t("sftp.unavailableDefault");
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
      sftpUnavailableReason.value = payload.message || t("sftp.unavailableDefault");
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
    clearSelection();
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
      const name = extractUploadFileName(localPath);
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
  await requestDeleteMany([entry]);
}

async function requestDeleteMany(targets: SftpEntry[]) {
  if (targets.length === 0) {
    return;
  }
  deletingEntries.value = [...targets];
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
  const targets = deletingEntries.value;
  deletingEntries.value = [];
  if (choice !== "delete" || targets.length === 0 || !props.sessionId) {
    return;
  }
  errorText.value = null;
  const failures: string[] = [];
  for (const target of targets) {
    try {
      await sftpDelete(props.sessionId, target.fullPath, target.kind === "dir");
    } catch (err) {
      failures.push(`${target.name}: ${formatIpcError(err)}`);
    }
  }
  clearSelection();
  await loadDirectory(props.currentDir, true);
  if (failures.length > 0) {
    errorText.value =
      targets.length > 1
        ? t("sftp.batchDeleteFail", {
            failed: failures.length,
            total: targets.length,
            error: failures[0],
          })
        : failures[0];
  }
}

async function handleBatchDownload(targets: SftpEntry[]) {
  if (!props.sessionId || !props.isConnected || targets.length === 0) {
    return;
  }
  if (targets.length === 1) {
    await handleDownload(targets[0]);
    return;
  }
  const pickedDir = await openDialog({
    directory: true,
    multiple: false,
  });
  if (!pickedDir || Array.isArray(pickedDir)) {
    return;
  }
  const cleanLocalDir = pickedDir.replace(/[\\/]+$/, "");
  transfersExpanded.value = true;
  const skippedUnsafe: string[] = [];
  for (const entry of targets) {
    const destPath = joinSafeLocalDownloadPath(cleanLocalDir, entry.name);
    if (!destPath) {
      skippedUnsafe.push(entry.name);
      continue;
    }
    void transfersStore.startDownload({
      tabId: props.tabId,
      sessionId: props.sessionId,
      remotePath: entry.fullPath,
      localPath: destPath,
      isDir: entry.isDir,
    });
  }
  if (skippedUnsafe.length > 0) {
    errorText.value = t("sftp.unsafeRemoteName", {
      names: skippedUnsafe.join(", "),
    });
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
    const name = extractUploadFileName(localPath);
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
    const targetDir = joinSafeLocalDownloadPath(pickedDir, entry.name);
    if (!targetDir) {
      errorText.value = t("sftp.unsafeRemoteName", { names: entry.name });
      return;
    }
    transfersExpanded.value = true;
    void transfersStore.startDownload({
      tabId: props.tabId,
      sessionId: props.sessionId,
      remotePath: entry.fullPath,
      localPath: targetDir,
      isDir: true,
    });
    return;
  }
  let localPath: string | null = null;
  const safeDefaultName = sanitizeSuggestedFileName(entry.name);
  try {
    localPath = await saveDialog({ defaultPath: safeDefaultName });
  } catch {
    // Mobile platforms (Android/iOS) without a native save-as dialog fall back to the app Downloads directory.
    try {
      localPath = await sftpDefaultDownloadPath(safeDefaultName);
    } catch (err) {
      errorText.value = formatIpcError(err);
      return;
    }
  }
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

async function copyRemotePath(path: string) {
  try {
    await navigator.clipboard.writeText(path);
  } catch {
    errorText.value = t("sftp.clipboardFail");
  }
}

function openEntryContextMenu(event: MouseEvent, entry: SftpEntry) {
  if (!props.isConnected || Boolean(sftpUnavailableReason.value)) {
    return;
  }
  event.preventDefault();
  event.stopPropagation();

  if (selectedEntries.value.length > 1 && selectedPaths.value.has(entry.fullPath)) {
    const batchTargets = [...selectedEntries.value];
    const batchItems: ContextMenuEntry[] = [
      {
        id: "batch-download",
        label: t("sftp.ctx.batchDownload", { count: batchTargets.length }),
        icon: Download,
        onSelect: () => {
          void handleBatchDownload(batchTargets);
        },
      },
      {
        id: "batch-copy-paths",
        label: t("sftp.ctx.batchCopyPaths", { count: batchTargets.length }),
        icon: Copy,
        onSelect: () => {
          void copyRemotePath(batchTargets.map((e) => e.fullPath).join("\n"));
        },
      },
      { type: "separator", id: "sep-batch-edit" },
      {
        id: "batch-chmod",
        label: t("sftp.ctx.batchChmod", { count: batchTargets.length }),
        icon: Shield,
        onSelect: () => {
          chmodEntries.value = batchTargets;
        },
      },
      {
        id: "batch-clear",
        label: t("sftp.ctx.batchClear"),
        icon: X,
        onSelect: () => {
          clearSelection();
        },
      },
      { type: "separator", id: "sep-batch-danger" },
      {
        id: "batch-delete",
        label: t("sftp.ctx.batchDelete", { count: batchTargets.length }),
        icon: Trash2,
        danger: true,
        onSelect: () => {
          void requestDeleteMany(batchTargets);
        },
      },
    ];
    void contextMenuRef.value?.openAt(
      event.clientX,
      event.clientY,
      batchItems,
      event.currentTarget as HTMLElement | null,
    );
    return;
  }

  const items: ContextMenuEntry[] = [
    entry.isDir
      ? {
          id: "open-dir",
          label: t("sftp.ctx.openDir"),
          icon: FolderOpen,
          onSelect: () => {
            void loadDirectory(entry.fullPath, true);
          },
        }
      : {
          id: "edit-file",
          label: t("sftp.ctx.editFile"),
          icon: FilePen,
          onSelect: () => {
            emit("editFile", entry.fullPath);
          },
        },
    {
      id: "download",
      label: entry.isDir ? t("sftp.ctx.downloadDir") : t("sftp.ctx.downloadFile"),
      icon: Download,
      onSelect: () => {
        void handleDownload(entry);
      },
    },
    { type: "separator", id: "sep-nav" },
    {
      id: "copy-path",
      label: t("sftp.ctx.copyPath"),
      icon: Copy,
      onSelect: () => {
        void copyRemotePath(entry.fullPath);
      },
    },
    {
      id: "fill-cmd",
      label: t("sftp.ctx.fillCmd"),
      icon: CornerDownLeft,
      onSelect: () => {
        sendPathToCommand(entry);
      },
    },
    { type: "separator", id: "sep-edit" },
    {
      id: "chmod",
      label: t("sftp.ctx.chmod"),
      icon: Shield,
      onSelect: () => {
        chmodEntries.value = [entry];
      },
    },
    {
      id: "rename",
      label: t("sftp.ctx.rename"),
      icon: PencilLine,
      onSelect: () => {
        beginRename(entry);
      },
    },
    { type: "separator", id: "sep-danger" },
    {
      id: "delete",
      label: entry.isDir ? t("sftp.ctx.deleteDir") : t("sftp.ctx.deleteFile"),
      icon: Trash2,
      danger: true,
      onSelect: () => {
        void requestDelete(entry);
      },
    },
  ];

  void contextMenuRef.value?.openAt(
    event.clientX,
    event.clientY,
    items,
    event.currentTarget as HTMLElement | null,
  );
}

function openEmptyContextMenu(event: MouseEvent) {
  if (!props.isConnected || Boolean(sftpUnavailableReason.value)) {
    return;
  }
  event.preventDefault();

  const items: ContextMenuEntry[] = [
    {
      id: "refresh",
      label: t("sftp.ctx.refreshDir"),
      icon: RefreshCw,
      onSelect: () => {
        void loadDirectory(props.currentDir, true);
      },
    },
    { type: "separator", id: "sep-new" },
    {
      id: "new-file",
      label: t("sftp.ctx.newFile"),
      icon: FilePlus,
      onSelect: () => {
        creatingDir.value = false;
        renamingEntry.value = null;
        creatingFile.value = true;
      },
    },
    {
      id: "new-dir",
      label: t("sftp.ctx.newDir"),
      icon: FolderPlus,
      onSelect: () => {
        creatingFile.value = false;
        renamingEntry.value = null;
        creatingDir.value = true;
      },
    },
    { type: "separator", id: "sep-upload" },
    {
      id: "upload-file",
      label: t("sftp.ctx.uploadFileHere"),
      icon: Upload,
      onSelect: () => {
        void handleUpload(false);
      },
    },
    {
      id: "upload-dir",
      label: t("sftp.ctx.uploadDirHere"),
      icon: FolderUp,
      onSelect: () => {
        void handleUpload(true);
      },
    },
    { type: "separator", id: "sep-copy" },
    {
      id: "copy-cur-dir",
      label: t("sftp.ctx.copyCurDir"),
      icon: Copy,
      onSelect: () => {
        void copyRemotePath(props.currentDir);
      },
    },
  ];

  void contextMenuRef.value?.openAt(
    event.clientX,
    event.clientY,
    items,
    event.currentTarget as HTMLElement | null,
  );
}

defineExpose({
  refresh: () => loadDirectory(props.currentDir, true),
});
</script>

<template>
  <section
    ref="panelRef"
    class="file-panel"
    :class="{ 'drag-over': isDragOver, 'is-mobile': Boolean(props.mobileStandalone) }"
    :aria-label="t('sftp.panelAria')"
  >
    <div v-if="isDragOver" class="drop-overlay" aria-live="polite">
      <div class="drop-card">
        <span class="drop-icon" aria-hidden="true"><Upload /></span>
        <strong>{{ t("sftp.dropTitle") }}</strong>
        <span class="drop-hint">
          {{ t("sftp.dropTarget") }} <code>{{ props.currentDir }}</code>
        </span>
        <span class="drop-hint">{{ t("sftp.dropHint") }}</span>
      </div>
    </div>

    <header class="panel-header">
      <!-- Header strip: title + breadcrumb + panel controls -->
      <div class="header-strip">
        <div class="strip-left">
          <button
            v-if="props.mobileStandalone"
            type="button"
            class="btn btn-ghost btn-sm mobile-back-btn"
            :aria-label="t('sftp.backToTermAria')"
            @click="emit('backToTerminal')"
          >
            <ArrowLeft aria-hidden="true" />
            <span>{{ t("sftp.backToTermLabel") }}</span>
          </button>
          <span v-else class="panel-title">
            <FolderOpen aria-hidden="true" />
            {{ t("sftp.title") }}
          </span>

          <nav ref="breadcrumbsRef" class="breadcrumbs" :aria-label="t('sftp.breadcrumbsAria')">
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
            {{ t("sftp.itemCount", { count: visibleEntries.length }) }}
          </span>
        </div>

        <div class="strip-right">
          <button
            type="button"
            class="btn btn-ghost btn-sm follow-btn"
            :aria-pressed="Boolean(props.followTerminalCwd)"
            :title="t('sftp.followTitle')"
            @click="emit('update:followTerminalCwd', !props.followTerminalCwd)"
          >
            <LocateFixed />
            <span class="btn-label">{{ t("sftp.followLabel") }}</span>
          </button>

          <template v-if="!props.mobileStandalone">
            <span class="tb-sep" aria-hidden="true" />

            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              :aria-pressed="Boolean(props.maximized)"
              :title="props.maximized ? t('sftp.restoreHeight') : t('sftp.maximizePanel')"
              :aria-label="props.maximized ? t('sftp.restoreHeight') : t('sftp.maximizePanel')"
              @click="emit('toggleMaximize')"
            >
              <Minimize2 v-if="props.maximized" />
              <Maximize2 v-else />
            </button>

            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              :title="t('sftp.collapsePanel')"
              :aria-label="t('sftp.collapsePanel')"
              @click="emit('collapse')"
            >
              <ChevronDown />
            </button>
          </template>
        </div>
      </div>

      <!-- Toolbar: navigation, path, filter, actions -->
      <div class="toolbar">
        <div class="tb-group">
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            :title="t('sftp.goUp')"
            :aria-label="t('sftp.goUp')"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason) || props.currentDir === '/'"
            @click="goUp"
          >
            <ArrowUp />
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            :title="loading ? t('sftp.refreshing') : t('common.refresh')"
            :aria-label="loading ? t('sftp.refreshing') : t('common.refresh')"
            :disabled="!props.isConnected || loading"
            @click="loadDirectory(props.currentDir, true)"
          >
            <RefreshCw :class="{ spin: loading }" />
          </button>
        </div>

        <span class="tb-sep" aria-hidden="true" />

        <form class="path-form" @submit.prevent="submitPathJump">
          <label :for="`sftp-path-${props.tabId}`" class="visually-hidden">{{ t("sftp.jumpDirLabel") }}</label>
          <div class="input-icon-wrap">
            <FolderInput aria-hidden="true" />
            <input
              :id="`sftp-path-${props.tabId}`"
              v-model="pathInput"
              type="text"
              class="path-input mono"
              placeholder="/path/to/dir"
              :title="t('sftp.jumpDirTitle')"
              autocorrect="off"
              autocapitalize="none"
              spellcheck="false"
              :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            />
          </div>
        </form>

        <div class="tb-group bookmark-group">
          <button
            type="button"
            class="btn btn-ghost btn-icon bookmark-star-btn"
            :aria-pressed="isCurrentDirBookmarked"
            :title="isCurrentDirBookmarked ? t('sftp.bookmarkRemoveCur') : t('sftp.bookmarkAddCur')"
            :aria-label="isCurrentDirBookmarked ? t('sftp.bookmarkRemoveCur') : t('sftp.bookmarkAddCurShort')"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            @click="handleToggleCurrentBookmark"
          >
            <Star aria-hidden="true" />
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-sm bookmark-list-btn"
            :popovertarget="bookmarkPopoverId"
            :title="t('sftp.bookmarksTitle')"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
          >
            <span>{{ t("sftp.bookmarksLabel") }}</span>
            <span v-if="bookmarks.length > 0" class="badge bookmark-count">{{ bookmarks.length }}</span>
          </button>
          <div
            :id="bookmarkPopoverId"
            ref="bookmarkPopoverRef"
            popover="auto"
            class="bookmark-popover"
          >
            <div class="bookmark-pop-head">
              <strong>{{ t("sftp.bookmarksTitle") }}</strong>
              <button
                type="button"
                class="btn btn-ghost btn-sm"
                @click="handleToggleCurrentBookmark"
              >
                <Star :size="12" aria-hidden="true" />
                {{ isCurrentDirBookmarked ? t("sftp.bookmarkRemoveBtn") : t("sftp.bookmarkAddBtn") }}
              </button>
            </div>
            <p v-if="bookmarks.length === 0" class="bookmark-empty">
              {{ t("sftp.bookmarksEmpty") }}
            </p>
            <ul v-else class="bookmark-items">
              <li v-for="bm in bookmarks" :key="bm" class="bookmark-item">
                <button
                  type="button"
                  class="bookmark-jump mono"
                  :class="{ 'is-active': bm === normalizeBookmarkPath(props.currentDir) }"
                  :title="bm"
                  @click="handleJumpBookmark(bm)"
                >
                  {{ bm }}
                </button>
                <button
                  type="button"
                  class="btn btn-ghost btn-icon btn-sm"
                  :title="t('sftp.bookmarkRemoveItem')"
                  :aria-label="t('sftp.bookmarkRemoveItemAria', { path: bm })"
                  @click="handleRemoveBookmark(bm)"
                >
                  <X :size="12" aria-hidden="true" />
                </button>
              </li>
            </ul>
          </div>
        </div>

        <search class="filter-box">
          <label :for="`sftp-filter-${props.tabId}`" class="visually-hidden">{{ t("sftp.filterLabel") }}</label>
          <div class="input-icon-wrap">
            <SearchIcon aria-hidden="true" />
            <input
              :id="`sftp-filter-${props.tabId}`"
              v-model="nameFilter"
              type="search"
              class="filter-input"
              :placeholder="t('sftp.filterPlaceholder')"
              :title="t('sftp.filterTitle')"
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
          :title="showHidden ? t('sftp.hideDotfiles') : t('sftp.showDotfiles')"
        >
          <input v-model="showHidden" type="checkbox" class="visually-hidden" />
          <span class="visually-hidden">{{ t("sftp.showDotfiles") }}</span>
          <Eye v-if="showHidden" aria-hidden="true" />
          <EyeOff v-else aria-hidden="true" />
        </label>

        <span class="tb-sep" aria-hidden="true" />

        <div class="tb-group">
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            :title="t('sftp.newFile')"
            :aria-label="t('sftp.newFile')"
            :aria-pressed="creatingFile"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            @click="creatingDir = false; renamingEntry = null; creatingFile = !creatingFile"
          >
            <FilePlus />
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            :title="t('sftp.newDir')"
            :aria-label="t('sftp.newDir')"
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
            :title="t('sftp.uploadFile')"
            :disabled="!props.isConnected || Boolean(sftpUnavailableReason)"
            @click="handleUpload(false)"
          >
            <Upload />
            <span class="btn-label">{{ t("sftp.uploadLabel") }}</span>
          </button>
          <button
            type="button"
            class="btn btn-icon"
            :title="t('sftp.uploadDir')"
            :aria-label="t('sftp.uploadDir')"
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
      <label for="new-remote-dir">{{ t("sftp.createDirLabel") }}</label>
      <input
        id="new-remote-dir"
        v-model="newDirName"
        type="text"
        required
        :placeholder="t('sftp.createDirPlaceholder')"
        autocorrect="off"
        autocapitalize="none"
        spellcheck="false"
      />
      <button type="submit" class="btn btn-primary">{{ t("sftp.createDirBtn") }}</button>
      <button type="button" class="btn btn-ghost" @click="creatingDir = false">{{ t("common.cancel") }}</button>
    </form>

    <form v-if="creatingFile" class="inline-form" @submit.prevent="submitNewFileAndEdit">
      <FilePlus class="inline-icon" aria-hidden="true" />
      <label for="new-remote-file">{{ t("sftp.createFileLabel") }}<span class="inline-hint">{{ t("sftp.createFileHint") }}</span></label>
      <input
        id="new-remote-file"
        v-model="newFileName"
        type="text"
        required
        :placeholder="t('sftp.createFilePlaceholder')"
        autocorrect="off"
        autocapitalize="none"
        spellcheck="false"
      />
      <button type="submit" class="btn btn-primary">{{ t("sftp.openEditorBtn") }}</button>
      <button type="button" class="btn btn-ghost" @click="creatingFile = false">{{ t("common.cancel") }}</button>
    </form>

    <form v-if="renamingEntry" class="inline-form" @submit.prevent="commitRename">
      <PencilLine class="inline-icon" aria-hidden="true" />
      <label for="rename-remote-entry">{{ t("sftp.renameFrom") }} <code>{{ renamingEntry.name }}</code> {{ t("sftp.renameTo") }}</label>
      <input
        id="rename-remote-entry"
        v-model="renameValue"
        type="text"
        required
        autocorrect="off"
        autocapitalize="none"
        spellcheck="false"
      />
      <button type="submit" class="btn btn-primary">{{ t("sftp.confirmRename") }}</button>
      <button type="button" class="btn btn-ghost" @click="renamingEntry = null">{{ t("common.cancel") }}</button>
    </form>

    <div v-if="!props.isConnected" class="state-box">
      <div class="empty-state">
        <span class="empty-icon" aria-hidden="true"><Unplug /></span>
        <p>{{ t("sftp.disconnectedHint") }}</p>
      </div>
    </div>
    <div v-else-if="sftpUnavailableReason" class="state-box" role="status">
      <div class="empty-state is-warn">
        <span class="empty-icon" aria-hidden="true"><ServerOff /></span>
        <p class="state-title">{{ t("sftp.unavailableTitle") }}</p>
        <p class="state-detail">{{ t("sftp.unavailableDetail", { reason: sftpUnavailableReason }) }}</p>
      </div>
    </div>
    <div v-else class="panel-content">
      <p v-if="errorText" class="callout callout-danger strip" role="alert">
        <CircleAlert aria-hidden="true" />
        <span>{{ errorText }}</span>
      </p>
      <p v-if="truncated" class="callout callout-info strip">
        <Info aria-hidden="true" />
        <span>{{ t("sftp.truncatedNotice", { total: totalSeen, shown: entries.length }) }}</span>
      </p>

      <!-- Contextual batch action bar when 1+ entries are checked -->
      <div
        v-if="selectedEntries.length > 0"
        class="batch-bar"
        role="toolbar"
        :aria-label="t('sftp.batchBarAria')"
      >
        <span class="batch-count">
          <ListChecks aria-hidden="true" />
          {{ t("sftp.selectedPrefix") }} <strong>{{ selectedEntries.length }}</strong> {{ t("sftp.selectedSuffix") }}
        </span>
        <div class="batch-ops">
          <button
            type="button"
            class="btn btn-sm"
            @click="handleBatchDownload(selectedEntries)"
          >
            <Download />
            {{ t("sftp.batchDownload") }}
          </button>
          <button
            type="button"
            class="btn btn-sm"
            @click="chmodEntries = [...selectedEntries]"
          >
            <Shield />
            {{ t("sftp.batchChmod") }}
          </button>
          <button
            type="button"
            class="btn btn-sm"
            @click="copyRemotePath(selectedEntries.map((e) => e.fullPath).join('\n'))"
          >
            <Copy />
            {{ t("sftp.batchCopyPath") }}
          </button>
          <button
            type="button"
            class="btn btn-danger btn-sm"
            @click="requestDeleteMany(selectedEntries)"
          >
            <Trash2 />
            {{ t("sftp.batchDelete") }}
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            @click="clearSelection()"
          >
            <X />
            {{ t("sftp.batchClear") }}
          </button>
        </div>
      </div>

      <span class="visually-hidden" role="status">{{ sortAnnouncement }}</span>

      <div
        tabindex="0"
        role="region"
        :aria-label="t('sftp.tableRegionAria')"
        class="table-wrapper"
        @keydown="handleTableKeydown"
        @contextmenu="openEmptyContextMenu"
      >
        <table class="file-table">
          <caption class="visually-hidden">{{ t("sftp.tableCaption", { dir: props.currentDir }) }}</caption>
          <thead>
            <tr>
              <th scope="col" class="col-select">
                <input
                  type="checkbox"
                  class="row-check"
                  :checked="allVisibleSelected"
                  :indeterminate.prop="someVisibleSelected"
                  :disabled="visibleEntries.length === 0"
                  :aria-label="t('sftp.selectAllAria')"
                  :title="t('sftp.selectAllTitle')"
                  @change="toggleSelectAll"
                />
              </th>
              <th
                scope="col"
                class="col-name"
                :aria-sort="sortKey === 'name' ? sortDirection : undefined"
              >
                <button
                  type="button"
                  class="sort-btn"
                  aria-description="Sortable"
                  @click="handleSortColumn('name')"
                >
                  <span>{{ t("sftp.sort.name") }}</span>
                  <ArrowUp class="sort-ico" aria-hidden="true" />
                </button>
              </th>
              <th
                scope="col"
                class="col-type"
                :aria-sort="sortKey === 'kind' ? sortDirection : undefined"
              >
                <button
                  type="button"
                  class="sort-btn"
                  aria-description="Sortable"
                  @click="handleSortColumn('kind')"
                >
                  <span>{{ t("sftp.sort.kind") }}</span>
                  <ArrowUp class="sort-ico" aria-hidden="true" />
                </button>
              </th>
              <th
                scope="col"
                class="col-size"
                :aria-sort="sortKey === 'size' ? sortDirection : undefined"
              >
                <button
                  type="button"
                  class="sort-btn is-end"
                  aria-description="Sortable"
                  @click="handleSortColumn('size')"
                >
                  <span>{{ t("sftp.sort.size") }}</span>
                  <ArrowUp class="sort-ico" aria-hidden="true" />
                </button>
              </th>
              <th
                scope="col"
                class="col-mtime"
                :aria-sort="sortKey === 'modifiedAt' ? sortDirection : undefined"
              >
                <button
                  type="button"
                  class="sort-btn"
                  aria-description="Sortable"
                  @click="handleSortColumn('modifiedAt')"
                >
                  <span>{{ t("sftp.sort.modifiedAt") }}</span>
                  <ArrowUp class="sort-ico" aria-hidden="true" />
                </button>
              </th>
              <th scope="col" class="col-perm">{{ t("sftp.colPerm") }}</th>
              <th scope="col" class="col-ops"><span class="visually-hidden">{{ t("sftp.colOps") }}</span></th>
            </tr>
          </thead>
          <tbody>
            <tr v-if="loading && visibleEntries.length === 0">
              <td colspan="7" class="muted-cell">
                <div class="empty-state">
                  <span class="empty-icon" aria-hidden="true"><LoaderCircle class="spin" /></span>
                  <p>{{ t("sftp.loadingDir") }}</p>
                </div>
              </td>
            </tr>
            <tr v-else-if="visibleEntries.length === 0">
              <td colspan="7" class="muted-cell">
                <div class="empty-state">
                  <span class="empty-icon" aria-hidden="true">
                    <FolderSearch v-if="nameFilter.trim()" />
                    <FolderOpen v-else />
                  </span>
                  <p>
                    {{ nameFilter.trim() ? t("sftp.emptyFilter") : t("sftp.emptyDir") }}
                  </p>
                </div>
              </td>
            </tr>
            <tr
              v-for="(entry, idx) in visibleEntries"
              :key="entry.fullPath"
              class="file-row"
              :class="{ 'is-selected': selectedPaths.has(entry.fullPath) }"
              @dblclick="!entry.isDir ? emit('editFile', entry.fullPath) : loadDirectory(entry.fullPath, true)"
              @contextmenu="openEntryContextMenu($event, entry)"
            >
              <td class="select-cell" @click.stop>
                <input
                  type="checkbox"
                  class="row-check"
                  :checked="selectedPaths.has(entry.fullPath)"
                  :aria-label="t('sftp.selectEntryAria', { name: entry.name })"
                  @click="toggleSelectEntry(entry, idx, $event.shiftKey)"
                />
              </td>
              <th scope="row" class="name-cell">
                <button
                  v-if="entry.isDir"
                  type="button"
                  class="entry-link dir"
                  :title="entry.linkTarget ? `${entry.name} → ${entry.linkTarget}` : entry.name"
                  @click="loadDirectory(entry.fullPath, true)"
                >
                  <component :is="entryIcon(entry)" class="entry-ico" aria-hidden="true" />
                  <span class="fname-wrap">
                    <span class="fname-stem">{{ entry.name }}</span>
                  </span>
                  <span v-if="entry.linkTarget" class="symlink-target mono">
                    → {{ entry.linkTarget }}
                  </span>
                </button>
                <button
                  v-else
                  type="button"
                  class="entry-link file"
                  :title="
                    entry.linkTarget
                      ? t('sftp.editSymlinkTitle', { name: entry.name, target: entry.linkTarget })
                      : t('sftp.editFileTitle')
                  "
                  @click="emit('editFile', entry.fullPath)"
                >
                  <component :is="entryIcon(entry)" class="entry-ico" aria-hidden="true" />
                  <span class="fname-wrap">
                    <span class="fname-stem">{{ splitFileExtension(entry.name).stem }}</span>{{ splitFileExtension(entry.name).ext }}
                  </span>
                  <span v-if="entry.linkTarget" class="symlink-target mono">
                    → {{ entry.linkTarget }}
                  </span>
                </button>
              </th>
              <td :data-label="t('sftp.sort.kind')" class="type-cell" :data-dir="entry.isDir">
                {{
                  entry.kind === "symlink"
                    ? entry.isDir
                      ? t("sftp.kindSymlinkDir")
                      : t("sftp.kindSymlink")
                    : entry.kind === "dir"
                      ? t("sftp.kindDir")
                      : t("sftp.kindFile")
                }}
              </td>
              <td :data-label="t('sftp.sort.size')" class="num-cell size-cell">
                {{ entry.isDir ? "—" : formatBytes(entry.size) }}
              </td>
              <td :data-label="t('sftp.sort.modifiedAt')" class="num-cell mtime-cell">
                <time
                  v-if="entry.modifiedAt"
                  :datetime="formatModifiedAtIso(entry.modifiedAt)"
                  :title="new Date(entry.modifiedAt * 1000).toLocaleString(locale === 'zh-CN' ? 'zh-CN' : 'en-US')"
                >
                  {{ formatModifiedAt(entry.modifiedAt) }}
                </time>
                <span v-else>—</span>
              </td>
              <td :data-label="t('sftp.colPerm')" class="num-cell">
                <button
                  type="button"
                  class="perm-btn"
                  :title="t('sftp.chmodBtnTitle', { name: entry.name })"
                  @click="chmodEntries = [entry]"
                >
                  {{ formatMode(entry.permissions) }}
                </button>
              </td>
              <td :data-label="t('sftp.colOps')" class="ops-cell">
                <div class="row-actions">
                  <button
                    v-if="!entry.isDir"
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn is-edit"
                    :title="t('common.edit')"
                    :aria-label="t('common.edit')"
                    @click="emit('editFile', entry.fullPath)"
                  >
                    <FilePen />
                  </button>
                  <button
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn"
                    :title="entry.isDir ? t('sftp.downloadDirAction') : t('sftp.downloadAction')"
                    :aria-label="entry.isDir ? t('sftp.downloadDirAction') : t('sftp.downloadAction')"
                    @click="handleDownload(entry)"
                  >
                    <Download />
                  </button>
                  <button
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn"
                    :title="t('sftp.sendPathAction')"
                    :aria-label="t('sftp.sendPathAction')"
                    @click="sendPathToCommand(entry)"
                  >
                    <CornerDownLeft />
                  </button>
                  <button
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn"
                    :title="t('sftp.ctx.rename')"
                    :aria-label="t('sftp.ctx.rename')"
                    @click="beginRename(entry)"
                  >
                    <PencilLine />
                  </button>
                  <button
                    type="button"
                    class="btn btn-danger-ghost btn-icon btn-sm row-btn"
                    :title="t('common.delete')"
                    :aria-label="t('common.delete')"
                    @click="requestDelete(entry)"
                  >
                    <Trash2 />
                  </button>
                  <button
                    v-if="props.mobileStandalone"
                    type="button"
                    class="btn btn-ghost btn-icon btn-sm row-btn"
                    :title="t('sftp.moreActionsTitle')"
                    :aria-label="t('sftp.moreActionsAria', { name: entry.name })"
                    @click="openEntryContextMenu($event, entry)"
                  >
                    <MoreVertical />
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <!-- Collapsible transfer drawer -->
    <TransferQueuePanel
      v-model:expanded="transfersExpanded"
      :transfers="tabTransfers"
      @clear-finished="transfersStore.clearFinished()"
      @pause="(id) => transfersStore.pause(id)"
      @cancel="(id) => transfersStore.cancel(id)"
      @retry="(id) => transfersStore.retry(id, () => loadDirectory(props.currentDir, true))"
    />

    <ContextMenu ref="contextMenuRef" :aria-label="t('sftp.contextMenuAria')" />

    <ChmodModal
      :session-id="props.sessionId"
      :entries="chmodEntries"
      @close="chmodEntries = []"
      @updated="() => void loadDirectory(props.currentDir, true)"
    />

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
            <template v-if="deletingEntries.length > 1">
              {{ t("sftp.delBatchTitle", { count: deletingEntries.length }) }}
            </template>
            <template v-else>
              {{ deletingEntries[0]?.isDir ? t("sftp.delDirTitle") : t("sftp.delFileTitle") }}
            </template>
          </h1>
          <p class="modal-subtitle">{{ t("sftp.delSubtitle") }}</p>
        </div>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          :title="t('common.close')"
          :aria-label="t('common.close')"
          @click="deleteDialogRef?.close('cancel')"
        >
          <X />
        </button>
      </header>
      <div class="modal-body">
        <template v-if="deletingEntries.length === 1">
          <p class="del-path">
            {{ t("sftp.delSinglePrefix") }}
            <code class="del-code">{{ deletingEntries[0]?.fullPath }}</code>
            <span v-if="deletingEntries[0]?.isDir">{{ t("sftp.delSingleDirSuffix") }}</span>
          </p>
        </template>
        <template v-else-if="deletingEntries.length > 1">
          <p class="del-path">{{ t("sftp.delBatchLead", { count: deletingEntries.length }) }}</p>
          <ul class="del-batch-list">
            <li v-for="item in deletingEntries.slice(0, 6)" :key="item.fullPath">
              <code class="del-code-inline">{{ item.fullPath }}</code>
              <span v-if="item.isDir" class="badge">{{ t("sftp.kindDir") }}</span>
            </li>
          </ul>
          <p v-if="deletingEntries.length > 6" class="del-more">
            {{ t("sftp.delMore", { count: deletingEntries.length - 6 }) }}
          </p>
        </template>
      </div>
      <form method="dialog" class="modal-actions">
        <button type="submit" value="cancel" class="btn" autofocus>{{ t("common.cancel") }}</button>
        <button type="submit" value="delete" class="btn btn-danger">
          <Trash2 />
          {{
            deletingEntries.length > 1
              ? t("sftp.delConfirmBatch", { count: deletingEntries.length })
              : t("sftp.delConfirmSingle")
          }}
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

/* ================= Batch selection bar ================= */
.batch-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
  padding: 5px 10px;
  background: color-mix(in srgb, var(--accent-soft) 72%, var(--bg-surface));
  border-bottom: 1px solid color-mix(in srgb, var(--accent) 30%, var(--border-color));
  flex: none;
}

.batch-count {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: var(--fs-sm);
  color: var(--text-primary);
}

.batch-count > svg {
  width: 14px;
  height: 14px;
  color: var(--accent);
}

.batch-ops {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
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

.col-select {
  width: 34px;
}

.col-type {
  width: 84px;
}

.col-size {
  width: 96px;
}

.col-mtime {
  width: 118px;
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

.file-table thead th:has(> button.sort-btn) {
  padding: 0;
}

.sort-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  width: 100%;
  min-height: 28px;
  padding: 0 12px;
  border: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  cursor: pointer;
  outline-offset: -2px;
  transition: color var(--dur-fast) var(--ease-out);
}

.sort-btn.is-end {
  justify-content: flex-end;
}

.sort-btn:hover {
  color: var(--text-primary);
}

.sort-btn:focus-visible {
  outline: 2px solid var(--accent);
}

.sort-ico {
  width: 12px;
  height: 12px;
  flex: none;
  opacity: 0;
  transition:
    opacity var(--dur-fast) var(--ease-out),
    transform var(--dur-fast) var(--ease-out);
}

.sort-btn:hover .sort-ico {
  opacity: 0.45;
}

th[aria-sort] .sort-btn {
  color: var(--text-primary);
}

th[aria-sort="ascending"] .sort-ico {
  opacity: 1;
  color: var(--accent);
  transform: rotate(0deg);
}

th[aria-sort="descending"] .sort-ico {
  opacity: 1;
  color: var(--accent);
  transform: rotate(180deg);
}

.symlink-target {
  flex: 0 1 auto;
  min-inline-size: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

.mtime-cell {
  font-size: var(--fs-xs);
}

/* Directory bookmarks popover (progressive enhancement with @supports) */
.bookmark-star-btn[aria-pressed="true"] {
  color: var(--warn);
}

.bookmark-star-btn[aria-pressed="true"] > svg {
  fill: currentColor;
}

.bookmark-list-btn {
  gap: 5px;
}

.bookmark-count {
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  padding: 0 5px;
}

.bookmark-popover {
  width: min(320px, calc(100vw - 24px));
  max-height: 280px;
  overflow-y: auto;
  padding: 8px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-overlay);
  color: var(--text-primary);
  box-shadow: var(--shadow-md);
}

@supports (position-area: block-end) {
  .bookmark-popover {
    inset: auto;
    margin: 4px 0 0;
    position-area: block-end span-inline-end;
    position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
  }
}

.bookmark-pop-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 2px 4px 6px;
  border-bottom: 1px solid var(--border-subtle);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.bookmark-empty {
  margin: 8px 4px 4px;
  font-size: var(--fs-xs);
  color: var(--text-muted);
}

.bookmark-items {
  list-style: none;
  margin: 6px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.bookmark-item {
  display: flex;
  align-items: center;
  gap: 4px;
}

.bookmark-jump {
  flex: 1 1 auto;
  min-width: 0;
  padding: 5px 8px;
  border: 0;
  border-radius: var(--radius-xs);
  background: transparent;
  color: var(--text-primary);
  font-size: var(--fs-xs);
  text-align: start;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}

.bookmark-jump:hover,
.bookmark-jump.is-active {
  background: var(--accent-soft);
  color: var(--accent);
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

.file-table thead th.col-select,
.file-table tbody td.select-cell {
  padding: 0 4px 0 10px;
  text-align: center;
}

.row-check {
  width: 14px;
  height: 14px;
  margin: 0;
  vertical-align: middle;
  accent-color: var(--accent-solid);
  cursor: pointer;
}

.file-row {
  transition: background-color var(--dur-fast) var(--ease-out);
}

.file-row.is-selected {
  background: color-mix(in srgb, var(--accent-soft) 75%, transparent);
}

.file-row:hover {
  background: var(--bg-hover);
}

.file-row.is-selected:hover {
  background: color-mix(in srgb, var(--accent-soft) 92%, var(--bg-hover));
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

.perm-btn {
  padding: 2px 5px;
  border: 1px solid transparent;
  border-radius: var(--radius-xs);
  background: transparent;
  color: inherit;
  font: inherit;
  cursor: pointer;
}

.perm-btn:hover {
  border-color: var(--border-color);
  background: var(--bg-elevated);
  color: var(--text-primary);
}

.perm-btn:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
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

  .file-table td:not(.muted-cell):not(.select-cell)::before {
    content: attr(data-label) "：";
    font-family: var(--font-sans);
    color: var(--text-faint);
  }

  .file-table tbody td.select-cell {
    padding: 0 0 2px;
    text-align: start;
  }

  .row-actions {
    justify-content: flex-start;
    gap: 6px;
    margin-top: 4px;
    opacity: 1;
  }

  .row-btn.btn-icon.btn-sm {
    width: 36px;
    height: 36px;
  }

  .entry-link {
    min-height: 36px;
    height: auto;
    padding: 4px 4px;
  }
}

.file-panel.is-mobile .mobile-back-btn {
  padding: 0 8px;
  flex: none;
}

/* ---------- Phone page (mobileStandalone): compact two-row toolbar ----------
   Row 1: [up][refresh][path........][hidden-files]
   Row 2: [filter......][new file][new dir][upload][upload dir] */
.file-panel.is-mobile .header-strip {
  gap: 6px;
  padding: 4px 6px 4px 4px;
}

.file-panel.is-mobile .strip-left {
  gap: 4px;
}

.file-panel.is-mobile .breadcrumbs {
  flex: 1 1 auto;
}

.file-panel.is-mobile .crumb-btn {
  height: 32px;
}

.file-panel.is-mobile .count-badge {
  flex: none;
}

.file-panel.is-mobile .toolbar {
  gap: 6px 4px;
  padding: 6px 8px;
}

.file-panel.is-mobile .toolbar > .tb-sep {
  display: none;
}

.file-panel.is-mobile .toolbar > .tb-group:first-child {
  order: 1;
}

.file-panel.is-mobile .path-form {
  order: 2;
  flex: 1 1 0;
  min-width: 0;
}

.file-panel.is-mobile .toggle-btn {
  order: 3;
}

/* Forced line break between the navigation row and the action row (portrait phones only;
   landscape phones have room for a single row) */
@media (max-width: 600px) {
  .file-panel.is-mobile .toolbar::after {
    content: "";
    order: 4;
    flex: 1 0 100%;
    height: 0;
  }
}

.file-panel.is-mobile .filter-box {
  order: 5;
  flex: 1 1 0;
  min-width: 0;
}

.file-panel.is-mobile .toolbar > .tb-group {
  order: 6;
}

.file-panel.is-mobile .toolbar > .tb-group .btn-primary {
  margin-inline-end: 0;
}

/* Inline mkdir / new-file / rename forms: label, input and buttons each get a full row */
.file-panel.is-mobile .inline-form {
  padding: 8px 10px;
}

.file-panel.is-mobile .inline-form label {
  flex: 1 1 0;
  min-width: 0;
  overflow-wrap: anywhere;
}

.file-panel.is-mobile .inline-form input {
  flex: 1 1 100%;
  min-width: 0;
}

.file-panel.is-mobile .inline-form .btn {
  flex: 1 1 0;
}

.file-panel.is-mobile .batch-bar {
  padding: 6px 8px;
}

.file-panel.is-mobile .batch-ops .btn {
  flex: 1 1 auto;
}

@media (max-width: 480px) {
  /* Icon-only "上传" / "跟随终端" on narrow phones (label kept for screen readers) */
  .file-panel.is-mobile .btn-label {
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

  .file-panel.is-mobile .follow-btn,
  .file-panel.is-mobile .toolbar .btn-primary {
    width: var(--control-h);
    padding: 0;
    flex: none;
  }

  .file-panel.is-mobile .follow-btn {
    width: var(--control-h-sm);
  }
}

/* ---------- Phone page: compact file rows ----------
   Line 1: [check] [icon  file name (wraps, never clipped)]
   Line 2:         [类型 · 大小 · 权限]          [row actions] (actions wrap below when too narrow) */
@container (width < 600px) {
  .file-panel.is-mobile .file-table tr.file-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: 6px;
    row-gap: 0;
    padding: 4px 6px 6px 2px;
  }

  .file-panel.is-mobile .file-table tbody td.select-cell {
    display: flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 36px;
    min-height: 40px;
    padding: 0;
  }

  .file-panel.is-mobile .file-table tbody td.select-cell .row-check {
    width: 20px;
    height: 20px;
  }

  .file-panel.is-mobile .file-table tbody th.name-cell {
    flex: 1 1 calc(100% - 42px);
    min-width: 0;
    padding: 0;
  }

  .file-panel.is-mobile .entry-link {
    width: 100%;
    min-height: 40px;
    margin-inline-start: 0;
    padding: 4px 2px;
  }

  .file-panel.is-mobile .fname-wrap {
    display: block;
    min-width: 0;
    white-space: normal;
    overflow-wrap: anywhere;
    line-height: 1.35;
  }

  .file-panel.is-mobile .fname-stem {
    overflow: visible;
  }

  .file-panel.is-mobile .file-table td.type-cell,
  .file-panel.is-mobile .file-table td.num-cell {
    flex: none;
    padding: 0;
    line-height: 1.4;
  }

  .file-panel.is-mobile .file-table td.type-cell {
    margin-inline-start: 42px;
  }

  .file-panel.is-mobile .file-table td.type-cell::before,
  .file-panel.is-mobile .file-table td.ops-cell::before {
    content: none;
  }

  .file-panel.is-mobile .file-table td.num-cell::before {
    content: "·";
    margin-inline-end: 6px;
    color: var(--text-faint);
  }

  .file-panel.is-mobile .perm-btn {
    min-height: 28px;
    border-color: var(--border-subtle);
  }

  .file-panel.is-mobile .file-table td.ops-cell {
    flex: 0 1 auto;
    margin-inline-start: auto;
    padding: 0;
  }

  .file-panel.is-mobile .row-actions {
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 2px;
    margin-top: 0;
  }
}

@media (hover: none), (pointer: coarse) {
  .row-actions {
    opacity: 1;
  }

  .row-btn.btn-icon.btn-sm {
    width: 40px;
    height: 40px;
  }

  .file-panel.is-mobile .row-btn.btn-icon.btn-sm {
    width: 38px;
    height: 38px;
  }
}

/* Landscape phones (short viewport): header + toolbar + transfer drawer would leave no room
   for the list, so the whole page scrolls as one column (toolbar scrolls away) while the
   transfer drawer stays pinned to the bottom. */
@media (pointer: coarse) and (max-height: 540px) {
  .file-panel.is-mobile {
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .file-panel.is-mobile .panel-content,
  .file-panel.is-mobile .table-wrapper {
    flex: none;
    min-height: auto;
  }

  .file-panel.is-mobile .table-wrapper {
    overflow: visible;
  }

  .file-panel.is-mobile .transfer-drawer {
    position: sticky;
    bottom: 0;
    z-index: 2;
    margin-top: auto;
    max-height: 34dvh;
  }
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

.del-batch-list {
  list-style: none;
  margin: 8px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.del-batch-list li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 4px 8px;
  border-radius: var(--radius-sm);
  background: var(--bg-sunken);
  border: 1px solid var(--border-subtle);
}

.del-code-inline {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.del-more {
  margin: 6px 0 0;
  font-size: var(--fs-xs);
  color: var(--text-faint);
}
</style>
