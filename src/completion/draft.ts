import { t } from "@/i18n";
import { quoteShellPath, type QuoteContext } from "./quoting";

export interface DraftValidationResult {
  valid: boolean;
  reason?: string;
  singleLineSuggestion: string;
}

export interface ParsedToken {
  raw: string;
  value: string;
  start: number;
  end: number;
  quoteContext: QuoteContext;
  hasClosingQuote: boolean;
}

export interface CursorContext {
  /** Logical tokens in the active sub-command segment after stripping sudo/env prefixes. */
  commandTokens: string[];
  /** Index of the active token within `commandTokens` (may equal length when starting a new word). */
  activeCommandIndex: number;
  /** Unquoted logical prefix of the word being edited up to the cursor. */
  currentPrefix: string;
  /** Exact [replaceStart, replaceEnd] span in the original draft string. */
  replaceStart: number;
  replaceEnd: number;
  quoteContext: QuoteContext;
  hasClosingQuote: boolean;
}

export interface CompletionCandidate {
  value: string;
  label: string;
  kind: "command" | "subcommand" | "flag" | "path";
  description?: string;
  sourceHost?: string;
  isDir?: boolean;
  isPath?: boolean;
}

const CONTROL_CHAR_RE = /[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/;
const ENV_ASSIGN_RE = /^[A-Za-z_][A-Za-z0-9_]*=.*/;

/**
 * Enforces the safety invariant: command-bar drafts must be single-line and free of
 * dangerous control characters before being pasted into the terminal.
 */
export function validateDraftForPaste(draft: string): DraftValidationResult {
  const hasNewline = draft.includes("\n") || draft.includes("\r");
  const hasControl = CONTROL_CHAR_RE.test(draft);

  if (!hasNewline && !hasControl) {
    return {
      valid: true,
      singleLineSuggestion: draft,
    };
  }

  const cleaned = draft
    .replace(/\r\n|\r|\n/g, " ")
    .replace(/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/g, "")
    .replace(/\s{2,}/g, " ")
    .trim();

  return {
    valid: false,
    reason: hasNewline
      ? t("completion.draft.newline")
      : t("completion.draft.controlChar"),
    singleLineSuggestion: cleaned,
  };
}

/**
 * IME safety guard implementing native `isComposing`, `keyCode === 229`, and the
 * Safari/WKWebView 50ms post-compositionend `event.timeStamp` window.
 */
export function isImeComposingKeyEvent(
  event: { isComposing?: boolean; keyCode?: number; timeStamp?: number },
  lastCompositionEndAt: number | null,
): boolean {
  if (event.isComposing || event.keyCode === 229) {
    return true;
  }
  if (
    lastCompositionEndAt !== null &&
    typeof event.timeStamp === "number" &&
    Math.abs(event.timeStamp - lastCompositionEndAt) < 50
  ) {
    return true;
  }
  return false;
}

interface RawSegment {
  start: number;
  end: number;
  tokens: ParsedToken[];
}

function parseSegments(input: string): RawSegment[] {
  const segments: RawSegment[] = [];
  let segStart = 0;
  let tokens: ParsedToken[] = [];
  let i = 0;
  const len = input.length;

  const pushSegment = (segEnd: number) => {
    segments.push({ start: segStart, end: segEnd, tokens });
    tokens = [];
  };

  while (i < len) {
    const ch = input[i];

    // Skip whitespace
    if (ch === " " || ch === "\t") {
      i += 1;
      continue;
    }

    // Unquoted command separators: |, ||, &&, ;
    if (ch === ";") {
      pushSegment(i);
      i += 1;
      segStart = i;
      continue;
    }
    if (ch === "|") {
      pushSegment(i);
      i += input[i + 1] === "|" ? 2 : 1;
      segStart = i;
      continue;
    }
    if (ch === "&" && input[i + 1] === "&") {
      pushSegment(i);
      i += 2;
      segStart = i;
      continue;
    }

    // Parse a single shell word token
    const tokenStart = i;
    let value = "";
    let quoteContext: QuoteContext = "none";
    let inQuote: QuoteContext = "none";
    let hasClosingQuote = false;

    if (ch === "'") {
      quoteContext = "single";
      inQuote = "single";
      i += 1;
    } else if (ch === '"') {
      quoteContext = "double";
      inQuote = "double";
      i += 1;
    }

    while (i < len) {
      const c = input[i];
      if (inQuote === "single") {
        if (c === "'") {
          inQuote = "none";
          hasClosingQuote = true;
          i += 1;
          break;
        }
        value += c;
        i += 1;
      } else if (inQuote === "double") {
        if (c === "\\" && i + 1 < len) {
          value += input[i + 1];
          i += 2;
          continue;
        }
        if (c === '"') {
          inQuote = "none";
          hasClosingQuote = true;
          i += 1;
          break;
        }
        value += c;
        i += 1;
      } else {
        if (
          c === " " ||
          c === "\t" ||
          c === ";" ||
          c === "|" ||
          (c === "&" && input[i + 1] === "&")
        ) {
          break;
        }
        if (c === "\\" && i + 1 < len) {
          value += input[i + 1];
          i += 2;
          continue;
        }
        if (c === "'") {
          inQuote = "single";
          if (quoteContext === "none") {
            quoteContext = "single";
          }
          i += 1;
          continue;
        }
        if (c === '"') {
          inQuote = "double";
          if (quoteContext === "none") {
            quoteContext = "double";
          }
          i += 1;
          continue;
        }
        value += c;
        i += 1;
      }
    }

    tokens.push({
      raw: input.slice(tokenStart, i),
      value,
      start: tokenStart,
      end: i,
      quoteContext,
      hasClosingQuote,
    });
  }

  pushSegment(len);
  return segments;
}

/**
 * Analyzes the active command segment and word at `cursor` so Tab/click completion
 * can replace only the current token while preserving everything to its right.
 */
export function extractCursorContext(draft: string, rawCursor: number): CursorContext {
  const cursor = Math.max(0, Math.min(rawCursor, draft.length));
  const segments = parseSegments(draft);
  const seg =
    segments.find((s) => cursor >= s.start && cursor <= s.end) ??
    segments[segments.length - 1];

  // Find token containing or immediately touching the cursor
  let activeTokenIndex = -1;
  for (let idx = 0; idx < seg.tokens.length; idx += 1) {
    const t = seg.tokens[idx];
    if (cursor >= t.start && cursor <= t.end) {
      activeTokenIndex = idx;
      break;
    }
  }

  let tokensBeforeCursor: ParsedToken[];
  let replaceStart: number;
  let replaceEnd: number;
  let currentPrefix: string;
  let quoteContext: QuoteContext = "none";
  let hasClosingQuote = false;

  if (activeTokenIndex >= 0) {
    const active = seg.tokens[activeTokenIndex];
    tokensBeforeCursor = seg.tokens.slice(0, activeTokenIndex);
    replaceStart = active.start;
    replaceEnd = active.end;
    quoteContext = active.quoteContext;
    hasClosingQuote = active.hasClosingQuote;

    // Prefix is the logical text from active.start up to cursor
    const rawSlice = draft.slice(active.start, cursor);
    if (quoteContext === "single") {
      currentPrefix = rawSlice.startsWith("'") ? rawSlice.slice(1) : rawSlice;
    } else if (quoteContext === "double") {
      currentPrefix = (rawSlice.startsWith('"') ? rawSlice.slice(1) : rawSlice).replace(
        /\\(.)/g,
        "$1",
      );
    } else {
      currentPrefix = rawSlice.replace(/\\(.)/g, "$1");
    }
  } else {
    tokensBeforeCursor = seg.tokens.filter((t) => t.end <= cursor);
    replaceStart = cursor;
    replaceEnd = cursor;
    currentPrefix = "";
  }

  // Strip leading `sudo`, `env`, and `KEY=VALUE` wrappers to locate the actual command head
  const rawValues = tokensBeforeCursor.map((t) => t.value);
  let stripCount = 0;
  while (stripCount < rawValues.length) {
    const word = rawValues[stripCount];
    if (word === "sudo" || word === "env" || ENV_ASSIGN_RE.test(word)) {
      stripCount += 1;
      // Skip simple sudo flags like `-u root` or `-E`
      if (word === "sudo") {
        while (
          stripCount < rawValues.length &&
          rawValues[stripCount].startsWith("-")
        ) {
          const flag = rawValues[stripCount];
          stripCount += 1;
          if (flag === "-u" && stripCount < rawValues.length) {
            stripCount += 1;
          }
        }
      }
      continue;
    }
    break;
  }

  const commandTokens = rawValues.slice(stripCount);
  const activeCommandIndex = commandTokens.length;
  commandTokens.push(currentPrefix);

  return {
    commandTokens,
    activeCommandIndex,
    currentPrefix,
    replaceStart,
    replaceEnd,
    quoteContext,
    hasClosingQuote,
  };
}

/**
 * Replaces only the active word token at `cursor` with `candidate`, keeping all right-hand
 * arguments intact (e.g., `git sta| --short` -> `git status| --short`).
 */
export function applyCandidateReplacement(
  draft: string,
  cursor: number,
  candidate: CompletionCandidate,
): { nextDraft: string; nextCursor: number } {
  const ctx = extractCursorContext(draft, cursor);

  let replacement: string;
  if (candidate.isPath) {
    if (ctx.quoteContext === "single") {
      const inner = quoteShellPath(candidate.value, "single");
      replacement = ctx.hasClosingQuote ? `'${inner}'` : `'${inner}`;
    } else if (ctx.quoteContext === "double") {
      const inner = quoteShellPath(candidate.value, "double");
      replacement = ctx.hasClosingQuote ? `"${inner}"` : `"${inner}`;
    } else {
      replacement = quoteShellPath(candidate.value, "none");
    }
  } else {
    replacement = candidate.value;
  }

  const before = draft.slice(0, ctx.replaceStart);
  const after = draft.slice(ctx.replaceEnd);
  const nextDraft = `${before}${replacement}${after}`;
  const nextCursor = before.length + replacement.length;

  return { nextDraft, nextCursor };
}
