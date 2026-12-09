import { afterEach, describe, expect, it } from "vitest";
import { setLocalePreference, t } from "@/i18n";
import { findNextPlaceholder, mergeCandidates } from "./merger";
import {
  BUILTIN_COMMAND_SPECS,
  getRuleCandidates,
  parseCustomCommandSpecs,
} from "./specs";

describe("22+ declarative DevOps command specs", () => {
  it("provides at least 20 unique built-in DevOps/Linux command specs", () => {
    expect(BUILTIN_COMMAND_SPECS.length).toBeGreaterThanOrEqual(20);
    const names = new Set(BUILTIN_COMMAND_SPECS.map((s) => s.name));
    expect(names.size).toBe(BUILTIN_COMMAND_SPECS.length);
  });

  it("returns top-level command suggestions for an empty draft", () => {
    const hits = getRuleCandidates("", 0);
    expect(hits.length).toBeGreaterThan(0);
    expect(hits.length).toBeLessThanOrEqual(10);
    expect(hits[0].kind).toBe("command");
  });

  it("matches top-level commands case-insensitively by prefix", () => {
    expect(getRuleCandidates("kub", 3).map((c) => c.value)).toEqual(["kubectl"]);
    expect(getRuleCandidates("SYS", 3).map((c) => c.value)).toEqual(["systemctl"]);
    expect(getRuleCandidates("jour", 4).map((c) => c.value)).toEqual(["journalctl"]);
  });

  it("completes git subcommands, nested git stash subcommands, and subcommand flags", () => {
    expect(getRuleCandidates("git sta", 7).map((c) => c.value)).toEqual([
      "status",
      "stash",
    ]);
    expect(getRuleCandidates("git stash p", 11).map((c) => c.value)).toEqual([
      "push",
      "pop",
    ]);
    expect(getRuleCandidates("git status -", 12).map((c) => c.value)).toContain(
      "--branch",
    );
    expect(getRuleCandidates("git log --o", 11).map((c) => c.value)).toEqual([
      "--oneline",
    ]);
  });

  it("completes docker subcommands, docker compose nested actions, and compose flags", () => {
    expect(getRuleCandidates("docker compose u", 16).map((c) => c.value)).toEqual([
      "up",
    ]);
    expect(
      getRuleCandidates("docker compose up -", 19).map((c) => c.value),
    ).toContain("-d");
    expect(
      getRuleCandidates("docker compose up --b", 21).map((c) => c.value),
    ).toEqual(["--build"]);
    expect(getRuleCandidates("docker system p", 15).map((c) => c.value)).toEqual([
      "prune",
    ]);
  });

  it("completes kubectl nested resources, rollout subcommands, and -o output enums", () => {
    expect(getRuleCandidates("kubectl get p", 13).map((c) => c.value)).toEqual([
      "pods",
    ]);
    expect(
      getRuleCandidates("kubectl rollout r", 17).map((c) => c.value),
    ).toEqual(["restart"]);
    expect(
      getRuleCandidates("kubectl get pods -o w", 21).map((c) => c.value),
    ).toEqual(["wide"]);
    expect(
      getRuleCandidates("kubectl get pods -o ", 20).map((c) => c.value),
    ).toEqual(["wide", "yaml", "json"]);
  });

  it("completes nginx -s control signal enums and config test flags", () => {
    expect(getRuleCandidates("nginx -s re", 11).map((c) => c.value)).toEqual([
      "reload",
      "reopen",
    ]);
    expect(getRuleCandidates("nginx -", 7).map((c) => c.value)).toContain("-t");
  });

  it("completes find -type value enums (f, d, l)", () => {
    expect(
      getRuleCandidates("find /srv -type ", 16).map((c) => c.value),
    ).toEqual(["f", "d", "l"]);
  });

  it("completes curl -X HTTP method enums", () => {
    expect(getRuleCandidates("curl -X P", 9).map((c) => c.value)).toEqual([
      "POST",
      "PUT",
    ]);
  });

  it("completes systemctl subcommands and systemd flags", () => {
    expect(
      getRuleCandidates("systemctl daemon", 16).map((c) => c.value),
    ).toEqual(["daemon-reload"]);
    expect(
      getRuleCandidates("systemctl status nginx --no", 27).map((c) => c.value),
    ).toEqual(["--no-pager"]);
  });

  it("completes journalctl, tar, rsync, scp, ss, ps, tmux, chmod, chown flags", () => {
    expect(getRuleCandidates("journalctl -x", 13).map((c) => c.value)).toEqual([
      "-xe",
    ]);
    expect(getRuleCandidates("tar -cz", 7).map((c) => c.value)).toEqual(["-czvf"]);
    expect(getRuleCandidates("rsync --dr", 10).map((c) => c.value)).toEqual([
      "--dry-run",
    ]);
    expect(getRuleCandidates("scp -", 5).map((c) => c.value)).toContain("-P");
    expect(getRuleCandidates("ss -tu", 6).map((c) => c.value)).toEqual([
      "-tulpn",
    ]);
    expect(getRuleCandidates("ps au", 5).map((c) => c.value)).toEqual(["aux"]);
    expect(getRuleCandidates("tmux att", 8).map((c) => c.value)).toEqual([
      "attach",
    ]);
    expect(getRuleCandidates("chmod 60", 8).map((c) => c.value)).toEqual(["600"]);
    expect(getRuleCandidates("chown -", 7).map((c) => c.value)).toEqual(["-R"]);
  });

  it("resolves flag value enums even behind sudo and pipeline wrappers", () => {
    expect(
      getRuleCandidates("sudo kubectl get deploy -o y", 28).map((c) => c.value),
    ).toEqual(["yaml"]);
    expect(
      getRuleCandidates("ps aux | grep --col", 19).map((c) => c.value),
    ).toEqual(["--color=auto"]);
  });

  it("returns empty candidates for unknown command arguments", () => {
    expect(getRuleCandidates("unknowncmd --foo", 16)).toEqual([]);
  });

  it("deduplicates inherited flags between root spec and subcommand spec", () => {
    const custom = parseCustomCommandSpecs(
      JSON.stringify([
        {
          name: "dupcli",
          description: "dup test",
          flags: [{ name: "-f", description: "root -f" }],
          subcommands: [
            {
              name: "run",
              description: "run",
              flags: [{ name: "-f", description: "sub -f" }],
            },
          ],
        },
      ]),
    );
    const hits = getRuleCandidates("dupcli run -", 12, custom);
    expect(hits.filter((h) => h.value === "-f")).toHaveLength(1);
  });

  it("covers expanded DevOps/developer command specs (pm2, apt, ufw, helm, python3, ip, cargo)", () => {
    expect(BUILTIN_COMMAND_SPECS.length).toBeGreaterThanOrEqual(40);
    expect(getRuleCandidates("pm2 lo", 6).map((c) => c.value)).toContain("logs");
    expect(getRuleCandidates("ufw st", 6).map((c) => c.value)).toContain("status");
    expect(getRuleCandidates("helm repo ", 10).map((c) => c.value)).toEqual([
      "update",
      "list",
    ]);
    expect(getRuleCandidates("python3 -m ", 11).map((c) => c.value)).toContain("http.server");
    expect(getRuleCandidates("ip a", 4).map((c) => c.value)).toContain("addr");
  });
});

describe("custom JSON rule parser", () => {
  it("returns empty array for empty or whitespace JSON input", () => {
    expect(parseCustomCommandSpecs("")).toEqual([]);
    expect(parseCustomCommandSpecs("   \n\t  ")).toEqual([]);
  });

  it("parses valid custom JSON specs and prioritizes them before built-ins", () => {
    const custom = parseCustomCommandSpecs(
      JSON.stringify([
        {
          name: "myctl",
          description: "内部发布工具",
          subcommands: [{ name: "deploy", description: "发布到集群" }],
        },
      ]),
    );
    const hits = getRuleCandidates("myctl dep", 9, custom);
    expect(hits.map((c) => c.value)).toEqual(["deploy"]);
  });

  it("allows custom rule to override a built-in command spec", () => {
    const custom = parseCustomCommandSpecs(
      JSON.stringify([
        {
          name: "git",
          description: "公司定制 git 规则",
          subcommands: [{ name: "ship", description: "一键合入发布" }],
        },
      ]),
    );
    expect(getRuleCandidates("git sh", 6, custom).map((c) => c.value)).toEqual([
      "ship",
    ]);
  });

  it("rejects malformed JSON, non-array JSON, and entries without string name", () => {
    expect(() => parseCustomCommandSpecs("{bad json")).toThrow();
    expect(() => parseCustomCommandSpecs('{"name":"x"}')).toThrow(
      t("completion.spec.mustBeArray"),
    );
    expect(() => parseCustomCommandSpecs('[{"description":"missing name"}]')).toThrow(
      "`name`",
    );
  });
});

describe("placeholder detector & multi-source candidate merger", () => {
  afterEach(() => {
    setLocalePreference("system");
  });

  it("detects first {{placeholder}} span and trims placeholder name", () => {
    expect(findNextPlaceholder("docker logs -f {{ container }} --tail 100")).toEqual(
      {
        start: 15,
        end: 30,
        name: "container",
      },
    );
    expect(findNextPlaceholder("kubectl logs {{pod}} -c {{ctr}}")).toEqual({
      start: 13,
      end: 20,
      name: "pod",
    });
    expect(findNextPlaceholder("git status --short")).toBeNull();
  });

  it("orders remote paths first, then rules, then history/snippets", () => {
    setLocalePreference("en");
    const merged = mergeCandidates(
      [{ value: "-la", label: "-la", kind: "flag" }],
      [
        {
          id: "h1",
          command: "ls /srv/team docs",
          title: null,
          source: "history",
          sameHost: true,
          useCount: 3,
          score: 12,
        },
      ],
      [
        {
          value: "/srv/team docs/",
          label: "team docs/",
          kind: "path",
          isPath: true,
          isDir: true,
        },
      ],
      "ls /srv/te",
    );
    expect(merged.map((m) => m.sourceTag)).toEqual(["路径", "规则", "历史"]);
    expect(merged[2].replaceWholeDraft).toBe(true);
    expect(merged[2].description).toBe("Host history ×3");

    setLocalePreference("zh-CN");
    const mergedZh = mergeCandidates(
      [{ value: "-la", label: "-la", kind: "flag" }],
      [
        {
          id: "h1",
          command: "ls /srv/team docs",
          title: null,
          source: "history",
          sameHost: true,
          useCount: 3,
          score: 12,
        },
      ],
      [
        {
          value: "/srv/team docs/",
          label: "team docs/",
          kind: "path",
          isPath: true,
          isDir: true,
        },
      ],
      "ls /srv/te",
    );
    expect(mergedZh[2].description).toBe("本机历史 ×3");
  });

  it("formats snippet labels with title and marks cross-host history clearly", () => {
    setLocalePreference("en");
    const merged = mergeCandidates(
      [],
      [
        {
          id: "s1",
          command: "docker logs -f {{container}}",
          title: "看容器日志",
          source: "snippet",
          sameHost: false,
          useCount: 9,
          score: 30,
        },
        {
          id: "h2",
          command: "docker ps -a",
          title: null,
          source: "history",
          sameHost: false,
          useCount: 2,
          score: 8,
        },
      ],
      [],
      "docker",
    );
    expect(merged[0].sourceTag).toBe("收藏");
    expect(merged[0].label).toBe("看容器日志 · docker logs -f {{container}}");
    expect(merged[0].historyId).toBeUndefined();
    expect(merged[1].sourceTag).toBe("历史");
    expect(merged[1].description).toBe("History ×2");
    expect(merged[1].historyId).toBe("h2");
  });

  it("skips history entries identical to current draft and caps total merged items at 14", () => {
    const manyRules = Array.from({ length: 12 }, (_, idx) => ({
      value: `opt-${idx}`,
      label: `opt-${idx}`,
      kind: "flag" as const,
    }));
    const manyHistory = [
      {
        id: "exact",
        command: "git status",
        title: null,
        source: "history" as const,
        sameHost: true,
        useCount: 5,
        score: 20,
      },
      ...Array.from({ length: 6 }, (_, idx) => ({
        id: `h-${idx}`,
        command: `git status --extra-${idx}`,
        title: null,
        source: "history" as const,
        sameHost: true,
        useCount: 2,
        score: 10,
      })),
    ];
    const merged = mergeCandidates(manyRules, manyHistory, [], "  git status  ");
    expect(merged).toHaveLength(14);
    expect(merged.some((m) => m.value === "git status")).toBe(false);
  });
});
