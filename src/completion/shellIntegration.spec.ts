import { describe, expect, it } from "vitest";
import type { MergedCandidate } from "./merger";
import {
  computeGhostTextSuffix,
  parseShellIntegrationOsc,
} from "./shellIntegration";

describe("OSC 133 / 633 shell integration parser", () => {
  it("parses prompt lifecycle markers and exit codes cleanly", () => {
    expect(parseShellIntegrationOsc(133, "A")).toEqual({ kind: "prompt_start" });
    expect(parseShellIntegrationOsc(133, "B")).toEqual({ kind: "prompt_end" });
    expect(parseShellIntegrationOsc(133, "C")).toEqual({ kind: "command_start" });
    expect(parseShellIntegrationOsc(133, "D;0")).toEqual({
      kind: "command_end",
      exitCode: 0,
    });
    expect(parseShellIntegrationOsc(133, "D;127")).toEqual({
      kind: "command_end",
      exitCode: 127,
    });
    expect(parseShellIntegrationOsc(133, "D")).toEqual({
      kind: "command_end",
      exitCode: null,
    });
  });

  it("parses VS Code OSC 633 Cwd and command line unescaping", () => {
    expect(parseShellIntegrationOsc(633, "P;Cwd=/var/log/nginx")).toEqual({
      kind: "cwd",
      path: "/var/log/nginx",
    });
    expect(parseShellIntegrationOsc(633, "E;echo a\\x3b echo b")).toEqual({
      kind: "command_line",
      command: "echo a; echo b",
    });
  });
});

describe("computeGhostTextSuffix", () => {
  const historyCand: MergedCandidate = {
    value: "systemctl status nginx --no-pager",
    label: "systemctl status nginx --no-pager",
    kind: "command",
    sourceTag: "历史",
    replaceWholeDraft: true,
  };

  const ruleCand: MergedCandidate = {
    value: "status",
    label: "status",
    kind: "subcommand",
    sourceTag: "规则",
  };

  it("returns the matching tail suffix when cursor is at the end of draft", () => {
    expect(computeGhostTextSuffix("systemctl sta", 13, historyCand)).toBe(
      "tus nginx --no-pager",
    );
    expect(computeGhostTextSuffix("git sta", 7, ruleCand)).toBe("tus");
  });

  it("suppresses ghost text when cursor is mid-draft, prefix diverges, or in AI `#` prompt mode", () => {
    expect(computeGhostTextSuffix("systemctl sta", 5, historyCand)).toBe("");
    expect(computeGhostTextSuffix("docker ps", 9, historyCand)).toBe("");
    expect(computeGhostTextSuffix("# 查端口占用", 7, historyCand)).toBe("");
  });
});
