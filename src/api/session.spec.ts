import { describe, expect, it } from "vitest";
import {
  buildTmuxAttachCommand,
  encodeTerminalInput,
  formatIpcError,
  parsePort,
} from "./session";

describe("session api helpers", () => {
  it("validates TCP ports strictly", () => {
    expect(parsePort("22")).toBe(22);
    expect(parsePort(" 2221 ")).toBe(2221);
    expect(parsePort("65535")).toBe(65535);
    expect(parsePort("0")).toBeNull();
    expect(parsePort("65536")).toBeNull();
    expect(parsePort("abc")).toBeNull();
    expect(parsePort("")).toBeNull();
  });

  it("encodes ASCII, Ctrl+C, and UTF-8 Chinese terminal input accurately", () => {
    expect(encodeTerminalInput("\x03")).toEqual([3]);
    expect(encodeTerminalInput("ls\r")).toEqual([108, 115, 13]);
    expect(encodeTerminalInput("中文")).toEqual([228, 184, 173, 230, 150, 135]);
  });

  it("formats structured IPC errors without throwing", () => {
    expect(
      formatIpcError({ code: "HOST_KEY_CHANGED", message: "fingerprint mismatch" }),
    ).toBe("[HOST_KEY_CHANGED] fingerprint mismatch");
    expect(formatIpcError(new Error("timeout"))).toBe("timeout");
  });

  it("quotes tmux session names safely and strips control characters", () => {
    expect(buildTmuxAttachCommand("main")).toBe("tmux attach-session -t main");
    expect(buildTmuxAttachCommand("ml train")).toBe("tmux attach-session -t 'ml train'");
    expect(buildTmuxAttachCommand("a';rm -rf /")).toBe(
      "tmux attach-session -t 'a'\\'';rm -rf /'",
    );
    expect(buildTmuxAttachCommand("bad\nline")).toBe("tmux attach-session -t badline");
  });
});
