import { describe, expect, it } from "vitest";
import {
  computeTerminalPatch,
  isSensitiveTerminalPrompt,
  updateInlineBuffer,
} from "./inlineTracker";
import type { MergedCandidate } from "./merger";

describe("terminal inline TUI completion tracker", () => {
  it("tracks printable typing, backspace, and Ctrl+W word erase", () => {
    let buf = "";
    buf = updateInlineBuffer(buf, "git ");
    buf = updateInlineBuffer(buf, "sta");
    expect(buf).toBe("git sta");

    buf = updateInlineBuffer(buf, "\x7f");
    expect(buf).toBe("git st");

    buf = updateInlineBuffer(buf, "\x17");
    expect(buf).toBe("git ");
  });

  it("resets immediately on Enter, Ctrl+C, Ctrl+U, Tab, or ANSI escape sequences", () => {
    expect(updateInlineBuffer("git st", "\r")).toBe("");
    expect(updateInlineBuffer("git st", "\n")).toBe("");
    expect(updateInlineBuffer("git st", "\x03")).toBe("");
    expect(updateInlineBuffer("git st", "\x15")).toBe("");
    expect(updateInlineBuffer("git st", "\t")).toBe("");
    expect(updateInlineBuffer("git st", "\x1b[A")).toBe("");
  });

  it("detects sensitive password/passphrase terminal prompts to suppress popup", () => {
    expect(isSensitiveTerminalPrompt("[sudo] password for testuser: ")).toBe(true);
    expect(isSensitiveTerminalPrompt("Enter passphrase for key '/home/u/.ssh/id':")).toBe(true);
    expect(isSensitiveTerminalPrompt("Verification code: ")).toBe(true);
    expect(isSensitiveTerminalPrompt("testuser@dev-01:~$ git st")).toBe(false);
    expect(isSensitiveTerminalPrompt("testuser@dev-01:~/password-app$ ls")).toBe(false);
  });

  it("computes suffix-only PTY patch for simple word completions without sending Enter", () => {
    const cand: MergedCandidate = {
      value: "status",
      label: "status",
      kind: "subcommand",
      sourceTag: "规则",
    };
    const patch = computeTerminalPatch("git st", cand);
    expect(patch).toEqual({
      ptyPayload: "atus",
      nextBuffer: "git status",
    });
    expect(patch?.ptyPayload).not.toContain("\r");
    expect(patch?.ptyPayload).not.toContain("\n");
  });

  it("computes minimal backspace + quoted path patch for spaces in remote paths", () => {
    const cand: MergedCandidate = {
      value: "/srv/team docs/",
      label: "team docs/",
      kind: "path",
      isPath: true,
      isDir: true,
      sourceTag: "路径",
    };
    const patch = computeTerminalPatch("cd /srv/te", cand);
    expect(patch).toEqual({
      ptyPayload: `${"\x7f".repeat("/srv/te".length)}'/srv/team docs/'`,
      nextBuffer: "cd '/srv/team docs/'",
    });
  });

  it("replaces full buffer safely for history/snippet candidates and rejects multiline candidates", () => {
    const hist: MergedCandidate = {
      value: "docker compose up -d",
      label: "docker compose up -d",
      kind: "command",
      sourceTag: "历史",
      replaceWholeDraft: true,
    };
    const patch = computeTerminalPatch("doc", hist);
    expect(patch).toEqual({
      ptyPayload: "ker compose up -d",
      nextBuffer: "docker compose up -d",
    });

    const badMulti: MergedCandidate = {
      value: "echo hi\nrm -rf /",
      label: "bad",
      kind: "command",
      sourceTag: "收藏",
      replaceWholeDraft: true,
    };
    expect(computeTerminalPatch("echo", badMulti)).toBeNull();
  });
});
