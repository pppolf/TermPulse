<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Terminal, type IDisposable, type ITheme } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { SearchAddon } from "@xterm/addon-search";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { WebglAddon } from "@xterm/addon-webgl";
import "@xterm/xterm/css/xterm.css";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import {
  Cable,
  ChevronDown,
  ChevronUp,
  ClipboardPaste,
  Columns2,
  Copy,
  Eraser,
  FileDown,
  Rows2,
  ScanText,
  Search as SearchIcon,
  TextWrap,
  TriangleAlert,
  X,
} from "@lucide/vue";
import { completionListPath, completionQueryHistory } from "@/api/completion";
import { isTauriRuntime } from "@/api/health";
import { exportSessionLog, openExternalUrl } from "@/api/hosts";
import { extractCursorContext, type CompletionCandidate } from "@/completion/draft";
import ContextMenu, { type ContextMenuEntry } from "@/components/common/ContextMenu.vue";
import {
  computeTerminalPatch,
  isSensitiveTerminalPrompt,
  updateInlineBuffer,
} from "@/completion/inlineTracker";
import {
  mergeCandidates,
  type HistoryCandidateDto,
  type MergedCandidate,
} from "@/completion/merger";
import {
  parseOsc7Cwd,
  parsePromptLineCwd,
  parseTitleCwd,
  resolveDetectedPath,
} from "@/completion/cwdDetector";
import { parseShellIntegrationOsc } from "@/completion/shellIntegration";
import { parseRemotePathQuery } from "@/completion/prototypeRules";
import { getRuleCandidates } from "@/completion/specs";
import TuiCompletionMenu from "@/components/terminal/TuiCompletionMenu.vue";
import { useI18n } from "@/i18n";
import { useHostsStore } from "@/stores/hosts";
import type { TerminalThemeId } from "@/types/host";
import {
  applyStickyModifiers,
  type StickyModifierState,
} from "@/utils/mobileKeys";

interface TerminalPalette {
  scheme: "dark" | "light";
  theme: ITheme;
}

const TERMINAL_THEMES: Record<TerminalThemeId, TerminalPalette> = {
  slate: {
    scheme: "dark",
    theme: {
      background: "#0b0c10",
      foreground: "#d6dae2",
      cursor: "#8d98ff",
      cursorAccent: "#0b0c10",
      selectionBackground: "rgba(110, 124, 255, 0.3)",
      black: "#1c1f27",
      red: "#f2757e",
      green: "#7dd3a0",
      yellow: "#e6c27a",
      blue: "#7aa2f7",
      magenta: "#bb9af7",
      cyan: "#6cd0dc",
      white: "#c5cad3",
      brightBlack: "#5c6372",
      brightRed: "#ff9199",
      brightGreen: "#9be6b8",
      brightYellow: "#f2d699",
      brightBlue: "#9dbcff",
      brightMagenta: "#d2b8ff",
      brightCyan: "#93e2ec",
      brightWhite: "#eef0f4",
    },
  },
  dracula: {
    scheme: "dark",
    theme: {
      background: "#282a36",
      foreground: "#f8f8f2",
      cursor: "#ff79c6",
      selectionBackground: "rgba(68, 71, 90, 0.72)",
      black: "#21222c",
      red: "#ff5555",
      green: "#50fa7b",
      yellow: "#f1fa8c",
      blue: "#bd93f9",
      magenta: "#ff79c6",
      cyan: "#8be9fd",
      white: "#f8f8f2",
    },
  },
  nord: {
    scheme: "dark",
    theme: {
      background: "#2e3440",
      foreground: "#d8dee9",
      cursor: "#88c0d0",
      selectionBackground: "rgba(136, 192, 208, 0.3)",
      black: "#3b4252",
      red: "#bf616a",
      green: "#a3be8c",
      yellow: "#ebcb8b",
      blue: "#81a1c1",
      magenta: "#b48ead",
      cyan: "#88c0d0",
      white: "#e5e9f0",
    },
  },
  onedark: {
    scheme: "dark",
    theme: {
      background: "#1e222a",
      foreground: "#abb2bf",
      cursor: "#61afef",
      selectionBackground: "rgba(97, 175, 239, 0.28)",
      black: "#282c34",
      red: "#e06c75",
      green: "#98c379",
      yellow: "#e5c07b",
      blue: "#61afef",
      magenta: "#c678dd",
      cyan: "#56b6c2",
      white: "#dcdfe4",
    },
  },
  "solarized-light": {
    scheme: "light",
    theme: {
      background: "#fdf6e3",
      foreground: "#586e75",
      cursor: "#268bd2",
      selectionBackground: "rgba(38, 139, 210, 0.22)",
      black: "#073642",
      red: "#dc322f",
      green: "#859900",
      yellow: "#b58900",
      blue: "#268bd2",
      magenta: "#d33682",
      cyan: "#2aa198",
      white: "#eee8d5",
    },
  },
};

const props = withDefaults(
  defineProps<{
    visible?: boolean;
    fontSize?: number;
    scrollback?: number;
    themeId?: TerminalThemeId;
    enableWebgl?: boolean;
    sessionId?: string | null;
    hostId?: string | null;
    username?: string | null;
    targetLabel?: string;
    isConnected?: boolean;
    homeDir?: string | null;
    remoteCwd?: string | null;
    enableInlinePopup?: boolean;
    copyOnSelect?: boolean;
    rightClickPaste?: boolean;
    isMobile?: boolean;
    stickyModifiers?: StickyModifierState;
  }>(),
  {
    visible: true,
    fontSize: 14,
    scrollback: 10000,
    themeId: "slate",
    enableWebgl: false,
    sessionId: null,
    hostId: null,
    username: null,
    targetLabel: "",
    isConnected: false,
    homeDir: null,
    remoteCwd: null,
    enableInlinePopup: true,
    copyOnSelect: false,
    rightClickPaste: false,
    isMobile: false,
    stickyModifiers: () => ({ ctrl: "off", alt: "off" }),
  },
);

const emit = defineEmits<{
  data: [text: string];
  resize: [size: { cols: number; rows: number }];
  alternateScreenChange: [isAlternate: boolean];
  cwdChange: [cwd: string];
  shellCommandFinish: [info: { exitCode: number | null; command: string | null }];
  splitRight: [];
  splitDown: [];
  openPortForwards: [];
  consumeModifiers: [consumed: { ctrl: boolean; alt: boolean }];
}>();

const { t } = useI18n();
const hostsStore = useHostsStore();

const activePalette = computed(
  () => TERMINAL_THEMES[props.themeId] ?? TERMINAL_THEMES.slate,
);

const stageRef = ref<HTMLElement | null>(null);
const containerRef = ref<HTMLDivElement | null>(null);
const searchInputRef = ref<HTMLInputElement | null>(null);
const pasteDialogRef = ref<HTMLDialogElement | null>(null);
const contextMenuRef = ref<InstanceType<typeof ContextMenu> | null>(null);
const toastMessage = ref<string | null>(null);
let toastTimer: ReturnType<typeof setTimeout> | null = null;
let copyOnSelectTimer: ReturnType<typeof setTimeout> | null = null;
let selectionDisposable: IDisposable | null = null;

const isMac =
  typeof navigator !== "undefined" && /Mac|iPhone|iPad/i.test(navigator.userAgent);

const showSearch = ref(false);
const searchTerm = ref("");
const pendingMultilinePaste = ref<string | null>(null);
// Presentational: line count badge in the multiline paste guard dialog
const pendingPasteLineCount = computed(() =>
  pendingMultilinePaste.value ? pendingMultilinePaste.value.split(/\r\n|\r|\n/).length : 0,
);

// Cursor-anchored Agent-TUI inline completion state
const isAlternateBuffer = ref(false);
const inlineDraft = ref("");
const inlineDismissed = ref(false);
const inlineSelectedIndex = ref(0);
const inlineUserMoved = ref(false);
const inlineHistoryCandidates = ref<HistoryCandidateDto[]>([]);
const inlineRemoteCandidates = ref<CompletionCandidate[]>([]);
const inlineRemoteLoading = ref(false);
const popupAnchor = ref<{ left: number; top: number; bottom: number; openAbove: boolean }>({
  left: 12,
  top: 32,
  bottom: 32,
  openAbove: false,
});

const INLINE_LISTBOX_ID = `term-inline-tui-${Math.random().toString(36).slice(2, 8)}`;
let inlinePathReqSeq = 0;
let inlineHistReqSeq = 0;
let inlinePathTimer: ReturnType<typeof setTimeout> | null = null;
let inlineHistTimer: ReturnType<typeof setTimeout> | null = null;
let promptCwdTimer: ReturnType<typeof setTimeout> | null = null;
let titleDisposable: IDisposable | null = null;
let hasNativeOsc7 = false;
let lastEmittedCwd: string | null = null;
let lastRawTitle = "";

function emitCwdIfChanged(cwd: string | null) {
  if (cwd && cwd !== lastEmittedCwd) {
    lastEmittedCwd = cwd;
    emit("cwdChange", cwd);
  }
}

function schedulePromptCwdCheck() {
  if (hasNativeOsc7 || isAlternateBuffer.value || !terminal || !props.isConnected) {
    return;
  }
  if (promptCwdTimer) {
    clearTimeout(promptCwdTimer);
  }
  promptCwdTimer = setTimeout(() => {
    promptCwdTimer = null;
    if (!terminal || isAlternateBuffer.value || hasNativeOsc7) {
      return;
    }
    const buf = terminal.buffer.active;
    const line = buf.getLine(buf.baseY + buf.cursorY)?.translateToString(true) ?? "";
    const detected = parsePromptLineCwd(line, props.homeDir);
    if (detected) {
      emitCwdIfChanged(detected);
    }
  }, 60);
}

const inlineMergedCandidates = computed<MergedCandidate[]>(() => {
  const draft = inlineDraft.value;
  if (
    !draft.trim() ||
    !props.isConnected ||
    !props.enableInlinePopup ||
    isAlternateBuffer.value
  ) {
    return [];
  }
  const rules = getRuleCandidates(draft, draft.length, hostsStore.customSpecs);
  const merged = mergeCandidates(
    rules,
    inlineHistoryCandidates.value,
    inlineRemoteCandidates.value,
    draft,
  );
  // Hide menu cleanly if the only candidate is already identically typed
  if (merged.length === 1 && !merged[0].replaceWholeDraft) {
    const ctx = extractCursorContext(draft, draft.length);
    if (merged[0].value === ctx.currentPrefix) {
      return [];
    }
  }
  return merged;
});

const inlineMenuOpen = computed(
  () =>
    props.visible &&
    !props.isMobile &&
    props.isConnected &&
    props.enableInlinePopup &&
    !isAlternateBuffer.value &&
    !inlineDismissed.value &&
    inlineDraft.value.trim().length > 0 &&
    (inlineMergedCandidates.value.length > 0 || inlineRemoteLoading.value),
);

function updateCursorAnchor() {
  const stage = stageRef.value;
  const container = containerRef.value;
  if (!stage || !container || !terminal) {
    return;
  }
  const screen = container.querySelector<HTMLElement>(".xterm-screen") ?? container;
  const stageRect = stage.getBoundingClientRect();
  const screenRect = screen.getBoundingClientRect();
  if (stageRect.width <= 0 || stageRect.height <= 0 || terminal.cols <= 0 || terminal.rows <= 0) {
    return;
  }
  const cellW = screenRect.width / terminal.cols;
  const cellH = screenRect.height / terminal.rows;
  const cursorX = terminal.buffer.active.cursorX;
  const cursorY = terminal.buffer.active.cursorY;

  const rawLeft = screenRect.left - stageRect.left + cursorX * cellW;
  const cursorTop = screenRect.top - stageRect.top + cursorY * cellH;
  const menuW = Math.min(490, Math.max(220, stageRect.width - 16));
  const left = Math.max(8, Math.min(rawLeft, stageRect.width - menuW - 8));
  const spaceBelow = stageRect.height - (cursorTop + cellH);
  const openAbove = spaceBelow < 236 && cursorTop > 180;

  popupAnchor.value = {
    left: Math.round(left),
    top: Math.round(cursorTop + cellH + 6),
    bottom: Math.round(stageRect.height - cursorTop + 6),
    openAbove,
  };
}

function acceptInlineCandidate(cand: MergedCandidate) {
  const patch = computeTerminalPatch(inlineDraft.value, cand);
  if (!patch) {
    return;
  }
  if (patch.ptyPayload.length > 0) {
    emit("data", patch.ptyPayload);
  }
  inlineDraft.value = patch.nextBuffer;
  inlineSelectedIndex.value = 0;
  inlineUserMoved.value = false;
  if (!cand.isDir) {
    inlineDismissed.value = false;
  }
  requestAnimationFrame(() => updateCursorAnchor());
  terminal?.focus();
}

watch(
  () => [props.sessionId, props.isConnected, props.enableInlinePopup] as const,
  ([sid, connected], [prevSid]) => {
    inlineDraft.value = "";
    inlineDismissed.value = false;
    inlineHistoryCandidates.value = [];
    inlineRemoteCandidates.value = [];
    inlineRemoteLoading.value = false;
    inlinePathReqSeq += 1;
    inlineHistReqSeq += 1;
    if (sid !== prevSid || !connected) {
      hasNativeOsc7 = false;
      lastEmittedCwd = null;
      lastRawTitle = "";
    }
  },
);

watch(
  () => props.homeDir,
  (nextHome) => {
    if (nextHome && !hasNativeOsc7 && !lastEmittedCwd) {
      const fromTitle = lastRawTitle ? parseTitleCwd(lastRawTitle, nextHome) : null;
      if (fromTitle) {
        emitCwdIfChanged(fromTitle);
      } else {
        schedulePromptCwdCheck();
      }
    }
  },
);

watch(
  () => [inlineDraft.value, props.hostId, props.username, props.isConnected] as const,
  ([draft, hid, user, connected]) => {
    if (inlineHistTimer) {
      clearTimeout(inlineHistTimer);
      inlineHistTimer = null;
    }
    if (
      !draft.trim() ||
      !connected ||
      !props.enableInlinePopup ||
      isAlternateBuffer.value ||
      !isTauriRuntime()
    ) {
      inlineHistReqSeq += 1;
      inlineHistoryCandidates.value = [];
      return;
    }
    const seq = ++inlineHistReqSeq;
    inlineHistTimer = setTimeout(async () => {
      try {
        const hits = await completionQueryHistory(draft, hid ?? null, user ?? null, 5);
        if (seq === inlineHistReqSeq) {
          inlineHistoryCandidates.value = hits;
        }
      } catch {
        if (seq === inlineHistReqSeq) {
          inlineHistoryCandidates.value = [];
        }
      }
    }, 80);
  },
);

watch(
  () => [inlineDraft.value, props.sessionId, props.isConnected, props.remoteCwd] as const,
  ([draft, sid, connected, cwd]) => {
    if (inlinePathTimer) {
      clearTimeout(inlinePathTimer);
      inlinePathTimer = null;
    }
    if (
      !draft.trim() ||
      !sid ||
      !connected ||
      !props.enableInlinePopup ||
      isAlternateBuffer.value ||
      !isTauriRuntime()
    ) {
      inlinePathReqSeq += 1;
      inlineRemoteCandidates.value = [];
      inlineRemoteLoading.value = false;
      return;
    }
    const pathQuery = parseRemotePathQuery(draft, draft.length, cwd);
    if (!pathQuery) {
      inlinePathReqSeq += 1;
      inlineRemoteCandidates.value = [];
      inlineRemoteLoading.value = false;
      return;
    }
    const reqSeq = ++inlinePathReqSeq;
    inlineRemoteLoading.value = true;
    inlinePathTimer = setTimeout(async () => {
      try {
        const res = await completionListPath(sid, reqSeq, pathQuery.dirPath, 150);
        if (res.sessionId !== props.sessionId || res.requestSeq !== inlinePathReqSeq) {
          return;
        }
        const prefixLower = pathQuery.entryPrefix.toLowerCase();
        const isAbs = pathQuery.valuePrefix.startsWith("/");
        inlineRemoteCandidates.value = res.entries
          .filter((e) => e.name.toLowerCase().startsWith(prefixLower))
          .slice(0, 8)
          .map<CompletionCandidate>((e) => {
            const rawVal = isAbs ? e.fullPath : `${pathQuery.valuePrefix}${e.name}`;
            return {
              value: e.isDir ? `${rawVal}/` : rawVal,
              label: e.isDir ? `${e.name}/` : e.name,
              kind: "path",
              description: e.isDir ? t("cmdbar.pathDir") : t("cmdbar.pathFile"),
              sourceHost: props.targetLabel || undefined,
              isDir: e.isDir,
              isPath: true,
            };
          });
        if (!inlineUserMoved.value) {
          inlineSelectedIndex.value = 0;
        }
      } catch {
        if (reqSeq === inlinePathReqSeq) {
          inlineRemoteCandidates.value = [];
        }
      } finally {
        if (reqSeq === inlinePathReqSeq) {
          inlineRemoteLoading.value = false;
        }
      }
    }, 120);
  },
);

let terminal: Terminal | null = null;
let fitAddon: FitAddon | null = null;
let searchAddon: SearchAddon | null = null;
let webglAddon: WebglAddon | null = null;
let osc7Disposable: IDisposable | null = null;
let osc133Disposable: IDisposable | null = null;
let osc633Disposable: IDisposable | null = null;
let lastOscCommandText: string | null = null;
let resizeObserver: ResizeObserver | null = null;
let resizeRafId: number | null = null;
let lastCols = 80;
let lastRows = 24;
let savedViewportY: number | null = null;
let savedAtBottom = true;

function disposeWebglAddon() {
  if (!webglAddon) {
    return;
  }
  const old = webglAddon;
  webglAddon = null;
  try {
    old.dispose();
  } catch {
    // ignore WebGL cleanup failures on lost contexts
  }
}

function syncWebglAddon() {
  if (!terminal) {
    return;
  }
  const shouldUseWebgl = Boolean(props.visible && props.enableWebgl && !props.isMobile);
  if (!shouldUseWebgl) {
    disposeWebglAddon();
    return;
  }
  if (webglAddon) {
    return;
  }
  try {
    const addon = new WebglAddon();
    addon.onContextLoss(() => {
      if (webglAddon === addon) {
        disposeWebglAddon();
      }
    });
    terminal.loadAddon(addon);
    webglAddon = addon;
  } catch {
    // Gracefully fall back to xterm DOM renderer on unsupported GPUs / VMs
    webglAddon = null;
  }
}

function emitFitResize() {
  if (!terminal || !fitAddon || !props.visible) {
    return;
  }
  fitAddon.fit();
  const cols = Math.max(1, terminal.cols);
  const rows = Math.max(1, terminal.rows);
  if (cols !== lastCols || rows !== lastRows) {
    lastCols = cols;
    lastRows = rows;
    emit("resize", { cols, rows });
  }
}

function showTerminalNotice(msg: string) {
  if (toastTimer) {
    clearTimeout(toastTimer);
  }
  toastMessage.value = msg;
  toastTimer = setTimeout(() => {
    toastMessage.value = null;
    toastTimer = null;
  }, 2200);
}

async function copySelection(clearAfter = false): Promise<boolean> {
  const text = terminal?.getSelection() ?? "";
  if (!text) {
    return false;
  }
  try {
    await navigator.clipboard.writeText(text);
    if (clearAfter) {
      terminal?.clearSelection();
    }
    showTerminalNotice(t("term.copiedNotice"));
    return true;
  } catch {
    showTerminalNotice(t("term.copyFailNotice"));
    return false;
  }
}

function pasteTextWithGuard(text: string) {
  if (!text || !props.isConnected) {
    return;
  }
  if (text.includes("\n") || text.includes("\r")) {
    pendingMultilinePaste.value = text;
    void nextTick(() => {
      const dialog = pasteDialogRef.value;
      if (dialog && !dialog.open) {
        dialog.showModal();
      }
    });
    return;
  }
  emit("data", text);
  terminal?.focus();
}

async function pasteFromClipboard() {
  if (!props.isConnected) {
    return;
  }
  try {
    const text = await navigator.clipboard.readText();
    pasteTextWithGuard(text);
  } catch {
    showTerminalNotice(t("term.pasteFailNotice"));
  }
}

function collectBufferText(): string {
  const buf = terminal?.buffer.active;
  if (!buf) {
    return "";
  }
  const lines: string[] = [];
  for (let i = 0; i < buf.length; i += 1) {
    const line = buf.getLine(i);
    if (!line) {
      continue;
    }
    const text = line.translateToString(true);
    if (line.isWrapped && lines.length > 0) {
      lines[lines.length - 1] += text;
    } else {
      lines.push(text);
    }
  }
  while (lines.length > 0 && lines[lines.length - 1] === "") {
    lines.pop();
  }
  return lines.join("\n") + (lines.length > 0 ? "\n" : "");
}

async function exportTerminalLog() {
  const content = collectBufferText();
  if (!content.trim()) {
    showTerminalNotice(t("term.emptyBufferNotice"));
    return;
  }
  const safeName = (props.targetLabel || "termpulse-session")
    .replace(/[^a-zA-Z0-9._-]+/g, "_")
    .replace(/^_+|_+$/g, "") || "session";
  const stamp = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
  const defaultFile = `${safeName}-${stamp}.log`;

  if (isTauriRuntime()) {
    try {
      const dest = await saveDialog({
        defaultPath: defaultFile,
        filters: [{ name: "Terminal Log", extensions: ["log", "txt"] }],
      });
      if (!dest) {
        return;
      }
      await exportSessionLog(dest, content);
      showTerminalNotice(t("term.logExportedNotice"));
    } catch {
      showTerminalNotice(t("term.logExportFailNotice"));
    }
    return;
  }

  const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = defaultFile;
  link.click();
  URL.revokeObjectURL(url);
  showTerminalNotice(t("term.logExportedNotice"));
}

function handleTerminalContextMenu(event: MouseEvent) {
  event.preventDefault();
  event.stopPropagation();

  if (props.rightClickPaste && !event.shiftKey) {
    if (terminal?.hasSelection()) {
      void copySelection(true);
    } else if (props.isConnected) {
      void pasteFromClipboard();
    }
    return;
  }

  const hasSel = Boolean(terminal?.hasSelection());
  const entries: ContextMenuEntry[] = [
    {
      id: "copy",
      label: t("common.copy"),
      icon: Copy,
      shortcut: isMac ? "⌘C" : "Ctrl+Shift+C",
      disabled: !hasSel,
      onSelect: async () => {
        await copySelection(false);
        terminal?.focus();
      },
    },
    {
      id: "paste",
      label: t("common.paste"),
      icon: ClipboardPaste,
      shortcut: isMac ? "⌘V" : "Ctrl+Shift+V",
      disabled: !props.isConnected,
      onSelect: async () => {
        await pasteFromClipboard();
      },
    },
    {
      id: "select-all",
      label: t("term.ctx.selectAll"),
      icon: ScanText,
      onSelect: () => {
        terminal?.selectAll();
        terminal?.focus();
      },
    },
    { type: "separator", id: "sep-1" },
    {
      id: "search",
      label: t("term.ctx.search"),
      icon: SearchIcon,
      shortcut: isMac ? "⌘F" : "Ctrl+F",
      onSelect: () => {
        openSearch();
      },
    },
    {
      id: "clear",
      label: t("term.ctx.clear"),
      icon: Eraser,
      onSelect: () => {
        terminal?.clear();
        terminal?.focus();
      },
    },
    { type: "separator", id: "sep-split" },
    {
      id: "split-right",
      label: t("term.ctx.splitRight"),
      icon: Columns2,
      shortcut: isMac ? "⌘⇧D" : "Ctrl+Shift+D",
      onSelect: () => {
        emit("splitRight");
      },
    },
    {
      id: "split-down",
      label: t("term.ctx.splitDown"),
      icon: Rows2,
      shortcut: isMac ? "⌘⇧E" : "Ctrl+Shift+E",
      onSelect: () => {
        emit("splitDown");
      },
    },
    { type: "separator", id: "sep-2" },
    {
      id: "port-forwards",
      label: t("term.ctx.portForwards"),
      icon: Cable,
      disabled: !props.isConnected,
      onSelect: () => {
        emit("openPortForwards");
      },
    },
    {
      id: "export-log",
      label: t("term.ctx.exportLog"),
      icon: FileDown,
      onSelect: async () => {
        await exportTerminalLog();
        terminal?.focus();
      },
    },
  ];

  void contextMenuRef.value?.openAt(
    event.clientX,
    event.clientY,
    entries,
    containerRef.value,
  );
}

function handleContainerPaste(event: ClipboardEvent) {
  const text = event.clipboardData?.getData("text/plain") ?? "";
  if (text.includes("\n") || text.includes("\r")) {
    // Intercept multiline paste directly into terminal to prevent accidental paste-jacking
    event.preventDefault();
    event.stopPropagation();
    pasteTextWithGuard(text);
  }
}

function handlePasteDialogClose() {
  const dialog = pasteDialogRef.value;
  if (!dialog) {
    return;
  }
  const choice = dialog.returnValue;
  dialog.returnValue = "";
  const payload = pendingMultilinePaste.value;
  pendingMultilinePaste.value = null;

  if (!payload) {
    return;
  }
  if (choice === "paste_raw") {
    emit("data", payload);
  } else if (choice === "paste_single_line") {
    emit("data", payload.replace(/\r\n|\r|\n/g, " ").trim());
  }
  terminal?.focus();
}

function openSearch() {
  showSearch.value = true;
  void nextTick(() => {
    searchInputRef.value?.focus();
    searchInputRef.value?.select();
  });
}

function closeSearch() {
  showSearch.value = false;
  searchAddon?.clearDecorations();
  terminal?.focus();
}

function findNext() {
  if (searchTerm.value) {
    searchAddon?.findNext(searchTerm.value, { decorations: SEARCH_DECORATIONS });
  }
}

function findPrev() {
  if (searchTerm.value) {
    searchAddon?.findPrevious(searchTerm.value, { decorations: SEARCH_DECORATIONS });
  }
}

// Presentational: match counter shown in the search popover.
// Fed by SearchAddon.onDidChangeResults (only fires when decorations are enabled).
const SEARCH_DECORATIONS = {
  matchBorder: "#5c6597",
  matchOverviewRuler: "#8d98ff",
  activeMatchBorder: "#8d98ff",
  activeMatchColorOverviewRuler: "#c3c9ff",
};
const searchResult = ref<{ index: number; count: number } | null>(null);
const searchCountLabel = computed(() => {
  const res = searchResult.value;
  if (!searchTerm.value || !res) {
    return "";
  }
  if (res.count === 0) {
    return t("term.searchNoResults");
  }
  return res.index >= 0 ? `${res.index + 1}/${res.count}` : `${res.count}`;
});

watch([searchTerm, showSearch], () => {
  searchResult.value = null;
});

watch(
  () => props.visible,
  async (isVis, prevVis) => {
    if (prevVis && !isVis && terminal) {
      // Preserve scrollback viewport position before display:none hides xterm
      const buf = terminal.buffer.active;
      savedViewportY = buf.viewportY;
      savedAtBottom = buf.viewportY >= buf.baseY;
    }
    syncWebglAddon();
    if (isVis) {
      await nextTick();
      emitFitResize();
      if (terminal && savedViewportY !== null) {
        const targetLine = savedViewportY;
        const wasBottom = savedAtBottom;
        requestAnimationFrame(() => {
          if (!terminal) {
            return;
          }
          if (wasBottom) {
            terminal.scrollToBottom();
          } else {
            terminal.scrollToLine(targetLine);
          }
        });
      }
    }
  },
);

watch(
  () => [props.enableWebgl, props.isMobile] as const,
  () => {
    syncWebglAddon();
  },
);

watch(
  () => props.themeId,
  () => {
    if (terminal) {
      terminal.options.theme = activePalette.value.theme;
    }
  },
);

watch(
  () => props.fontSize,
  (size) => {
    if (terminal && size) {
      terminal.options.fontSize = size;
      emitFitResize();
    }
  },
);

watch(
  () => props.scrollback,
  (lines) => {
    if (terminal && lines) {
      terminal.options.scrollback = lines;
    }
  },
);

onMounted(() => {
  const el = containerRef.value;
  if (!el) {
    return;
  }

  terminal = new Terminal({
    allowProposedApi: true,
    cursorBlink: true,
    scrollback: props.scrollback,
    fontSize: props.fontSize,
    lineHeight: 1.25,
    fontFamily:
      '"JetBrains Mono Variable", "Cascadia Mono", "SF Mono", "JetBrains Mono", Menlo, Consolas, "PingFang SC", "Microsoft YaHei UI", "Noto Sans Mono CJK SC", monospace',
    theme: activePalette.value.theme,
  });

  fitAddon = new FitAddon();
  searchAddon = new SearchAddon();
  searchAddon.onDidChangeResults((e) => {
    searchResult.value = { index: e.resultIndex, count: e.resultCount };
  });
  const unicode11 = new Unicode11Addon();
  const webLinks = new WebLinksAddon((event, uri) => {
    const wantsOpen = props.isMobile
      ? !terminal?.hasSelection()
      : isMac
        ? event.metaKey
        : event.ctrlKey;
    if (!wantsOpen) {
      if (!props.isMobile) {
        showTerminalNotice(t("term.openLinkHint", { mod: isMac ? "⌘" : "Ctrl" }));
      }
      return;
    }
    event.preventDefault();
    void openExternalUrl(uri);
  });
  terminal.loadAddon(fitAddon);
  terminal.loadAddon(searchAddon);
  terminal.loadAddon(unicode11);
  terminal.loadAddon(webLinks);
  terminal.unicode.activeVersion = "11";

  osc7Disposable = terminal.parser.registerOscHandler(7, (data) => {
    const cwd = parseOsc7Cwd(data);
    if (cwd) {
      hasNativeOsc7 = true;
      emitCwdIfChanged(cwd);
    }
    return true;
  });

  const handleShellOsc = (code: 133 | 633, data: string) => {
    const ev = parseShellIntegrationOsc(code, data);
    if (!ev) {
      return false;
    }
    switch (ev.kind) {
      case "prompt_end":
        inlineDraft.value = "";
        inlineDismissed.value = false;
        break;
      case "command_line":
        lastOscCommandText = ev.command;
        break;
      case "command_end":
        emit("shellCommandFinish", {
          exitCode: ev.exitCode,
          command: lastOscCommandText,
        });
        break;
      case "cwd": {
        const resolved = resolveDetectedPath(ev.path, props.homeDir);
        if (resolved) {
          hasNativeOsc7 = true;
          emitCwdIfChanged(resolved);
        }
        break;
      }
      default:
        break;
    }
    return true;
  };
  osc133Disposable = terminal.parser.registerOscHandler(133, (data) =>
    handleShellOsc(133, data),
  );
  osc633Disposable = terminal.parser.registerOscHandler(633, (data) =>
    handleShellOsc(633, data),
  );

  titleDisposable = terminal.onTitleChange((title) => {
    lastRawTitle = title;
    if (hasNativeOsc7 || isAlternateBuffer.value || !props.isConnected) {
      return;
    }
    const cwd = parseTitleCwd(title, props.homeDir);
    if (cwd) {
      emitCwdIfChanged(cwd);
    }
  });

  terminal.open(el);
  syncWebglAddon();

  if (props.visible) {
    fitAddon.fit();
    lastCols = Math.max(1, terminal.cols);
    lastRows = Math.max(1, terminal.rows);
  }

  terminal.attachCustomKeyEventHandler((ev) => {
    const key = ev.key.toLowerCase();

    // Handle keyboard navigation when inline Agent-TUI completion dropdown is visible
    if (inlineMenuOpen.value && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
      if (ev.key === "ArrowDown" && inlineMergedCandidates.value.length > 0) {
        if (ev.type === "keydown") {
          ev.preventDefault();
          inlineUserMoved.value = true;
          inlineSelectedIndex.value =
            (inlineSelectedIndex.value + 1) % inlineMergedCandidates.value.length;
        }
        return false;
      }
      if (ev.key === "ArrowUp" && inlineMergedCandidates.value.length > 0) {
        if (ev.type === "keydown") {
          ev.preventDefault();
          inlineUserMoved.value = true;
          inlineSelectedIndex.value =
            (inlineSelectedIndex.value - 1 + inlineMergedCandidates.value.length) %
            inlineMergedCandidates.value.length;
        }
        return false;
      }
      if (ev.key === "Tab" && inlineMergedCandidates.value.length > 0) {
        if (ev.type === "keydown") {
          ev.preventDefault();
          const idx = Math.min(
            inlineSelectedIndex.value,
            inlineMergedCandidates.value.length - 1,
          );
          acceptInlineCandidate(inlineMergedCandidates.value[idx]);
        }
        return false;
      }
      if (ev.key === "Escape") {
        if (ev.type === "keydown") {
          ev.preventDefault();
          inlineDismissed.value = true;
        }
        return false;
      }
    }

    if ((ev.ctrlKey || ev.metaKey) && key === "f") {
      if (ev.type === "keydown") {
        openSearch();
      }
      return false;
    }
    // Windows/Linux standard terminal copy/paste: Ctrl+Shift+C / Ctrl+Shift+V
    // (never intercepts plain Ctrl+C so SIGINT \x03 stays immediate).
    if (ev.ctrlKey && ev.shiftKey && !ev.metaKey && !ev.altKey && key === "c") {
      if (ev.type === "keydown") {
        ev.preventDefault();
        void copySelection(false);
      }
      return false;
    }
    if (ev.ctrlKey && ev.shiftKey && !ev.metaKey && !ev.altKey && key === "v") {
      if (ev.type === "keydown") {
        ev.preventDefault();
        void pasteFromClipboard();
      }
      return false;
    }
    if ((ev.ctrlKey || ev.metaKey) && ev.key === "/") {
      // Let global CommandBar toggle handle Ctrl+/ or Cmd+/
      return false;
    }
    // Let macOS Cmd+T/W/1..9 and Win/Linux Ctrl+Shift+T/W/[/] & Alt+1..9 bubble to tab manager
    // without stealing Ctrl+W (bash word erase) or Ctrl+T (bash transpose / fzf) from PTY.
    if (ev.metaKey && !ev.ctrlKey && (key === "t" || key === "w" || /^[1-9]$/.test(key))) {
      return false;
    }
    if (
      (ev.ctrlKey || ev.metaKey) &&
      ev.shiftKey &&
      (key === "t" ||
        key === "w" ||
        key === "d" ||
        key === "e" ||
        key === "b" ||
        key === "z" ||
        ev.key === "[" ||
        ev.key === "]" ||
        ev.key === "{" ||
        ev.key === "}")
    ) {
      return false;
    }
    if (
      ev.altKey &&
      !ev.ctrlKey &&
      !ev.metaKey &&
      (/^[1-9]$/.test(key) ||
        ev.key === "ArrowLeft" ||
        ev.key === "ArrowRight" ||
        ev.key === "ArrowUp" ||
        ev.key === "ArrowDown")
    ) {
      return false;
    }
    return true;
  });

  terminal.onData((rawText) => {
    const modRes = applyStickyModifiers(rawText, props.stickyModifiers);
    const text = modRes.payload;
    if (modRes.consumedCtrl || modRes.consumedAlt) {
      emit("consumeModifiers", {
        ctrl: modRes.consumedCtrl,
        alt: modRes.consumedAlt,
      });
    }
    emit("data", text);
    if (
      !props.isConnected ||
      !props.enableInlinePopup ||
      props.isMobile ||
      isAlternateBuffer.value
    ) {
      inlineDraft.value = "";
      return;
    }
    const buf = terminal?.buffer.active;
    const activeLine = buf
      ? (buf.getLine(buf.baseY + buf.cursorY)?.translateToString(true) ?? "")
      : "";
    if (isSensitiveTerminalPrompt(activeLine)) {
      inlineDraft.value = "";
      return;
    }
    inlineDraft.value = updateInlineBuffer(inlineDraft.value, text);
    inlineDismissed.value = false;
    inlineUserMoved.value = false;
    inlineSelectedIndex.value = 0;
    if (inlineDraft.value.trim().length > 0) {
      requestAnimationFrame(() => updateCursorAnchor());
    }
  });

  terminal.buffer.onBufferChange(() => {
    if (!terminal) {
      return;
    }
    const isAlt = terminal.buffer.active.type === "alternate";
    isAlternateBuffer.value = isAlt;
    if (isAlt) {
      inlineDraft.value = "";
    }
    emit("alternateScreenChange", isAlt);
  });

  selectionDisposable = terminal.onSelectionChange(() => {
    if (!props.copyOnSelect || !terminal?.hasSelection()) {
      return;
    }
    if (copyOnSelectTimer) {
      clearTimeout(copyOnSelectTimer);
    }
    copyOnSelectTimer = setTimeout(() => {
      copyOnSelectTimer = null;
      if (props.copyOnSelect && terminal?.hasSelection()) {
        void copySelection(false);
      }
    }, 150);
  });

  el.addEventListener("paste", handleContainerPaste, true);

  resizeObserver = new ResizeObserver(() => {
    if (resizeRafId !== null) {
      return;
    }
    resizeRafId = requestAnimationFrame(() => {
      resizeRafId = null;
      emitFitResize();
    });
  });
  resizeObserver.observe(el);
});

onBeforeUnmount(() => {
  if (resizeRafId !== null) {
    cancelAnimationFrame(resizeRafId);
    resizeRafId = null;
  }
  if (inlinePathTimer) {
    clearTimeout(inlinePathTimer);
  }
  if (inlineHistTimer) {
    clearTimeout(inlineHistTimer);
  }
  if (promptCwdTimer) {
    clearTimeout(promptCwdTimer);
  }
  if (toastTimer) {
    clearTimeout(toastTimer);
  }
  if (copyOnSelectTimer) {
    clearTimeout(copyOnSelectTimer);
  }
  containerRef.value?.removeEventListener("paste", handleContainerPaste, true);
  resizeObserver?.disconnect();
  resizeObserver = null;
  osc7Disposable?.dispose();
  osc7Disposable = null;
  osc133Disposable?.dispose();
  osc133Disposable = null;
  osc633Disposable?.dispose();
  osc633Disposable = null;
  titleDisposable?.dispose();
  titleDisposable = null;
  selectionDisposable?.dispose();
  selectionDisposable = null;
  disposeWebglAddon();
  terminal?.dispose();
  terminal = null;
  fitAddon = null;
  searchAddon = null;
});

function writeChunk(data: Uint8Array, onWritten?: () => void) {
  if (!terminal) {
    onWritten?.();
    return;
  }
  terminal.write(data, () => {
    onWritten?.();
    schedulePromptCwdCheck();
  });
}

function writeSystemLine(line: string) {
  terminal?.writeln(`\x1b[90m${line}\x1b[0m`);
}

function clear() {
  terminal?.clear();
}

function focus() {
  terminal?.focus();
}

function getSize(): { cols: number; rows: number } {
  if (terminal && fitAddon && props.visible) {
    fitAddon.fit();
    lastCols = Math.max(1, terminal.cols);
    lastRows = Math.max(1, terminal.rows);
  }
  return { cols: lastCols, rows: lastRows };
}

defineExpose({
  writeChunk,
  writeSystemLine,
  clear,
  focus,
  getSize,
  openSearch,
  copySelection,
  pasteFromClipboard,
  exportTerminalLog,
});
</script>

<template>
  <section
    ref="stageRef"
    class="terminal-stage"
    :class="{ 'is-mobile': props.isMobile }"
    :aria-label="t('term.stageAria')"
    :style="{
      background: activePalette.theme.background,
      colorScheme: activePalette.scheme,
    }"
  >
    <search v-if="showSearch" class="term-search-bar surface-popover">
      <label for="term-search-input" class="visually-hidden">{{ t("term.searchLabel") }}</label>
      <div class="input-icon-wrap term-search-field">
        <SearchIcon aria-hidden="true" />
        <input
          id="term-search-input"
          ref="searchInputRef"
          v-model="searchTerm"
          type="search"
          class="term-search-input"
          :placeholder="t('term.searchPlaceholder')"
          @keydown.enter.prevent="findNext"
          @keydown.esc.prevent="closeSearch"
        />
      </div>
      <span class="term-search-count" aria-live="polite">{{ searchCountLabel }}</span>
      <span class="term-search-sep" aria-hidden="true" />
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        :title="t('term.searchPrev')"
        :aria-label="t('term.searchPrev')"
        @click="findPrev"
      >
        <ChevronUp />
      </button>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        :title="t('term.searchNextTitle')"
        :aria-label="t('term.searchNextAria')"
        @click="findNext"
      >
        <ChevronDown />
      </button>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        :title="t('term.searchCloseTitle')"
        :aria-label="t('term.searchCloseAria')"
        @click="closeSearch"
      >
        <X />
      </button>
    </search>

    <div
      ref="containerRef"
      class="terminal-canvas"
      @contextmenu="handleTerminalContextMenu"
    />

    <p v-if="toastMessage" class="term-toast surface-popover" role="status" aria-live="polite">
      {{ toastMessage }}
    </p>

    <ContextMenu ref="contextMenuRef" :aria-label="t('term.contextMenuAria')" />

    <!-- Cursor-anchored Agent-TUI completion dropdown while typing in terminal -->
    <div
      v-if="inlineMenuOpen"
      class="inline-tui-float"
      :style="
        popupAnchor.openAbove
          ? { left: `${popupAnchor.left}px`, bottom: `${popupAnchor.bottom}px` }
          : { left: `${popupAnchor.left}px`, top: `${popupAnchor.top}px` }
      "
    >
      <TuiCompletionMenu
        :open="inlineMenuOpen"
        :listbox-id="INLINE_LISTBOX_ID"
        :candidates="inlineMergedCandidates"
        :selected-index="inlineSelectedIndex"
        :loading="inlineRemoteLoading"
        :title="t('term.inlineTitle', { query: inlineDraft.trim() })"
        :footer-hint="t('term.inlineFooter')"
        compact
        :mobile="props.isMobile"
        @select="acceptInlineCandidate"
        @hover="(idx) => { inlineUserMoved = true; inlineSelectedIndex = idx; }"
      />
    </div>

    <dialog
      ref="pasteDialogRef"
      class="modal-dialog paste-dialog"
      aria-labelledby="paste-guard-title"
      @close="handlePasteDialogClose"
    >
      <header class="modal-header">
        <div class="modal-header-icon is-warn">
          <ClipboardPaste aria-hidden="true" />
        </div>
        <div class="modal-heading">
          <h1 id="paste-guard-title" class="modal-title">{{ t("term.pasteGuardTitle") }}</h1>
          <p class="modal-subtitle">{{ t("term.pasteGuardSubtitle") }}</p>
        </div>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm modal-close"
          :title="t('term.pasteGuardCancel')"
          :aria-label="t('term.pasteGuardCancel')"
          @click="pasteDialogRef?.close('cancel')"
        >
          <X />
        </button>
      </header>

      <div class="modal-body">
        <p class="callout callout-warn">
          <TriangleAlert aria-hidden="true" />
          <span>{{ t("term.pasteGuardWarn") }}</span>
        </p>
        <div class="paste-preview-wrap">
          <div class="paste-preview-head">
            <span class="section-title">{{ t("term.pastePreviewLabel") }}</span>
            <span class="badge paste-lines">{{ t("term.pasteLines", { count: pendingPasteLineCount }) }}</span>
          </div>
          <pre class="paste-preview">{{ pendingMultilinePaste }}</pre>
        </div>
      </div>

      <form method="dialog" class="modal-actions">
        <button type="submit" value="cancel" class="btn" autofocus>
          {{ t("term.pasteGuardCancel") }}
        </button>
        <button type="submit" value="paste_single_line" class="btn btn-primary">
          <TextWrap aria-hidden="true" />
          {{ t("term.pasteSingleLine") }}
        </button>
        <button type="submit" value="paste_raw" class="btn btn-danger">
          {{ t("term.pasteRaw") }}
        </button>
      </form>
    </dialog>
  </section>
</template>

<style scoped>
.terminal-stage {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  /* Inner gutter so glyphs never touch the edges; painted with the palette bg (inline style). */
  padding: 10px 6px 8px 14px;
  background: var(--bg-terminal);
  color-scheme: dark;
  accent-color: var(--accent-solid);
}

.terminal-stage.is-mobile {
  padding: 6px 4px 4px 8px;
}

.terminal-stage.is-mobile .term-search-bar {
  inset-inline: 8px;
  top: 8px;
}

.terminal-stage.is-mobile .term-search-field {
  flex: 1 1 auto;
  width: auto;
  min-width: 0;
}

.terminal-canvas {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}

.term-toast {
  position: absolute;
  right: 18px;
  bottom: 14px;
  z-index: 12;
  max-width: calc(100% - 24px);
  margin: 0;
  padding: 5px 10px;
  color: var(--text-primary);
  font-size: var(--fs-xs);
  font-weight: 500;
  overflow-wrap: anywhere;
  pointer-events: none;
}

.terminal-stage.is-mobile .term-toast {
  right: 10px;
  bottom: 10px;
  max-width: calc(100% - 20px);
}

.inline-tui-float {
  position: absolute;
  z-index: 25;
  max-width: calc(100% - 16px);
}

/* ---------- Floating search popover ---------- */
.term-search-bar {
  position: absolute;
  top: 10px;
  right: 18px;
  z-index: 5;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 4px;
  color: var(--text-primary);
}

.term-search-field {
  width: 220px;
  margin-inline-end: 2px;
}

.term-search-field > svg {
  inset-inline-start: 8px;
  width: 14px;
  height: 14px;
}

.term-search-input {
  height: var(--control-h-sm);
  min-height: var(--control-h-sm);
  padding-block: 0;
  padding-inline-start: 28px;
  border-radius: var(--radius-sm);
  font-size: var(--fs-sm);
}

.term-search-count {
  min-width: 44px;
  padding: 0 4px;
  text-align: center;
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
  white-space: nowrap;
}

.term-search-count:empty {
  display: none;
}

.term-search-sep {
  width: 1px;
  height: 16px;
  margin: 0 3px;
  background: var(--border-color);
}

/* ---------- Multiline paste guard ---------- */
.paste-preview-wrap {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.paste-preview-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.paste-lines {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.paste-preview {
  margin: 0;
  padding: 10px 12px;
  max-height: 220px;
  overflow: auto;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
  color: var(--text-secondary);
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-all;
}

@media (max-width: 480px) {
  .terminal-stage.is-mobile .term-search-bar {
    inset-inline: 6px;
    top: 6px;
    gap: 1px;
  }

  .terminal-stage.is-mobile .term-search-count {
    min-width: auto;
    padding: 0 3px;
  }

  .terminal-stage.is-mobile .term-search-sep {
    margin: 0 1px;
  }

  .paste-dialog .modal-actions .btn {
    flex: 1 1 auto;
  }
}
</style>
