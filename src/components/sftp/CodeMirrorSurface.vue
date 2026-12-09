<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { Compartment, EditorState, type Extension } from "@codemirror/state";
import {
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import {
  defaultKeymap,
  history,
  historyKeymap,
  indentWithTab,
} from "@codemirror/commands";
import {
  bracketMatching,
  foldGutter,
  foldKeymap,
  HighlightStyle,
  indentOnInput,
  syntaxHighlighting,
} from "@codemirror/language";
import {
  highlightSelectionMatches,
  openSearchPanel,
  search,
  searchKeymap,
} from "@codemirror/search";
import { tags as t } from "@lezer/highlight";
import { useI18n } from "@/i18n";
import {
  loadLanguageExtension,
  type EditorLanguageId,
} from "@/utils/editorLanguages";

const { locale, t: tr } = useI18n();

const props = defineProps<{
  modelValue: string;
  languageId: EditorLanguageId;
  wordWrap: boolean;
  fontSize: number;
  isDark: boolean;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: string];
  save: [];
  cursorChange: [info: { line: number; col: number; lineCount: number; selectedChars: number }];
}>();

const hostRef = ref<HTMLDivElement | null>(null);

const languageCompartment = new Compartment();
const themeCompartment = new Compartment();
const wrapCompartment = new Compartment();
const fontCompartment = new Compartment();
const ariaCompartment = new Compartment();

let view: EditorView | null = null;
let langSeq = 0;

const darkHighlightStyle = HighlightStyle.define([
  { tag: [t.keyword, t.operatorKeyword, t.modifier], color: "#c099ff" },
  { tag: [t.string, t.special(t.string), t.inserted], color: "#8ee0a8" },
  { tag: [t.number, t.bool, t.null, t.atom], color: "#f6bd78" },
  { tag: [t.comment, t.lineComment, t.blockComment], color: "#6e7788", fontStyle: "italic" },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], color: "#7aa2f7" },
  { tag: [t.definition(t.variableName), t.variableName], color: "#d8dce6" },
  { tag: [t.propertyName, t.attributeName], color: "#73daca" },
  { tag: [t.typeName, t.className, t.namespace, t.tagName], color: "#ff9e64" },
  { tag: [t.operator, t.punctuation], color: "#9aa5be" },
  { tag: [t.meta, t.regexp], color: "#f2757e" },
  { tag: [t.heading], color: "#7aa2f7", fontWeight: "700" },
  { tag: [t.link, t.url], color: "#73daca", textDecoration: "underline" },
  { tag: [t.deleted, t.invalid], color: "#f7768e" },
]);

const lightHighlightStyle = HighlightStyle.define([
  { tag: [t.keyword, t.operatorKeyword, t.modifier], color: "#7c3aed" },
  { tag: [t.string, t.special(t.string), t.inserted], color: "#15803d" },
  { tag: [t.number, t.bool, t.null, t.atom], color: "#b45309" },
  { tag: [t.comment, t.lineComment, t.blockComment], color: "#6b7280", fontStyle: "italic" },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], color: "#2563eb" },
  { tag: [t.definition(t.variableName), t.variableName], color: "#1f2937" },
  { tag: [t.propertyName, t.attributeName], color: "#0f766e" },
  { tag: [t.typeName, t.className, t.namespace, t.tagName], color: "#c2410c" },
  { tag: [t.operator, t.punctuation], color: "#4b5563" },
  { tag: [t.meta, t.regexp], color: "#dc2626" },
  { tag: [t.heading], color: "#1d4ed8", fontWeight: "700" },
  { tag: [t.link, t.url], color: "#0f766e", textDecoration: "underline" },
  { tag: [t.deleted, t.invalid], color: "#dc2626" },
]);

function buildThemeExtension(isDark: boolean): Extension {
  const editorTheme = EditorView.theme(
    {
      "&": {
        height: "100%",
        width: "100%",
        backgroundColor: "var(--bg-sunken)",
        color: "var(--text-primary)",
        fontFamily: "var(--font-mono)",
        fontVariantLigatures: "none",
      },
      "&.cm-focused": {
        outline: "none",
      },
      ".cm-scroller": {
        overflow: "auto",
        fontFamily: "inherit",
        lineHeight: "1.6",
      },
      ".cm-content": {
        padding: "10px 0",
        caretColor: "var(--accent)",
      },
      ".cm-line": {
        padding: "0 16px 0 12px",
      },
      ".cm-gutters": {
        backgroundColor: "color-mix(in srgb, var(--bg-page) 60%, var(--bg-sunken))",
        color: "var(--text-faint)",
        borderRight: "1px solid var(--border-subtle)",
        fontVariantNumeric: "tabular-nums",
        userSelect: "none",
      },
      ".cm-lineNumbers .cm-gutterElement": {
        minWidth: "42px",
        padding: "0 10px 0 8px",
      },
      ".cm-foldGutter .cm-gutterElement": {
        padding: "0 4px",
        cursor: "pointer",
      },
      ".cm-activeLine": {
        backgroundColor: isDark
          ? "rgba(128, 146, 255, 0.08)"
          : "rgba(79, 70, 229, 0.06)",
      },
      ".cm-activeLineGutter": {
        backgroundColor: isDark
          ? "rgba(128, 146, 255, 0.14)"
          : "rgba(79, 70, 229, 0.1)",
        color: "var(--text-secondary)",
      },
      ".cm-selectionBackground, &.cm-focused .cm-selectionBackground": {
        backgroundColor: isDark
          ? "rgba(110, 124, 255, 0.32)"
          : "rgba(79, 70, 229, 0.22)",
      },
      ".cm-cursor, .cm-dropCursor": {
        borderLeftColor: "var(--accent)",
        borderLeftWidth: "2px",
      },
      ".cm-selectionMatch": {
        backgroundColor: isDark
          ? "rgba(125, 211, 160, 0.18)"
          : "rgba(21, 128, 61, 0.15)",
      },
      ".cm-panels": {
        backgroundColor: "var(--bg-surface)",
        color: "var(--text-primary)",
        borderBottom: "1px solid var(--border-subtle)",
      },
      ".cm-search": {
        display: "flex",
        flexWrap: "wrap",
        alignItems: "center",
        gap: "6px",
        padding: "6px 12px",
        fontSize: "12px",
        fontFamily: "var(--font-sans)",
      },
      ".cm-search input.cm-textfield": {
        backgroundColor: "var(--bg-sunken)",
        color: "var(--text-primary)",
        border: "1px solid var(--border-color)",
        borderRadius: "var(--radius-sm)",
        padding: "3px 8px",
        fontFamily: "var(--font-mono)",
        fontSize: "12px",
      },
      ".cm-search button.cm-button": {
        backgroundImage: "none",
        backgroundColor: "var(--bg-elevated)",
        color: "var(--text-primary)",
        border: "1px solid var(--border-color)",
        borderRadius: "var(--radius-sm)",
        padding: "3px 8px",
        cursor: "pointer",
      },
      ".cm-search button.cm-button:hover": {
        backgroundColor: "var(--bg-hover)",
      },
      ".cm-search label": {
        display: "inline-flex",
        alignItems: "center",
        gap: "4px",
        fontSize: "12px",
        color: "var(--text-muted)",
      },
      ".cm-search button[name='close']": {
        color: "var(--text-muted)",
        cursor: "pointer",
      },
    },
    { dark: isDark },
  );

  return [
    editorTheme,
    syntaxHighlighting(isDark ? darkHighlightStyle : lightHighlightStyle),
  ];
}

function buildFontExtension(size: number): Extension {
  return EditorView.theme({
    "&": {
      fontSize: `${size}px`,
    },
  });
}

function emitCursorFromState(state: EditorState) {
  const sel = state.selection.main;
  const line = state.doc.lineAt(sel.head);
  emit("cursorChange", {
    line: line.number,
    col: sel.head - line.from + 1,
    lineCount: state.doc.lines,
    selectedChars: Math.abs(sel.to - sel.from),
  });
}

async function applyLanguage(id: EditorLanguageId) {
  const seq = ++langSeq;
  try {
    const ext = await loadLanguageExtension(id);
    if (seq !== langSeq || !view) {
      return;
    }
    view.dispatch({
      effects: languageCompartment.reconfigure(ext),
    });
  } catch {
    // Keep plain text if dynamic grammar chunk fails
  }
}

onMounted(() => {
  if (!hostRef.value) {
    return;
  }

  const state = EditorState.create({
    doc: props.modelValue,
    extensions: [
      lineNumbers(),
      highlightActiveLineGutter(),
      highlightSpecialChars(),
      history(),
      foldGutter(),
      drawSelection(),
      dropCursor(),
      EditorState.allowMultipleSelections.of(true),
      indentOnInput(),
      bracketMatching(),
      highlightActiveLine(),
      highlightSelectionMatches(),
      search({ top: true }),
      keymap.of([
        {
          key: "Mod-s",
          preventDefault: true,
          run: () => {
            emit("save");
            return true;
          },
        },
        indentWithTab,
        ...searchKeymap,
        ...defaultKeymap,
        ...historyKeymap,
        ...foldKeymap,
      ]),
      languageCompartment.of([]),
      themeCompartment.of(buildThemeExtension(props.isDark)),
      wrapCompartment.of(props.wordWrap ? EditorView.lineWrapping : []),
      fontCompartment.of(buildFontExtension(props.fontSize)),
      ariaCompartment.of(
        EditorView.contentAttributes.of({
          "aria-label": tr("editor.ariaLabel"),
        }),
      ),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          emit("update:modelValue", update.state.doc.toString());
        }
        if (update.docChanged || update.selectionSet) {
          emitCursorFromState(update.state);
        }
      }),
    ],
  });

  view = new EditorView({
    state,
    parent: hostRef.value,
  });

  emitCursorFromState(view.state);
  void applyLanguage(props.languageId);
  view.focus();
});

watch(
  () => props.modelValue,
  (next) => {
    if (!view) {
      return;
    }
    const current = view.state.doc.toString();
    if (next !== current) {
      view.dispatch({
        changes: { from: 0, to: current.length, insert: next },
      });
    }
  },
);

watch(
  () => props.languageId,
  (next) => {
    void applyLanguage(next);
  },
);

watch(
  () => props.wordWrap,
  (wrap) => {
    view?.dispatch({
      effects: wrapCompartment.reconfigure(wrap ? EditorView.lineWrapping : []),
    });
  },
);

watch(
  () => props.fontSize,
  (size) => {
    view?.dispatch({
      effects: fontCompartment.reconfigure(buildFontExtension(size)),
    });
  },
);

watch(
  () => props.isDark,
  (dark) => {
    view?.dispatch({
      effects: themeCompartment.reconfigure(buildThemeExtension(dark)),
    });
  },
);

watch(locale, () => {
  view?.dispatch({
    effects: ariaCompartment.reconfigure(
      EditorView.contentAttributes.of({
        "aria-label": tr("editor.ariaLabel"),
      }),
    ),
  });
});

onBeforeUnmount(() => {
  langSeq += 1;
  view?.destroy();
  view = null;
});

defineExpose({
  focus: () => view?.focus(),
  openSearch: () => {
    if (view) {
      openSearchPanel(view);
      view.focus();
    }
  },
});
</script>

<template>
  <div ref="hostRef" class="cm-host" />
</template>

<style scoped>
.cm-host {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 0;
  display: flex;
  overflow: hidden;
}

/* Phones: keep the CodeMirror search/replace panel compact with a real touch close target */
@media (max-width: 768px), (pointer: coarse) and (max-height: 540px) {
  .cm-host :deep(.cm-search) {
    position: relative;
    padding: 6px 36px 6px 8px;
    gap: 5px;
  }

  .cm-host :deep(.cm-search input.cm-textfield) {
    flex: 1 1 130px;
    min-width: 0;
    min-height: 34px;
    padding: 4px 8px;
    font-size: 14px;
  }

  .cm-host :deep(.cm-search button.cm-button) {
    min-height: 30px;
    padding: 3px 8px;
    font-size: 12px;
  }

  .cm-host :deep(.cm-search button[name="close"]) {
    position: absolute;
    top: 4px;
    right: 4px;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border-radius: var(--radius-sm);
    font-size: 18px;
    line-height: 1;
  }

  .cm-host :deep(.cm-search br) {
    display: none;
  }
}
</style>
