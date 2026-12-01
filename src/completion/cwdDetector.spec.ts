import { describe, expect, it } from "vitest";
import {
  parsePromptLineCwd,
  parseTitleCwd,
  resolveDetectedPath,
} from "./cwdDetector";

describe("passive terminal CWD detection (OSC 0/2 title & prompt fallback)", () => {
  it("expands tilde against known homeDir and strips trailing slashes", () => {
    expect(resolveDetectedPath("~", "/root")).toBe("/root");
    expect(resolveDetectedPath("~/projects/", "/home/testuser")).toBe(
      "/home/testuser/projects",
    );
    expect(resolveDetectedPath("/opt/myapp/", "/root")).toBe(
      "/opt/myapp",
    );
    expect(resolveDetectedPath("/", "/root")).toBe("/");
    expect(resolveDetectedPath("~", null)).toBeNull();
    expect(resolveDetectedPath("relative/dir", "/root")).toBeNull();
  });

  it("extracts CWD from Ubuntu/Debian/RHEL OSC 0/2 window titles", () => {
    expect(parseTitleCwd("root@prod-ubuntu: /opt/myapp", "/root")).toBe(
      "/opt/myapp",
    );
    expect(parseTitleCwd("root@prod-ubuntu: ~", "/root")).toBe("/root");
    expect(
      parseTitleCwd("testuser@dev-01:~/team docs/sub", "/home/testuser"),
    ).toBe("/home/testuser/team docs/sub");
    expect(
      parseTitleCwd("(venv) ubuntu@prod-01: /var/log/nginx/", "/home/ubuntu"),
    ).toBe("/var/log/nginx");
    expect(parseTitleCwd("/srv/app", "/root")).toBe("/srv/app");
    expect(parseTitleCwd("vim /etc/hosts", "/root")).toBeNull();
  });

  it("extracts CWD from standard Debian/Ubuntu and CentOS/RHEL prompt lines", () => {
    expect(
      parsePromptLineCwd("root@prod-ubuntu:/opt/myapp# ", "/root"),
    ).toBe("/opt/myapp");
    expect(
      parsePromptLineCwd("root@prod-ubuntu:/opt/myapp# ls -la", "/root"),
    ).toBe("/opt/myapp");
    expect(parsePromptLineCwd("root@prod-ubuntu:~# ", "/root")).toBe("/root");
    expect(
      parsePromptLineCwd("testuser@dev-01:~/src/app$ git status", "/home/testuser"),
    ).toBe("/home/testuser/src/app");
    expect(
      parsePromptLineCwd("[root@centos7 /var/www/html]# ", "/root"),
    ).toBe("/var/www/html");
    expect(
      parsePromptLineCwd("[testuser@rocky ~]$ ", "/home/testuser"),
    ).toBe("/home/testuser");
    expect(
      parsePromptLineCwd("(base) root@gpu-01:/workspace/train# ", "/root"),
    ).toBe("/workspace/train");
  });

  it("ignores normal terminal output lines that are not shell prompts", () => {
    expect(
      parsePromptLineCwd("drwxr-xr-x 2 root root 4096 /opt/myapp", "/root"),
    ).toBeNull();
    expect(
      parsePromptLineCwd("Error: /opt/myapp: permission denied", "/root"),
    ).toBeNull();
    expect(
      parsePromptLineCwd("https://github.com/org/repo", "/root"),
    ).toBeNull();
  });
});
