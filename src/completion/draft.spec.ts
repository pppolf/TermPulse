import { describe, expect, it } from "vitest";
import { t } from "@/i18n";
import {
  applyCandidateReplacement,
  extractCursorContext,
  isImeComposingKeyEvent,
  validateDraftForPaste,
} from "./draft";
import {
  getLocalRuleCandidates,
  normalizePosixPath,
  parseOsc7Cwd,
  parseRemotePathQuery,
} from "./prototypeRules";
import { quoteShellPath } from "./quoting";

describe("command bar draft parsing, cursor isolation & quoting", () => {
  it("replaces mid-command word while preserving right-hand arguments (git sta --short)", () => {
    const draft = "git sta --short";
    const cursor = 7;
    const candidates = getLocalRuleCandidates(draft, cursor);
    expect(candidates.map((c) => c.value)).toEqual(["status", "stash"]);

    const { nextDraft, nextCursor } = applyCandidateReplacement(
      draft,
      cursor,
      candidates[0],
    );
    expect(nextDraft).toBe("git status --short");
    expect(nextCursor).toBe("git status".length);
  });

  it("replaces entire active word when cursor sits inside the middle of a token", () => {
    const draft = "git stx --branch";
    const { nextDraft, nextCursor } = applyCandidateReplacement(draft, 6, {
      value: "status",
      label: "status",
      kind: "subcommand",
    });
    expect(nextDraft).toBe("git status --branch");
    expect(nextCursor).toBe(10);
  });

  it("extracts context cleanly when cursor is on whitespace between tokens", () => {
    const ctx = extractCursorContext("git  --short", 4);
    expect(ctx.commandTokens).toEqual(["git", ""]);
    expect(ctx.activeCommandIndex).toBe(1);
    expect(ctx.replaceStart).toBe(4);
    expect(ctx.replaceEnd).toBe(4);
  });

  it("clamps out-of-range cursor indices safely without throwing", () => {
    const neg = extractCursorContext("git status", -10);
    expect(neg.replaceStart).toBe(0);
    expect(neg.currentPrefix).toBe("");

    const over = extractCursorContext("git sta", 999);
    expect(over.currentPrefix).toBe("sta");
    expect(over.replaceEnd).toBe(7);
  });

  it("isolates pipeline command after | separator", () => {
    const hits = getLocalRuleCandidates("cat app.log | gr", 16);
    expect(hits.map((c) => c.value)).toEqual(["grep"]);
  });

  it("isolates downstream command after || separator", () => {
    const hits = getLocalRuleCandidates("test -f /tmp/ok || sys", 22);
    expect(hits.map((c) => c.value)).toEqual(["systemctl"]);
  });

  it("isolates downstream command after && separator", () => {
    const hits = getLocalRuleCandidates("echo ok && doc", 14);
    expect(hits.map((c) => c.value)).toEqual(["docker"]);
  });

  it("isolates downstream command after ; separator", () => {
    const hits = getLocalRuleCandidates("cd /var/log; tai", 16);
    expect(hits.map((c) => c.value)).toEqual(["tail"]);
  });

  it("does not split separators that appear inside quoted strings", () => {
    const ctx = extractCursorContext('grep "a|b;c&&d" /var/l', 22);
    expect(ctx.commandTokens).toEqual(["grep", "a|b;c&&d", "/var/l"]);
    expect(ctx.activeCommandIndex).toBe(2);
  });

  it("handles bare sudo prefix accurately", () => {
    const hits = getLocalRuleCandidates("sudo systemctl st", 17);
    expect(hits.map((c) => c.value)).toContain("status");
    expect(hits.map((c) => c.value)).toContain("start");
    expect(hits.map((c) => c.value)).toContain("stop");
  });

  it("strips sudo flags including -u <user> and -E before command head", () => {
    const ctx = extractCursorContext("sudo -u www-data -E systemctl re", 32);
    expect(ctx.commandTokens).toEqual(["systemctl", "re"]);
    expect(ctx.activeCommandIndex).toBe(1);
    const hits = getLocalRuleCandidates("sudo -u www-data -E systemctl re", 32);
    expect(hits.map((c) => c.value)).toEqual(["restart", "reload"]);
  });

  it("strips multiple KEY=VALUE env assignments and env command wrapper", () => {
    const ctx = extractCursorContext("NODE_ENV=prod DEBUG=1 env git lo", 32);
    expect(ctx.commandTokens).toEqual(["git", "lo"]);
    expect(ctx.activeCommandIndex).toBe(1);
  });

  it("strips nested sudo + env + KEY=VALUE wrappers", () => {
    const ctx = extractCursorContext("sudo FOO=bar env tail -", 23);
    expect(ctx.commandTokens).toEqual(["tail", "-"]);
    expect(ctx.activeCommandIndex).toBe(1);
  });

  it("preserves cursor segment when editing the first segment before a pipe", () => {
    const draft = "git sta | head -n 5";
    const { nextDraft, nextCursor } = applyCandidateReplacement(draft, 7, {
      value: "status",
      label: "status",
      kind: "subcommand",
    });
    expect(nextDraft).toBe("git status | head -n 5");
    expect(nextCursor).toBe(10);
  });

  it("keeps safe unquoted POSIX paths unquoted", () => {
    expect(quoteShellPath("/srv/bigdir/file_01-a.log", "none")).toBe(
      "/srv/bigdir/file_01-a.log",
    );
  });

  it("single-quotes paths containing spaces", () => {
    expect(quoteShellPath("/srv/team docs/report.txt", "none")).toBe(
      "'/srv/team docs/report.txt'",
    );
  });

  it("escapes embedded single quotes using POSIX '\\'' sequence", () => {
    expect(quoteShellPath("/srv/special'quote/", "none")).toBe(
      "'/srv/special'\\''quote/'",
    );
    expect(quoteShellPath("/srv/special'quote/", "single")).toBe(
      "/srv/special'\\''quote/",
    );
  });

  it("escapes double-quote metacharacters ($, `, \\, \") inside double quote context", () => {
    expect(quoteShellPath('/srv/$HOME/"a"`b`\\c', "double")).toBe(
      '/srv/\\$HOME/\\"a\\"\\`b\\`\\\\c',
    );
  });

  it("quotes Unicode / CJK paths cleanly", () => {
    expect(quoteShellPath("/srv/运维文档/日志.log", "none")).toBe(
      "'/srv/运维文档/日志.log'",
    );
  });

  it("wraps unquoted path token with spaces on candidate replacement", () => {
    const replaced = applyCandidateReplacement("cd /srv/te", 10, {
      value: "/srv/team docs/",
      label: "team docs/",
      kind: "path",
      isPath: true,
      isDir: true,
    });
    expect(replaced.nextDraft).toBe("cd '/srv/team docs/'");
  });

  it("avoids double-wrapping when replacing inside an unclosed double quote", () => {
    const replaced = applyCandidateReplacement('cd "/srv/te', 11, {
      value: "/srv/team docs/",
      label: "team docs/",
      kind: "path",
      isPath: true,
      isDir: true,
    });
    expect(replaced.nextDraft).toBe('cd "/srv/team docs/');
  });

  it("preserves closing double quote when replacing inside a closed double-quoted token", () => {
    const replaced = applyCandidateReplacement('cd "/srv/te" && ls', 11, {
      value: "/srv/team docs/",
      label: "team docs/",
      kind: "path",
      isPath: true,
      isDir: true,
    });
    expect(replaced.nextDraft).toBe('cd "/srv/team docs/" && ls');
  });

  it("avoids double-wrapping inside an unclosed single quote with embedded apostrophe", () => {
    const replaced = applyCandidateReplacement("cd '/srv/sp", 11, {
      value: "/srv/special'quote/",
      label: "special'quote/",
      kind: "path",
      isPath: true,
      isDir: true,
    });
    expect(replaced.nextDraft).toBe("cd '/srv/special'\\''quote/");
  });

  it("preserves closing single quote when replacing a closed single-quoted token", () => {
    const replaced = applyCandidateReplacement("ls '/srv/te' -la", 11, {
      value: "/srv/team docs/",
      label: "team docs/",
      kind: "path",
      isPath: true,
      isDir: true,
    });
    expect(replaced.nextDraft).toBe("ls '/srv/team docs/' -la");
  });

  it("unescapes backslash-escaped spaces when computing active path prefix", () => {
    const ctx = extractCursorContext("ls /srv/team\\ d", 15);
    expect(ctx.currentPrefix).toBe("/srv/team d");
  });
});

describe("remote path queries, POSIX normalization & OSC 7 CWD parsing", () => {
  it("parses root and nested absolute remote path queries", () => {
    expect(parseRemotePathQuery("ls /", 4)).toEqual({
      dirPath: "/",
      entryPrefix: "",
      valuePrefix: "/",
    });
    expect(parseRemotePathQuery("cd /srv/", 8)).toEqual({
      dirPath: "/srv",
      entryPrefix: "",
      valuePrefix: "/srv/",
    });
    expect(parseRemotePathQuery("cd /srv/te", 10)).toEqual({
      dirPath: "/srv",
      entryPrefix: "te",
      valuePrefix: "/srv/",
    });
    expect(parseRemotePathQuery("tail -f /var/log/ng", 19)).toEqual({
      dirPath: "/var/log",
      entryPrefix: "ng",
      valuePrefix: "/var/log/",
    });
  });

  it("returns null for bare words or relative paths when remoteCwd is unknown", () => {
    expect(parseRemotePathQuery("cd relative/path", 16)).toBeNull();
    expect(parseRemotePathQuery("ls ./sub/file", 13, null)).toBeNull();
    expect(parseRemotePathQuery("git status", 10, "/srv")).toBeNull();
  });

  it("resolves ./ relative path queries when OSC 7 remoteCwd is known", () => {
    expect(parseRemotePathQuery("cat ./sub/re", 12, "/srv/team docs")).toEqual({
      dirPath: "/srv/team docs/sub",
      entryPrefix: "re",
      valuePrefix: "./sub/",
    });
    expect(parseRemotePathQuery("ls ./", 5, "/")).toEqual({
      dirPath: "/",
      entryPrefix: "",
      valuePrefix: "./",
    });
  });

  it("resolves ../ parent relative path queries against OSC 7 remoteCwd", () => {
    expect(parseRemotePathQuery("cd ../bi", 8, "/srv/team docs")).toEqual({
      dirPath: "/srv",
      entryPrefix: "bi",
      valuePrefix: "../",
    });
    expect(parseRemotePathQuery("ls ../../etc/ng", 15, "/srv/app")).toEqual({
      dirPath: "/etc",
      entryPrefix: "ng",
      valuePrefix: "../../etc/",
    });
  });

  it("normalizes POSIX paths with dot segments, duplicate slashes, and root clamping", () => {
    expect(normalizePosixPath("/srv/app", "./logs//./nginx")).toBe(
      "/srv/app/logs/nginx",
    );
    expect(normalizePosixPath("/srv/app", "../../../../etc/ssh")).toBe(
      "/etc/ssh",
    );
    expect(normalizePosixPath("/", "..")).toBe("/");
    expect(normalizePosixPath("/srv", "/var/log/")).toBe("/var/log");
  });

  it("parses valid OSC 7 file:// URI payloads including percent-encoded UTF-8 spaces", () => {
    expect(parseOsc7Cwd("file://dev-01/srv/team%20docs/")).toBe(
      "/srv/team docs",
    );
    expect(parseOsc7Cwd("file:///var/log")).toBe("/var/log");
    expect(parseOsc7Cwd("file://host/")).toBe("/");
    expect(parseOsc7Cwd("file://host/srv/%E8%BF%90%E7%BB%B4")).toBe("/srv/运维");
  });

  it("rejects invalid or non-file OSC 7 payloads gracefully", () => {
    expect(parseOsc7Cwd("")).toBeNull();
    expect(parseOsc7Cwd("https://example.com/srv")).toBeNull();
    expect(parseOsc7Cwd("file://host-without-slash")).toBeNull();
    expect(parseOsc7Cwd("file://host/%E0%A4%A")).toBe("/%E0%A4%A");
  });
});

describe("paste safety & cross-browser IME guard", () => {
  it("accepts clean single-line commands including UTF-8 arguments", () => {
    expect(validateDraftForPaste("git status --short")).toEqual({
      valid: true,
      singleLineSuggestion: "git status --short",
    });
    expect(validateDraftForPaste("echo '你好 TermPulse'").valid).toBe(true);
  });

  it("blocks LF, CRLF, and bare CR newlines with collapsed single-line suggestion", () => {
    const lf = validateDraftForPaste("echo a\nrm -rf /tmp/x");
    expect(lf.valid).toBe(false);
    expect(lf.singleLineSuggestion).toBe("echo a rm -rf /tmp/x");

    const crlf = validateDraftForPaste("ls -la\r\npwd\r\n");
    expect(crlf.valid).toBe(false);
    expect(crlf.singleLineSuggestion).toBe("ls -la pwd");

    const cr = validateDraftForPaste("uptime\rwhoami");
    expect(cr.valid).toBe(false);
    expect(cr.singleLineSuggestion).toBe("uptime whoami");
  });

  it("blocks dangerous ASCII control characters (NUL, ETX, ESC, DEL)", () => {
    for (const bad of ["echo \x00hi", "echo \x03hi", "echo \x1b[31mhi", "echo \x7fhi"]) {
      const res = validateDraftForPaste(bad);
      expect(res.valid).toBe(false);
      expect(res.reason).toBe(t("completion.draft.controlChar"));
    }
    expect(validateDraftForPaste("echo \x03hi").singleLineSuggestion).toBe("echo hi");
  });

  it("blocks IME composition Enter across Chromium, Firefox, and Safari/WKWebView", () => {
    expect(
      isImeComposingKeyEvent({ isComposing: true, keyCode: 13, timeStamp: 100 }, null),
    ).toBe(true);
    expect(
      isImeComposingKeyEvent({ isComposing: false, keyCode: 229, timeStamp: 100 }, null),
    ).toBe(true);
    // Safari bug 165004: compositionend arrives just before or after keydown within 50ms
    expect(
      isImeComposingKeyEvent({ isComposing: false, keyCode: 13, timeStamp: 104 }, 100),
    ).toBe(true);
    expect(
      isImeComposingKeyEvent({ isComposing: false, keyCode: 13, timeStamp: 98 }, 100),
    ).toBe(true);
    expect(
      isImeComposingKeyEvent({ isComposing: false, keyCode: 13, timeStamp: 149 }, 100),
    ).toBe(true);
    // Settled normal Enter outside 50ms window or without prior composition
    expect(
      isImeComposingKeyEvent({ isComposing: false, keyCode: 13, timeStamp: 150 }, 100),
    ).toBe(false);
    expect(
      isImeComposingKeyEvent({ isComposing: false, keyCode: 13, timeStamp: 100 }, null),
    ).toBe(false);
  });
});
