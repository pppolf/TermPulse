import { describe, expect, it } from "vitest";
import { detectEditorLanguage } from "./editorLanguages";

describe("detectEditorLanguage", () => {
  it("recognizes ops config files and server paths", () => {
    expect(detectEditorLanguage("/etc/nginx/nginx.conf")).toBe("nginx");
    expect(detectEditorLanguage("/etc/nginx/conf.d/api.conf")).toBe("nginx");
    expect(detectEditorLanguage("/srv/app/Dockerfile.prod")).toBe("dockerfile");
    expect(detectEditorLanguage("/etc/systemd/system/termpulse.service")).toBe("ini");
    expect(detectEditorLanguage("/srv/app/.env.production")).toBe("ini");
    expect(detectEditorLanguage("/etc/ssh/sshd_config")).toBe("ini");
    expect(detectEditorLanguage("/srv/app/docker-compose.yml")).toBe("yaml");
    expect(detectEditorLanguage("/srv/app/Cargo.toml")).toBe("toml");
    expect(detectEditorLanguage("/root/.bashrc")).toBe("shell");
  });

  it("recognizes common programming languages and shebangs", () => {
    expect(detectEditorLanguage("/srv/app/main.ts")).toBe("typescript");
    expect(detectEditorLanguage("/srv/app/server.rs")).toBe("rust");
    expect(detectEditorLanguage("/srv/app/worker.py")).toBe("python");
    expect(detectEditorLanguage("/srv/app/cmd/api.go")).toBe("go");
    expect(detectEditorLanguage("/srv/app/schema.sql")).toBe("sql");
    expect(detectEditorLanguage("/srv/app/config.json")).toBe("json");
    expect(detectEditorLanguage("/usr/local/bin/deploy", "#!/usr/bin/env bash\nset -e")).toBe("shell");
    expect(detectEditorLanguage("/usr/local/bin/job", "#!/usr/bin/env python3\nprint(1)")).toBe("python");
    expect(detectEditorLanguage("/var/log/app.log")).toBe("plain");
  });
});
