import { describe, expect, it } from "vitest";
import {
  applyStickyModifiers,
  charToCtrlByte,
  encodeAuxKey,
  toggleModifierMode,
} from "./mobileKeys";

describe("mobileKeys sticky modifier & ANSI encoding", () => {
  it("cycles single-tap oneshot and double-tap locked modifier modes", () => {
    expect(toggleModifierMode("off")).toBe("oneshot");
    expect(toggleModifierMode("oneshot")).toBe("off");
    expect(toggleModifierMode("locked")).toBe("off");
    expect(toggleModifierMode("off", true)).toBe("locked");
    expect(toggleModifierMode("oneshot", true)).toBe("locked");
    expect(toggleModifierMode("locked", true)).toBe("off");
  });

  it("maps letters and punctuation to standard ASCII control bytes", () => {
    expect(charToCtrlByte("c")).toBe("\x03");
    expect(charToCtrlByte("C")).toBe("\x03");
    expect(charToCtrlByte("d")).toBe("\x04");
    expect(charToCtrlByte("l")).toBe("\x0c");
    expect(charToCtrlByte("z")).toBe("\x1a");
    expect(charToCtrlByte("[")).toBe("\x1b");
    expect(charToCtrlByte(" ")).toBe("\x00");
    expect(charToCtrlByte("中")).toBeNull();
  });

  it("applies sticky oneshot Ctrl+C and disarms Ctrl automatically", () => {
    const res = applyStickyModifiers("c", { ctrl: "oneshot", alt: "off" });
    expect(res).toEqual({
      payload: "\x03",
      consumedCtrl: true,
      consumedAlt: false,
    });
  });

  it("keeps locked Ctrl armed across multiple keystrokes", () => {
    const res = applyStickyModifiers("a", { ctrl: "locked", alt: "off" });
    expect(res).toEqual({
      payload: "\x01",
      consumedCtrl: false,
      consumedAlt: false,
    });
  });

  it("prefixes Alt/Meta with ESC and combines Ctrl+Alt cleanly", () => {
    expect(applyStickyModifiers("b", { ctrl: "off", alt: "oneshot" })).toEqual({
      payload: "\x1bb",
      consumedCtrl: false,
      consumedAlt: true,
    });
    expect(
      applyStickyModifiers("f", { ctrl: "oneshot", alt: "oneshot" }),
    ).toEqual({
      payload: "\x1b\x06",
      consumedCtrl: true,
      consumedAlt: true,
    });
  });

  it("does not corrupt multi-character pastes or CJK words when Ctrl is armed", () => {
    expect(
      applyStickyModifiers("git status", { ctrl: "oneshot", alt: "off" }),
    ).toEqual({
      payload: "git status",
      consumedCtrl: false,
      consumedAlt: false,
    });
    expect(applyStickyModifiers("你", { ctrl: "oneshot", alt: "off" })).toEqual(
      {
        payload: "你",
        consumedCtrl: false,
        consumedAlt: false,
      },
    );
  });

  it("encodes aux bar keys including modified arrows and instant Ctrl+C", () => {
    expect(encodeAuxKey("esc", { ctrl: "off", alt: "off" }).payload).toBe("\x1b");
    expect(encodeAuxKey("tab", { ctrl: "off", alt: "off" }).payload).toBe("\t");
    expect(encodeAuxKey("ctrl_c", { ctrl: "off", alt: "off" }).payload).toBe("\x03");
    expect(encodeAuxKey("left", { ctrl: "off", alt: "off" }).payload).toBe("\x1b[D");
    expect(encodeAuxKey("right", { ctrl: "oneshot", alt: "off" })).toEqual({
      payload: "\x1b[1;5C",
      consumedCtrl: true,
      consumedAlt: false,
    });
    expect(encodeAuxKey("left", { ctrl: "off", alt: "oneshot" })).toEqual({
      payload: "\x1b[1;3D",
      consumedCtrl: false,
      consumedAlt: true,
    });
    expect(encodeAuxKey("pipe", { ctrl: "off", alt: "off" }).payload).toBe("|");
    expect(encodeAuxKey("slash", { ctrl: "oneshot", alt: "off" })).toEqual({
      payload: "\x1f",
      consumedCtrl: true,
      consumedAlt: false,
    });
  });
});
