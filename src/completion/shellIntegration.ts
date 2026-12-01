import { applyCandidateReplacement, validateDraftForPaste } from "./draft";
import type { MergedCandidate } from "./merger";

export type ShellIntegrationEvent =
  | { kind: "prompt_start" }
  | { kind: "prompt_end" }
  | { kind: "command_start" }
  | { kind: "command_end"; exitCode: number | null }
  | { kind: "command_line"; command: string }
  | { kind: "cwd"; path: string };

/**
 * Unescapes VS Code OSC 633;E / 633;P escaped payloads (`\x3b` -> `;`, `\\` -> `\`, `\x0a` -> `\n`).
 */
function unescapeOsc633Value(raw: string): string {
  return raw.replace(/\\(?:x([0-9a-fA-F]{2})|\\)/g, (match, hex: string | undefined) => {
    if (match === "\\\\") {
      return "\\";
    }
    if (!hex) {
      return match;
    }
    const code = Number.parseInt(hex, 16);
    return Number.isFinite(code) ? String.fromCharCode(code) : match;
  });
}

/**
 * Parses standard FinalTerm / iTerm2 / Warp (`OSC 133`) and VS Code (`OSC 633`)
 * remote shell integration markers.
 */
export function parseShellIntegrationOsc(
  oscCode: 133 | 633,
  rawPayload: string,
): ShellIntegrationEvent | null {
  const payload = rawPayload.trim();
  if (!payload) {
    return null;
  }

  const semi = payload.indexOf(";");
  const marker = (semi === -1 ? payload : payload.slice(0, semi)).trim();
  const rest = semi === -1 ? "" : payload.slice(semi + 1);

  switch (marker) {
    case "A":
      return { kind: "prompt_start" };
    case "B":
      return { kind: "prompt_end" };
    case "C":
      return { kind: "command_start" };
    case "D": {
      const codeToken = rest.split(";")[0]?.trim() ?? "";
      if (/^-?\d+$/.test(codeToken)) {
        return { kind: "command_end", exitCode: Number.parseInt(codeToken, 10) };
      }
      return { kind: "command_end", exitCode: null };
    }
    case "E": {
      if (oscCode !== 633) {
        return null;
      }
      const cmdRaw = rest.split(";")[0] ?? "";
      const command = unescapeOsc633Value(cmdRaw).replace(/[\r\n\x00-\x1f]/g, " ").trim();
      return command ? { kind: "command_line", command } : null;
    }
    case "P": {
      if (oscCode !== 633) {
        return null;
      }
      const eq = rest.indexOf("=");
      if (eq === -1) {
        return null;
      }
      const key = rest.slice(0, eq).trim();
      const val = unescapeOsc633Value(rest.slice(eq + 1)).trim();
      if (key === "Cwd" && val) {
        return { kind: "cwd", path: val };
      }
      return null;
    }
    default:
      return null;
  }
}

/**
 * Computes an inline Ghost Text suffix for the Command Bar when the cursor sits at
 * the end of a single-line draft and the top candidate strictly extends what the user typed.
 * Strictly respects completion-vs-execution decoupling (never emits newlines/control chars).
 */
export function computeGhostTextSuffix(
  draft: string,
  cursorPos: number,
  topCandidate: MergedCandidate | null,
): string {
  if (!topCandidate || !draft || cursorPos !== draft.length) {
    return "";
  }
  if (draft.includes("\n") || draft.includes("\r") || draft.trimStart().startsWith("#")) {
    return "";
  }

  let proposed: string;
  if (topCandidate.replaceWholeDraft) {
    proposed = topCandidate.value;
  } else {
    proposed = applyCandidateReplacement(draft, cursorPos, topCandidate).nextDraft;
  }

  if (proposed.length <= draft.length) {
    return "";
  }
  if (!validateDraftForPaste(proposed).valid) {
    return "";
  }
  if (!proposed.toLowerCase().startsWith(draft.toLowerCase())) {
    return "";
  }
  return proposed.slice(draft.length);
}

export const SHELL_INTEGRATION_SNIPPET_BASH =
  'PROMPT_COMMAND=\'__tp_ec=$?; printf "\\e]133;D;%s\\a\\e]7;file://%s%s\\a\\e]133;A\\a" "$__tp_ec" "$HOSTNAME" "$PWD"\'; PS1="${PS1}\\[\\e]133;B\\a\\]"';

export const SHELL_INTEGRATION_SNIPPET_ZSH =
  '__tp_precmd(){ local ec=$?; printf "\\e]133;D;%s\\a\\e]7;file://%s%s\\a\\e]133;A\\a" "$ec" "$HOST" "$PWD"; }; __tp_preexec(){ printf "\\e]133;C\\a"; }; precmd_functions+=(__tp_precmd); preexec_functions+=(__tp_preexec); PROMPT="${PROMPT}%{\\e]133;B\\a%}"';
