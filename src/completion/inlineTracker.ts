import {
  applyCandidateReplacement,
  validateDraftForPaste,
} from "./draft";
import type { MergedCandidate } from "./merger";

const SENSITIVE_PROMPT_RE =
  /(?:password|passphrase|enter\s+pin|verification\s+code|secret|otp)[^:\n?]{0,64}[:?]\s*$/i;

/**
 * Checks whether the current terminal cursor line looks like a password/passphrase
 * prompt so inline TUI completion immediately suppresses and never echoes or tracks secrets.
 */
export function isSensitiveTerminalPrompt(lineText: string): boolean {
  return SENSITIVE_PROMPT_RE.test(lineText);
}

/**
 * Updates the lightweight client-side inline command buffer from an xterm `onData` chunk.
 * Resets on Enter, Ctrl+C/D/U/L, escape sequences (arrows/home/end), or control chars so
 * the tracker stays conservative and never drifts out of sync with the remote line editor.
 */
export function updateInlineBuffer(current: string, chunk: string): string {
  if (!chunk) {
    return current;
  }

  // Any ANSI escape sequence (arrows, Home/End, Alt+keys, etc.) invalidates simple end-of-line tracking
  if (chunk.includes("\x1b")) {
    return "";
  }

  let next = current;
  for (const ch of chunk) {
    const code = ch.charCodeAt(0);
    if (ch === "\r" || ch === "\n") {
      return "";
    }
    // Backspace / DEL
    if (ch === "\x7f" || ch === "\b") {
      next = next.slice(0, -1);
      continue;
    }
    // Ctrl+W (delete previous word)
    if (code === 0x17) {
      next = next.replace(/\S+\s*$/, "");
      continue;
    }
    // Any other control char (Ctrl+C, Ctrl+D, Ctrl+U, Ctrl+A/E/K/R, Tab, etc.) resets tracker
    if (code < 0x20) {
      return "";
    }
    next += ch;
  }

  // Cap length to avoid runaway tracking on huge paste chunks
  return next.length > 300 ? "" : next;
}

export interface TerminalPatchResult {
  /** Exact UTF-8 string (using `\x7f` backspaces if needed) to write to PTY, never containing `\r` or `\n`. */
  ptyPayload: string;
  /** Resulting inline command buffer after applying the candidate. */
  nextBuffer: string;
}

/**
 * Computes the minimal, safe PTY byte string to transform `currentBuffer` into the
 * accepted candidate WITHOUT sending Enter (`\r`/`\n`), strictly keeping completion
 * decoupled from execution.
 */
export function computeTerminalPatch(
  currentBuffer: string,
  candidate: MergedCandidate,
): TerminalPatchResult | null {
  let targetBuffer: string;

  if (candidate.replaceWholeDraft) {
    const check = validateDraftForPaste(candidate.value);
    if (!check.valid) {
      return null;
    }
    targetBuffer = candidate.value;
  } else {
    const replaced = applyCandidateReplacement(
      currentBuffer,
      currentBuffer.length,
      candidate,
    );
    const check = validateDraftForPaste(replaced.nextDraft);
    if (!check.valid) {
      return null;
    }
    targetBuffer = replaced.nextDraft;
  }

  // Find longest shared prefix (by code point) so we send minimum backspaces + appended suffix
  const curChars = Array.from(currentBuffer);
  const tgtChars = Array.from(targetBuffer);
  let shared = 0;
  while (
    shared < curChars.length &&
    shared < tgtChars.length &&
    curChars[shared] === tgtChars[shared]
  ) {
    shared += 1;
  }

  const backspaces = "\x7f".repeat(curChars.length - shared);
  const suffix = tgtChars.slice(shared).join("");

  return {
    ptyPayload: `${backspaces}${suffix}`,
    nextBuffer: targetBuffer,
  };
}
