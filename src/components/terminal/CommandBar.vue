<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  ChevronRight,
  CircleCheck,
  CircleX,
  CornerDownLeft,
  Folder,
  Info,
  LoaderCircle,
  Lock,
  LockOpen,
  Sparkles,
  Star,
  TextWrap,
  TriangleAlert,
  X,
} from "@lucide/vue";
import { aiGenerateDraft, type AiDraftResponse } from "@/api/ai";
import { completionListPath, completionQueryHistory } from "@/api/completion";
import { isTauriRuntime } from "@/api/health";
import { formatIpcError } from "@/api/session";
import {
  applyCandidateReplacement,
  isImeComposingKeyEvent,
  validateDraftForPaste,
  type CompletionCandidate,
} from "@/completion/draft";
import {
  findNextPlaceholder,
  mergeCandidates,
  type HistoryCandidateDto,
  type MergedCandidate,
} from "@/completion/merger";
import { parseRemotePathQuery } from "@/completion/prototypeRules";
import { computeGhostTextSuffix } from "@/completion/shellIntegration";
import { getRuleCandidates } from "@/completion/specs";
import TuiCompletionMenu from "@/components/terminal/TuiCompletionMenu.vue";
import { useI18n } from "@/i18n";
import { useHostsStore } from "@/stores/hosts";
import type { ErrorPayload } from "@/types/session";

const { t } = useI18n();

const props = withDefaults(
  defineProps<{
    draft: string;
    sessionId: string | null;
    hostId: string | null;
    username: string | null;
    isConnected: boolean;
    targetLabel: string;
    isAlternateScreen: boolean;
    historyEnabled: boolean;
    skipHistoryOnce: boolean;
    remoteCwd?: string | null;
    osHint?: string | null;
    lastExitCode?: number | null;
    lastCommandText?: string | null;
    mobile?: boolean;
  }>(),
  {
    remoteCwd: null,
    osHint: null,
    lastExitCode: null,
    lastCommandText: null,
    mobile: false,
  },
);

const emit = defineEmits<{
  "update:draft": [value: string];
  "update:skipHistoryOnce": [value: boolean];
  fill: [commandText: string, directExecute: boolean];
  saveSnippet: [draftCommand: string];
  openSettings: [];
  returnFocus: [];
}>();

const hostsStore = useHostsStore();
const formRef = ref<HTMLFormElement | null>(null);
const inputRef = ref<HTMLTextAreaElement | null>(null);

const cursor = ref(0);
const selectedIndex = ref(0);
const userMovedSelection = ref(false);
const isInputFocused = ref(false);
const menuDismissed = ref(false);
const lastCompositionEndAt = ref<number | null>(null);
const overrideAlternateLock = ref(false);

const LISTBOX_ID = "cmdbar-tui-listbox";

const historyCandidates = ref<HistoryCandidateDto[]>([]);
const remoteCandidates = ref<CompletionCandidate[]>([]);
const remoteHint = ref<string | null>(null);
const remoteLoading = ref(false);
const aiLoading = ref(false);
const aiError = ref<string | null>(null);
const aiDraftResult = ref<AiDraftResponse | null>(null);

let latestPathReqSeq = 0;
let latestHistReqSeq = 0;
let pathTimer: ReturnType<typeof setTimeout> | null = null;

const isAiPromptMode = computed(() => props.draft.trimStart().startsWith("#"));
const aiPromptText = computed(() =>
  isAiPromptMode.value ? props.draft.trimStart().slice(1).trim() : "",
);

const validation = computed(() => validateDraftForPaste(props.draft));

const ruleCandidates = computed(() =>
  isAiPromptMode.value
    ? []
    : getRuleCandidates(props.draft, cursor.value, hostsStore.customSpecs),
);

const mergedCandidates = computed<MergedCandidate[]>(() =>
  isAiPromptMode.value
    ? []
    : mergeCandidates(
        ruleCandidates.value,
        historyCandidates.value,
        remoteCandidates.value,
        props.draft,
      ),
);

const topGhostCandidate = computed<MergedCandidate | null>(() => {
  if (mergedCandidates.value.length === 0) {
    return null;
  }
  const idx = Math.min(selectedIndex.value, mergedCandidates.value.length - 1);
  return mergedCandidates.value[idx] ?? null;
});

const ghostSuffix = computed(() =>
  isInputFocused.value && !props.mobile
    ? computeGhostTextSuffix(props.draft, cursor.value, topGhostCandidate.value)
    : "",
);

const menuOpen = computed(
  () =>
    !isAiPromptMode.value &&
    isInputFocused.value &&
    !menuDismissed.value &&
    (mergedCandidates.value.length > 0 ||
      remoteLoading.value ||
      Boolean(remoteHint.value)),
);

const activeOptionId = computed(() =>
  menuOpen.value && mergedCandidates.value.length > 0
    ? `${LISTBOX_ID}-opt-${Math.min(selectedIndex.value, mergedCandidates.value.length - 1)}`
    : undefined,
);

const isAlternateLocked = computed(
  () => props.isAlternateScreen && !overrideAlternateLock.value,
);

const canFill = computed(
  () =>
    props.isConnected &&
    props.draft.trim().length > 0 &&
    validation.value.valid &&
    !isAlternateLocked.value,
);

watch(
  () => props.isAlternateScreen,
  () => {
    overrideAlternateLock.value = false;
  },
);

watch(
  () => props.sessionId,
  () => {
    latestPathReqSeq += 1;
    remoteCandidates.value = [];
    remoteHint.value = null;
    remoteLoading.value = false;
    cursor.value = props.draft.length;
    selectedIndex.value = 0;
    userMovedSelection.value = false;
    aiError.value = null;
    aiDraftResult.value = null;
  },
);

async function runAiDraftGeneration() {
  const prompt = aiPromptText.value;
  if (!prompt || aiLoading.value) {
    return;
  }
  aiError.value = null;
  if (!hostsStore.settings.aiEnabled) {
    aiError.value = t("cmdbar.aiDisabled");
    return;
  }
  if (!isTauriRuntime()) {
    aiError.value = t("cmdbar.aiDesktopOnly");
    return;
  }
  aiLoading.value = true;
  try {
    const res = await aiGenerateDraft({
      baseUrl: hostsStore.settings.aiBaseUrl,
      model: hostsStore.settings.aiModel,
      prompt,
      osHint: props.osHint,
      cwd: props.remoteCwd,
    });
    aiDraftResult.value = res;
    emit("update:draft", res.command);
    cursor.value = res.command.length;
    menuDismissed.value = true;
    await nextTick();
    if (inputRef.value) {
      inputRef.value.focus();
      inputRef.value.setSelectionRange(res.command.length, res.command.length);
    }
  } catch (err) {
    aiError.value = formatIpcError(err);
  } finally {
    aiLoading.value = false;
  }
}

function handleRefillLastCommand() {
  if (!props.lastCommandText) {
    return;
  }
  emit("update:draft", props.lastCommandText);
  cursor.value = props.lastCommandText.length;
  inputRef.value?.focus();
}

// Query Rust in-memory History + Snippets index (P95 < 100ms for 10k entries)
watch(
  () => [props.draft, props.hostId, props.username] as const,
  async ([nextDraft, hid, user]) => {
    if (!isTauriRuntime()) {
      historyCandidates.value = [];
      return;
    }
    const seq = ++latestHistReqSeq;
    try {
      const hits = await completionQueryHistory(nextDraft, hid, user, 6);
      if (seq !== latestHistReqSeq) {
        return;
      }
      historyCandidates.value = hits;
    } catch {
      if (seq === latestHistReqSeq) {
        historyCandidates.value = [];
      }
    }
  },
  { immediate: true },
);

// Query live remote SFTP path (absolute `/...` or OSC-7 relative `./...`, `../...`)
watch(
  () =>
    [
      props.draft,
      cursor.value,
      props.sessionId,
      props.isConnected,
      props.remoteCwd ?? null,
    ] as const,
  ([nextDraft, nextCursor, sid, connected, cwd]) => {
    if (pathTimer) {
      clearTimeout(pathTimer);
      pathTimer = null;
    }

    const pathQuery = parseRemotePathQuery(nextDraft, nextCursor, cwd);
    if (!pathQuery || !sid || !connected || !isTauriRuntime()) {
      latestPathReqSeq += 1;
      remoteCandidates.value = [];
      remoteHint.value = null;
      remoteLoading.value = false;
      return;
    }

    const reqSeq = ++latestPathReqSeq;
    remoteLoading.value = true;
    remoteHint.value = null;

    pathTimer = setTimeout(async () => {
      try {
        const res = await completionListPath(sid, reqSeq, pathQuery.dirPath, 200);
        if (
          res.sessionId !== props.sessionId ||
          res.requestSeq !== latestPathReqSeq
        ) {
          return;
        }
        const prefixLower = pathQuery.entryPrefix.toLowerCase();
        const isAbs = pathQuery.valuePrefix.startsWith("/");
        const filtered = res.entries
          .filter((entry) => entry.name.toLowerCase().startsWith(prefixLower))
          .slice(0, 10)
          .map<CompletionCandidate>((entry) => {
            const rawVal = isAbs
              ? entry.fullPath
              : `${pathQuery.valuePrefix}${entry.name}`;
            return {
              value: entry.isDir ? `${rawVal}/` : rawVal,
              label: entry.isDir ? `${entry.name}/` : entry.name,
              kind: "path",
              description: entry.isDir ? t("cmdbar.pathDir") : t("cmdbar.pathFile"),
              sourceHost: props.targetLabel,
              isDir: entry.isDir,
              isPath: true,
            };
          });

        remoteCandidates.value = filtered;
        if (filtered.length === 0) {
          remoteHint.value = res.truncated
            ? t("cmdbar.pathTruncatedNone", { dir: res.dirPath, total: res.totalSeen })
            : t("cmdbar.pathNone", { dir: res.dirPath });
        } else {
          remoteHint.value = null;
        }

        if (!userMovedSelection.value) {
          selectedIndex.value = 0;
        } else if (selectedIndex.value >= mergedCandidates.value.length) {
          selectedIndex.value = Math.max(0, mergedCandidates.value.length - 1);
        }
      } catch (err) {
        if (reqSeq !== latestPathReqSeq) {
          return;
        }
        remoteCandidates.value = [];
        const payload = err as Partial<ErrorPayload> | undefined;
        switch (payload?.code) {
          case "SFTP_PERMISSION_DENIED":
            remoteHint.value = t("cmdbar.pathPermDenied", { dir: pathQuery.dirPath });
            break;
          case "SFTP_UNAVAILABLE":
            remoteHint.value = t("cmdbar.pathSftpOff");
            break;
          case "SFTP_NOT_FOUND":
            remoteHint.value = t("cmdbar.pathNotFound", { dir: pathQuery.dirPath });
            break;
          default:
            remoteHint.value = t("cmdbar.pathQueryFailed");
            break;
        }
      } finally {
        if (reqSeq === latestPathReqSeq) {
          remoteLoading.value = false;
        }
      }
    }, 120);
  },
);

function resizeDraftInput() {
  const el = inputRef.value;
  if (!el) {
    return;
  }
  el.style.height = "auto";
  const maxHeight = props.mobile ? 104 : 132;
  el.style.height = `${Math.min(el.scrollHeight, maxHeight)}px`;
}

watch(
  () => [props.draft, props.mobile] as const,
  () => {
    void nextTick(resizeDraftInput);
  },
  { flush: "post" },
);

onMounted(() => {
  void nextTick(resizeDraftInput);
});

onBeforeUnmount(() => {
  if (pathTimer) {
    clearTimeout(pathTimer);
  }
});

function syncCursor() {
  const el = inputRef.value;
  if (!el) {
    return;
  }
  cursor.value = el.selectionStart ?? props.draft.length;
}

function handleInput(event: Event) {
  const val = (event.target as HTMLTextAreaElement).value;
  emit("update:draft", val);
  menuDismissed.value = false;
  userMovedSelection.value = false;
  selectedIndex.value = 0;
  syncCursor();
  resizeDraftInput();
}

function handleFocus() {
  isInputFocused.value = true;
  menuDismissed.value = false;
  syncCursor();
}

function handleBlur() {
  isInputFocused.value = false;
}

function handleCompositionEnd(event: CompositionEvent) {
  lastCompositionEndAt.value = event.timeStamp;
  syncCursor();
}

async function acceptCandidate(candidate: MergedCandidate) {
  let nextDraft: string;
  let selStart: number;
  let selEnd: number;

  if (candidate.replaceWholeDraft) {
    nextDraft = candidate.value;
    const ph = findNextPlaceholder(nextDraft);
    if (ph) {
      selStart = ph.start;
      selEnd = ph.end;
    } else {
      selStart = nextDraft.length;
      selEnd = nextDraft.length;
    }
  } else {
    const res = applyCandidateReplacement(props.draft, cursor.value, candidate);
    nextDraft = res.nextDraft;
    selStart = res.nextCursor;
    selEnd = res.nextCursor;
  }

  emit("update:draft", nextDraft);
  cursor.value = selEnd;
  userMovedSelection.value = false;
  selectedIndex.value = 0;

  await nextTick();
  const el = inputRef.value;
  if (el) {
    el.focus();
    el.setSelectionRange(selStart, selEnd);
  }
}

function convertToSingleLine() {
  const cleaned = validation.value.singleLineSuggestion;
  emit("update:draft", cleaned);
  cursor.value = cleaned.length;
  inputRef.value?.focus();
}

function handleKeydown(event: KeyboardEvent) {
  // Optional Ctrl/Cmd+Enter direct execute when explicitly enabled in Settings (never in AI `#` mode)
  if (
    event.key === "Enter" &&
    (event.ctrlKey || event.metaKey) &&
    hostsStore.settings.ctrlEnterDirectRun &&
    !isAiPromptMode.value
  ) {
    event.preventDefault();
    if (canFill.value) {
      aiDraftResult.value = null;
      aiError.value = null;
      emit("fill", props.draft, true);
      emit("update:draft", "");
      cursor.value = 0;
    }
    return;
  }

  if (event.key === "Enter" && !event.shiftKey) {
    event.preventDefault();
    if (isImeComposingKeyEvent(event, lastCompositionEndAt.value)) {
      return;
    }
    if (isAiPromptMode.value) {
      void runAiDraftGeneration();
      return;
    }
    formRef.value?.requestSubmit();
    return;
  }

  if (isImeComposingKeyEvent(event, lastCompositionEndAt.value)) {
    return;
  }

  // Accept inline Ghost Text with ArrowRight when cursor is at the end of the draft (never auto-executes)
  if (
    event.key === "ArrowRight" &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.altKey &&
    !event.shiftKey &&
    ghostSuffix.value &&
    topGhostCandidate.value
  ) {
    const el = inputRef.value;
    if (
      el &&
      el.selectionStart === props.draft.length &&
      el.selectionEnd === props.draft.length
    ) {
      event.preventDefault();
      void acceptCandidate(topGhostCandidate.value);
      return;
    }
  }

  if (event.key === "Tab") {
    // If draft contains a snippet placeholder like `{{container}}`, Tab jumps to select it first
    const ph = findNextPlaceholder(props.draft);
    const el = inputRef.value;
    if (
      ph &&
      el &&
      (el.selectionStart !== ph.start || el.selectionEnd !== ph.end)
    ) {
      event.preventDefault();
      el.setSelectionRange(ph.start, ph.end);
      cursor.value = ph.end;
      return;
    }

    const list = mergedCandidates.value;
    if (list.length > 0) {
      event.preventDefault();
      if (!menuOpen.value) {
        menuDismissed.value = false;
        return;
      }
      const idx = Math.min(selectedIndex.value, list.length - 1);
      void acceptCandidate(list[idx]);
    }
    return;
  }

  if (event.key === "ArrowDown" && mergedCandidates.value.length > 0) {
    event.preventDefault();
    menuDismissed.value = false;
    userMovedSelection.value = true;
    selectedIndex.value =
      (selectedIndex.value + 1) % mergedCandidates.value.length;
    return;
  }

  if (event.key === "ArrowUp" && mergedCandidates.value.length > 0) {
    event.preventDefault();
    menuDismissed.value = false;
    userMovedSelection.value = true;
    selectedIndex.value =
      (selectedIndex.value - 1 + mergedCandidates.value.length) %
      mergedCandidates.value.length;
    return;
  }

  if (event.key === "Escape") {
    event.preventDefault();
    if (menuOpen.value) {
      menuDismissed.value = true;
    } else {
      emit("returnFocus");
    }
  }
}

function handleFillSubmit() {
  if (isAiPromptMode.value) {
    void runAiDraftGeneration();
    return;
  }
  if (!canFill.value) {
    return;
  }
  aiDraftResult.value = null;
  aiError.value = null;
  emit("fill", props.draft, false);
  emit("update:draft", "");
  cursor.value = 0;
  remoteCandidates.value = [];
  remoteHint.value = null;
}

function focusInput() {
  inputRef.value?.focus();
}

defineExpose({ focusInput });
</script>

<template>
  <section
    class="command-bar"
    :class="{ 'is-mobile': props.mobile }"
    :aria-label="t('cmdbar.aria')"
  >
    <div v-if="isAlternateLocked" class="callout callout-warn guard-bar" role="status">
      <Lock aria-hidden="true" />
      <span class="guard-text">{{ t("cmdbar.altScreenLocked") }}</span>
      <button
        type="button"
        class="btn btn-sm"
        @click="overrideAlternateLock = true"
      >
        <LockOpen aria-hidden="true" />
        {{ t("cmdbar.unlockOnce") }}
      </button>
    </div>

    <div v-else-if="!validation.valid" class="callout callout-danger guard-bar" role="alert">
      <TriangleAlert aria-hidden="true" />
      <span class="guard-text">{{ validation.reason }}</span>
      <button type="button" class="btn btn-sm" @click="convertToSingleLine">
        <TextWrap aria-hidden="true" />
        {{ t("cmdbar.toSingleLine") }}
      </button>
    </div>

    <div v-else-if="aiError" class="callout callout-danger guard-bar" role="alert">
      <TriangleAlert aria-hidden="true" />
      <span class="guard-text">{{ aiError }}</span>
      <button
        v-if="!hostsStore.settings.aiEnabled"
        type="button"
        class="btn btn-sm"
        @click="emit('openSettings')"
      >
        {{ t("cmdbar.openSettings") }}
      </button>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        :aria-label="t('cmdbar.dismissErrorAria')"
        @click="aiError = null"
      >
        <X :size="13" aria-hidden="true" />
      </button>
    </div>

    <div
      v-else-if="aiDraftResult"
      class="callout guard-bar"
      :class="
        aiDraftResult.risk === 'destructive'
          ? 'callout-danger'
          : aiDraftResult.risk === 'caution'
            ? 'callout-warn'
            : 'callout-info'
      "
      role="status"
    >
      <Sparkles aria-hidden="true" />
      <span class="guard-text">
        <strong>
          {{
            aiDraftResult.risk === "destructive"
              ? t("cmdbar.aiRiskDestructive")
              : aiDraftResult.risk === "caution"
                ? t("cmdbar.aiRiskCaution")
                : t("cmdbar.aiRiskSafe")
          }}
        </strong>
        — {{ aiDraftResult.explanation }}
      </span>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm"
        :aria-label="t('cmdbar.dismissAiAria')"
        @click="aiDraftResult = null"
      >
        <X :size="13" aria-hidden="true" />
      </button>
    </div>

    <form ref="formRef" class="draft-form" @submit.prevent="handleFillSubmit">
      <div class="tui-popover-slot">
        <TuiCompletionMenu
          :open="menuOpen"
          :listbox-id="LISTBOX_ID"
          :candidates="mergedCandidates"
          :selected-index="selectedIndex"
          :loading="remoteLoading"
          :hint="remoteHint"
          :title="
            props.remoteCwd
              ? t('cmdbar.menuTitleCwd', { cwd: props.remoteCwd })
              : t('cmdbar.menuTitleDefault')
          "
          :footer-hint="t('cmdbar.menuFooter')"
          :mobile="props.mobile"
          @select="acceptCandidate"
          @hover="(idx) => { userMovedSelection = true; selectedIndex = idx; }"
        />
      </div>
      <div class="input-anchor">
        <label
          for="command-draft"
          class="draft-prompt"
          :class="{ 'is-ai': isAiPromptMode }"
          :title="isAiPromptMode ? t('cmdbar.promptAiTitle') : t('cmdbar.promptTitle')"
        >
          <Sparkles v-if="isAiPromptMode" aria-hidden="true" />
          <ChevronRight v-else aria-hidden="true" />
          <span class="visually-hidden">{{ t("cmdbar.promptTitle") }}</span>
        </label>
        <div
          v-if="ghostSuffix"
          class="ghost-overlay mono"
          aria-hidden="true"
        >
          <span class="ghost-typed">{{ props.draft }}</span><span class="ghost-tail">{{ ghostSuffix }}</span>
        </div>
        <textarea
          id="command-draft"
          ref="inputRef"
          :value="props.draft"
          name="command_draft"
          rows="1"
          role="combobox"
          aria-autocomplete="list"
          :aria-expanded="menuOpen"
          :aria-controls="LISTBOX_ID"
          :aria-activedescendant="activeOptionId"
          class="draft-input mono"
          :placeholder="
            props.mobile
              ? t('cmdbar.placeholderMobile')
              : hostsStore.settings.aiEnabled
                ? t('cmdbar.placeholderAi')
                : t('cmdbar.placeholderDefault')
          "
          autocorrect="off"
          autocapitalize="none"
          spellcheck="false"
          enterkeyhint="done"
          @focus="handleFocus"
          @blur="handleBlur"
          @input="handleInput"
          @click="syncCursor"
          @keyup="syncCursor"
          @compositionend="handleCompositionEnd"
          @keydown="handleKeydown"
        />
      </div>
      <button
        v-if="props.draft.trim() && !isAiPromptMode"
        type="button"
        class="btn btn-ghost btn-icon btn-star"
        :title="t('cmdbar.saveSnippetTitle')"
        :aria-label="t('cmdbar.saveSnippetTitle')"
        @click="emit('saveSnippet', props.draft.trim())"
      >
        <Star />
      </button>
      <button
        v-if="isAiPromptMode"
        type="submit"
        class="btn btn-primary btn-fill"
        :disabled="!aiPromptText || aiLoading"
        :title="t('cmdbar.aiGenerateTitle')"
      >
        <LoaderCircle v-if="aiLoading" class="spin" aria-hidden="true" />
        <Sparkles v-else aria-hidden="true" />
        <span class="fill-label">{{ aiLoading ? t("cmdbar.aiGenerating") : t("cmdbar.aiGenerateBtn") }}</span>
      </button>
      <button
        v-else
        type="submit"
        class="btn btn-primary btn-fill"
        :disabled="!canFill"
        :title="t('cmdbar.fillTargetTitle', { target: props.targetLabel || t('cmdbar.fillDefaultTarget') })"
        :aria-label="t('cmdbar.fillTargetTitle', { target: props.targetLabel || t('cmdbar.fillDefaultTarget') })"
      >
        <CornerDownLeft aria-hidden="true" />
        <span class="fill-label">
          {{
            props.mobile
              ? t("cmdbar.fillMobile")
              : t("cmdbar.fillDesktop", { target: props.targetLabel || t("cmdbar.fillDefaultTarget") })
          }}
        </span>
      </button>
    </form>

    <div
      v-if="!props.mobile || remoteLoading || Boolean(remoteHint) || props.historyEnabled"
      class="bar-meta-row"
    >
      <div class="meta-hint">
        <span v-if="props.remoteCwd" class="cwd-chip" :title="props.remoteCwd">
          <Folder aria-hidden="true" />
          <span class="cwd-text">{{ props.remoteCwd }}</span>
        </span>
        <button
          v-if="props.lastExitCode !== null && props.lastExitCode !== undefined"
          type="button"
          class="exit-chip mono"
          :class="props.lastExitCode === 0 ? 'is-ok' : 'is-err'"
          :disabled="!props.lastCommandText"
          :title="
            props.lastCommandText
              ? t('cmdbar.exitCodeWithCmdTitle', { code: props.lastExitCode, cmd: props.lastCommandText })
              : t('cmdbar.exitCodeTitle', { code: props.lastExitCode })
          "
          @click="handleRefillLastCommand"
        >
          <CircleCheck v-if="props.lastExitCode === 0" :size="11" aria-hidden="true" />
          <CircleX v-else :size="11" aria-hidden="true" />
          <span>exit {{ props.lastExitCode }}</span>
        </button>
        <span v-if="remoteLoading" class="meta-status">
          <LoaderCircle class="spin" aria-hidden="true" />
          <span class="meta-text">{{ t("cmdbar.queryingRemote") }}</span>
        </span>
        <span v-else-if="remoteHint" class="meta-status">
          <Info aria-hidden="true" />
          <span class="meta-text">{{ remoteHint }}</span>
        </span>
        <span v-else class="meta-status">
          <span class="meta-text">
            {{ t("cmdbar.matchedPrefix") }} <span class="num">{{ mergedCandidates.length }}</span> {{ t("cmdbar.matchedSuffix") }}
          </span>
        </span>
      </div>

      <div class="meta-right">
        <span class="kbd-hints">
          <span class="kbd-hint"><kbd class="kbd">Tab</kbd>{{ t("cmdbar.kbdComplete") }}</span>
          <span class="kbd-hint"><kbd class="kbd">Enter</kbd>{{ t("cmdbar.kbdInsert") }}</span>
          <span v-if="hostsStore.settings.ctrlEnterDirectRun" class="kbd-hint">
            <kbd class="kbd">Ctrl</kbd><kbd class="kbd">Enter</kbd>{{ t("cmdbar.kbdRun") }}
          </span>
          <span class="kbd-hint"><kbd class="kbd">Esc</kbd>{{ t("cmdbar.kbdBackTerm") }}</span>
        </span>

        <div v-if="props.historyEnabled" class="check-row skip-hist">
          <input
            id="skip-hist-once"
            :checked="props.skipHistoryOnce"
            type="checkbox"
            @change="emit('update:skipHistoryOnce', ($event.target as HTMLInputElement).checked)"
          />
          <label for="skip-hist-once">{{ t("cmdbar.skipHistoryOnce") }}</label>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.command-bar {
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 12px 7px;
  background: var(--bg-surface);
  border-top: 1px solid var(--border-subtle);
}

/* ---------- Guard banners (compact .callout) ---------- */
.guard-bar {
  align-items: center;
  padding: 4px 4px 4px 10px;
}

.guard-bar > svg {
  margin-top: 0;
}

.guard-text {
  flex: 1 1 auto;
  min-width: 0;
}

.guard-bar > .btn {
  flex: none;
}

/* ---------- Input row ---------- */
.draft-form {
  position: relative;
  display: flex;
  align-items: center;
  gap: 6px;
}

.input-anchor {
  position: relative;
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
}

.tui-popover-slot {
  position: absolute;
  inset-inline: 0;
  inset-block-end: calc(100% + 8px);
  z-index: 35;
}

.draft-prompt {
  position: absolute;
  inset-block-start: 0;
  inset-inline-start: 0;
  z-index: 2;
  display: grid;
  place-items: center;
  width: 30px;
  height: var(--control-h);
  color: var(--accent);
  cursor: text;
}

.draft-prompt.is-ai {
  color: var(--warn);
}

.draft-prompt > svg {
  width: 15px;
  height: 15px;
}

.ghost-overlay {
  position: absolute;
  inset: 1px;
  z-index: 1;
  padding: 6px 10px 6px 29px;
  font-size: var(--fs-md);
  line-height: 16px;
  white-space: pre;
  overflow: hidden;
  pointer-events: none;
  user-select: none;
}

.ghost-typed {
  color: transparent;
}

.ghost-tail {
  color: var(--text-faint);
  opacity: 0.72;
}

.draft-input {
  position: relative;
  z-index: 1;
  min-height: var(--control-h);
  max-height: 132px;
  padding: 6px 10px 6px 30px;
  background: var(--bg-input);
  font-size: var(--fs-md);
  line-height: 16px;
  resize: none;
}

.input-anchor:has(.ghost-overlay) .draft-input {
  background: transparent;
}

.input-anchor:has(.ghost-overlay) {
  border-radius: var(--radius-md);
  background: var(--bg-input);
}

.exit-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex: none;
  height: 20px;
  padding: 0 7px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-xs);
  background: var(--bg-sunken);
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  cursor: pointer;
}

.exit-chip:disabled {
  cursor: default;
}

.exit-chip.is-ok {
  color: var(--success);
}

.exit-chip.is-err {
  border-color: var(--danger-border);
  background: var(--danger-bg);
  color: var(--danger);
}

.btn-star:hover:not(:disabled) {
  color: var(--warn);
}

.btn-fill {
  max-width: 240px;
}

.fill-label {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* ---------- Meta row ---------- */
.bar-meta-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-height: 20px;
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

.meta-hint {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  overflow: hidden;
}

.cwd-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  flex: 0 1 auto;
  min-width: 0;
  max-width: 50%;
  height: 20px;
  padding: 0 7px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-xs);
  background: var(--bg-sunken);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
}

.cwd-chip > svg {
  flex: none;
  width: 12px;
  height: 12px;
  color: var(--text-faint);
}

.cwd-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.meta-status {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  color: var(--text-muted);
}

.meta-status > svg {
  flex: none;
  width: 12px;
  height: 12px;
}

.meta-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.num {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  color: var(--text-secondary);
}

.meta-right {
  display: flex;
  align-items: center;
  gap: 14px;
  flex: none;
}

.kbd-hints {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.kbd-hint {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
}

.kbd-hint > .kbd {
  height: 16px;
  min-width: 16px;
  padding: 0 4px;
}

.skip-hist {
  align-items: center;
  gap: 6px;
  font-size: var(--fs-xs);
  color: var(--text-muted);
  white-space: nowrap;
}

.skip-hist > input {
  margin-top: 0;
  width: 13px;
  height: 13px;
}

@media (max-width: 820px) {
  .kbd-hints {
    display: none;
  }
}

.command-bar.is-mobile {
  padding: 6px max(8px, var(--safe-right)) 6px max(8px, var(--safe-left));
  gap: 4px;
}

.command-bar.is-mobile .draft-form {
  align-items: flex-end;
}

.command-bar.is-mobile .guard-bar {
  flex-wrap: wrap;
  gap: 6px 8px;
  padding: 6px 8px;
}

.command-bar.is-mobile .guard-bar > .btn {
  margin-inline-start: auto;
}

.command-bar.is-mobile .draft-prompt {
  height: 38px;
}

.command-bar.is-mobile .draft-input {
  min-height: 38px;
  padding: 8px 10px 8px 30px;
  font-size: 16px;
  line-height: 20px;
}

.command-bar.is-mobile .btn-fill {
  height: 38px;
  padding: 0 12px;
}

.command-bar.is-mobile .btn-star {
  width: 38px;
  height: 38px;
}

.command-bar.is-mobile .kbd-hints {
  display: none;
}

.command-bar.is-mobile .tui-popover-slot {
  inset-block-end: calc(100% + 6px);
}
</style>
