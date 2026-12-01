export type ModifierMode = "off" | "oneshot" | "locked";

export interface StickyModifierState {
  ctrl: ModifierMode;
  alt: ModifierMode;
}

export type MobileAuxKeyId =
  | "esc"
  | "tab"
  | "ctrl_c"
  | "up"
  | "down"
  | "left"
  | "right"
  | "home"
  | "end"
  | "pgup"
  | "pgdn"
  | "pipe"
  | "slash"
  | "dash"
  | "tilde"
  | "underscore";

export interface ModifierTransformResult {
  payload: string;
  consumedCtrl: boolean;
  consumedAlt: boolean;
}

/**
 * Cycles a touch modifier button:
 * - single tap: off -> oneshot -> off
 * - double tap (lock): -> locked (stays armed across multiple keys until tapped again)
 */
export function toggleModifierMode(
  current: ModifierMode,
  lock = false,
): ModifierMode {
  if (lock) {
    return current === "locked" ? "off" : "locked";
  }
  return current === "off" ? "oneshot" : "off";
}

/**
 * Converts a single ASCII character to its corresponding control byte (`Ctrl+<char>`).
 * Returns `null` when the character has no standard terminal control mapping.
 */
export function charToCtrlByte(ch: string): string | null {
  if (ch.length !== 1) {
    return null;
  }
  const code = ch.charCodeAt(0);
  // a-z / A-Z -> 0x01..0x1A
  if (code >= 0x61 && code <= 0x7a) {
    return String.fromCharCode(code - 0x60);
  }
  if (code >= 0x41 && code <= 0x5a) {
    return String.fromCharCode(code - 0x40);
  }
  switch (ch) {
    case "@":
    case " ":
    case "2":
      return "\x00";
    case "[":
    case "3":
      return "\x1b";
    case "\\":
    case "4":
      return "\x1c";
    case "]":
    case "5":
      return "\x1d";
    case "^":
    case "6":
      return "\x1e";
    case "_":
    case "/":
    case "7":
      return "\x1f";
    case "?":
    case "8":
      return "\x7f";
    default:
      return null;
  }
}

/**
 * Applies armed sticky `Ctrl` / `Alt` modifiers to terminal input emitted from
 * the mobile soft keyboard or xterm. Multi-character bursts (e.g. clipboard paste
 * or IME committed words) bypass sticky modifiers so pasted text is never corrupted.
 */
export function applyStickyModifiers(
  data: string,
  state: StickyModifierState,
): ModifierTransformResult {
  const ctrlArmed = state.ctrl !== "off";
  const altArmed = state.alt !== "off";

  if (!ctrlArmed && !altArmed) {
    return { payload: data, consumedCtrl: false, consumedAlt: false };
  }

  // Only transform single-character key presses (not multi-char pastes / escape seqs)
  if (data.length !== 1) {
    return { payload: data, consumedCtrl: false, consumedAlt: false };
  }

  let out = data;
  let consumedCtrl = false;
  let consumedAlt = false;

  if (ctrlArmed) {
    const mapped = charToCtrlByte(data);
    if (mapped !== null) {
      out = mapped;
      consumedCtrl = state.ctrl === "oneshot";
    }
  }

  if (altArmed) {
    const code = data.charCodeAt(0);
    // Apply Meta/Alt ESC prefix to printable ASCII or Ctrl-mapped single byte
    if (consumedCtrl || ctrlArmed || (code >= 0x20 && code <= 0x7e)) {
      out = `\x1b${out}`;
      consumedAlt = state.alt === "oneshot";
    }
  }

  return { payload: out, consumedCtrl, consumedAlt };
}

function xtermModifierParam(ctrlArmed: boolean, altArmed: boolean): number {
  if (ctrlArmed && altArmed) {
    return 7;
  }
  if (ctrlArmed) {
    return 5;
  }
  if (altArmed) {
    return 3;
  }
  return 1;
}

/**
 * Encodes a touch auxiliary bar key press into the ANSI / VT escape sequence
 * expected by OpenSSH PTY shells (Bash/Zsh/vim/tmux), respecting armed `Ctrl`/`Alt`.
 */
export function encodeAuxKey(
  key: MobileAuxKeyId,
  state: StickyModifierState,
): ModifierTransformResult {
  const ctrlArmed = state.ctrl !== "off";
  const altArmed = state.alt !== "off";
  const modParam = xtermModifierParam(ctrlArmed, altArmed);

  switch (key) {
    case "esc":
      return { payload: "\x1b", consumedCtrl: false, consumedAlt: false };
    case "ctrl_c":
      return {
        payload: "\x03",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "tab":
      return {
        payload: altArmed ? "\x1b\t" : "\t",
        consumedCtrl: false,
        consumedAlt: state.alt === "oneshot",
      };
    case "up":
      return {
        payload: modParam > 1 ? `\x1b[1;${modParam}A` : "\x1b[A",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "down":
      return {
        payload: modParam > 1 ? `\x1b[1;${modParam}B` : "\x1b[B",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "right":
      return {
        payload: modParam > 1 ? `\x1b[1;${modParam}C` : "\x1b[C",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "left":
      return {
        payload: modParam > 1 ? `\x1b[1;${modParam}D` : "\x1b[D",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "home":
      return {
        payload: modParam > 1 ? `\x1b[1;${modParam}H` : "\x1b[H",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "end":
      return {
        payload: modParam > 1 ? `\x1b[1;${modParam}F` : "\x1b[F",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "pgup":
      return {
        payload: modParam > 1 ? `\x1b[5;${modParam}~` : "\x1b[5~",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "pgdn":
      return {
        payload: modParam > 1 ? `\x1b[6;${modParam}~` : "\x1b[6~",
        consumedCtrl: state.ctrl === "oneshot",
        consumedAlt: state.alt === "oneshot",
      };
    case "pipe":
      return applyStickyModifiers("|", state);
    case "slash":
      return applyStickyModifiers("/", state);
    case "dash":
      return applyStickyModifiers("-", state);
    case "tilde":
      return applyStickyModifiers("~", state);
    case "underscore":
      return applyStickyModifiers("_", state);
  }
}
