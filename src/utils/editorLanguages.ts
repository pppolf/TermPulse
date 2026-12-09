import type { Extension } from "@codemirror/state";
import { t } from "@/i18n";

export type EditorLanguageId =
  | "plain"
  | "shell"
  | "json"
  | "yaml"
  | "toml"
  | "ini"
  | "nginx"
  | "dockerfile"
  | "javascript"
  | "typescript"
  | "python"
  | "rust"
  | "go"
  | "sql"
  | "html"
  | "css"
  | "xml"
  | "markdown"
  | "diff";

export interface EditorLanguageOption {
  id: EditorLanguageId;
  label: string;
}

export const EDITOR_LANGUAGE_OPTIONS: EditorLanguageOption[] = [
  { id: "plain", label: "Plain Text" },
  { id: "shell", label: "Shell / Bash" },
  { id: "nginx", label: "Nginx" },
  { id: "dockerfile", label: "Dockerfile" },
  { id: "yaml", label: "YAML" },
  { id: "json", label: "JSON" },
  { id: "toml", label: "TOML" },
  { id: "ini", label: "INI / Conf / .env" },
  { id: "javascript", label: "JavaScript" },
  { id: "typescript", label: "TypeScript" },
  { id: "python", label: "Python" },
  { id: "rust", label: "Rust" },
  { id: "go", label: "Go" },
  { id: "sql", label: "SQL" },
  { id: "html", label: "HTML / Vue" },
  { id: "css", label: "CSS / SCSS" },
  { id: "xml", label: "XML" },
  { id: "markdown", label: "Markdown" },
  { id: "diff", label: "Diff / Patch" },
];

export function getEditorLanguageLabel(opt: EditorLanguageOption): string {
  if (opt.id === "plain") {
    return t("editor.lang.plain");
  }
  return opt.label;
}

export function detectEditorLanguage(
  remotePath: string,
  contentPreview?: string,
): EditorLanguageId {
  const normalized = remotePath.replace(/\\/g, "/");
  const lowerPath = normalized.toLowerCase();
  const baseName = normalized.split("/").pop() ?? "";
  const lowerName = baseName.toLowerCase();

  // Exact filenames and well-known server configs first
  if (
    lowerName === "dockerfile" ||
    lowerName === "containerfile" ||
    lowerName.startsWith("dockerfile.") ||
    lowerName.endsWith(".dockerfile")
  ) {
    return "dockerfile";
  }

  if (
    lowerName === "nginx.conf" ||
    lowerName.endsWith(".nginx") ||
    (lowerPath.includes("/nginx/") && lowerName.endsWith(".conf"))
  ) {
    return "nginx";
  }

  if (
    lowerName === ".bashrc" ||
    lowerName === ".zshrc" ||
    lowerName === ".profile" ||
    lowerName === ".bash_profile" ||
    lowerName === ".bash_aliases" ||
    lowerName === "makefile"
  ) {
    return "shell";
  }

  if (
    lowerName === ".env" ||
    lowerName.startsWith(".env.") ||
    lowerName === "sshd_config" ||
    lowerName === "ssh_config" ||
    lowerName === "hosts" ||
    lowerName === ".gitconfig" ||
    lowerName === ".npmrc"
  ) {
    return "ini";
  }

  if (lowerName === "cargo.lock") {
    return "toml";
  }

  // Extension-based matching
  const dotIdx = lowerName.lastIndexOf(".");
  const ext = dotIdx > 0 ? lowerName.slice(dotIdx + 1) : "";

  switch (ext) {
    case "sh":
    case "bash":
    case "zsh":
    case "fish":
    case "ksh":
      return "shell";
    case "json":
    case "jsonc":
    case "jsonl":
      return "json";
    case "yml":
    case "yaml":
      return "yaml";
    case "toml":
      return "toml";
    case "ini":
    case "cfg":
    case "conf":
    case "cnf":
    case "properties":
    case "env":
    case "service":
    case "socket":
    case "timer":
    case "target":
    case "mount":
    case "unit":
      return "ini";
    case "js":
    case "mjs":
    case "cjs":
    case "jsx":
      return "javascript";
    case "ts":
    case "mts":
    case "cts":
    case "tsx":
      return "typescript";
    case "py":
    case "pyi":
    case "pyw":
      return "python";
    case "rs":
      return "rust";
    case "go":
      return "go";
    case "sql":
      return "sql";
    case "html":
    case "htm":
    case "vue":
    case "svelte":
      return "html";
    case "css":
    case "scss":
    case "less":
      return "css";
    case "xml":
    case "svg":
    case "plist":
    case "xsd":
    case "xsl":
      return "xml";
    case "md":
    case "markdown":
    case "mdx":
      return "markdown";
    case "diff":
    case "patch":
      return "diff";
  }

  // Fallback shebang detection for extensionless scripts
  if (contentPreview && contentPreview.startsWith("#!")) {
    const firstLine = contentPreview.split(/\r?\n/, 1)[0].toLowerCase();
    if (
      firstLine.includes("bash") ||
      firstLine.includes("/sh") ||
      firstLine.includes(" sh") ||
      firstLine.includes("zsh")
    ) {
      return "shell";
    }
    if (firstLine.includes("python")) {
      return "python";
    }
    if (firstLine.includes("node") || firstLine.includes("deno") || firstLine.includes("bun")) {
      return "javascript";
    }
  }

  return "plain";
}

export async function loadLanguageExtension(id: EditorLanguageId): Promise<Extension> {
  switch (id) {
    case "plain":
      return [];
    case "json": {
      const { json } = await import("@codemirror/lang-json");
      return json();
    }
    case "yaml": {
      const { yaml } = await import("@codemirror/lang-yaml");
      return yaml();
    }
    case "javascript": {
      const { javascript } = await import("@codemirror/lang-javascript");
      return javascript({ jsx: true });
    }
    case "typescript": {
      const { javascript } = await import("@codemirror/lang-javascript");
      return javascript({ jsx: true, typescript: true });
    }
    case "python": {
      const { python } = await import("@codemirror/lang-python");
      return python();
    }
    case "rust": {
      const { rust } = await import("@codemirror/lang-rust");
      return rust();
    }
    case "go": {
      const { go } = await import("@codemirror/lang-go");
      return go();
    }
    case "sql": {
      const { sql } = await import("@codemirror/lang-sql");
      return sql();
    }
    case "html": {
      const { html } = await import("@codemirror/lang-html");
      return html();
    }
    case "css": {
      const { css } = await import("@codemirror/lang-css");
      return css();
    }
    case "xml": {
      const { xml } = await import("@codemirror/lang-xml");
      return xml();
    }
    case "markdown": {
      const { markdown } = await import("@codemirror/lang-markdown");
      return markdown();
    }
    case "shell": {
      const [{ StreamLanguage }, { shell }] = await Promise.all([
        import("@codemirror/language"),
        import("@codemirror/legacy-modes/mode/shell"),
      ]);
      return StreamLanguage.define(shell);
    }
    case "dockerfile": {
      const [{ StreamLanguage }, { dockerFile }] = await Promise.all([
        import("@codemirror/language"),
        import("@codemirror/legacy-modes/mode/dockerfile"),
      ]);
      return StreamLanguage.define(dockerFile);
    }
    case "nginx": {
      const [{ StreamLanguage }, { nginx }] = await Promise.all([
        import("@codemirror/language"),
        import("@codemirror/legacy-modes/mode/nginx"),
      ]);
      return StreamLanguage.define(nginx);
    }
    case "toml": {
      const [{ StreamLanguage }, { toml }] = await Promise.all([
        import("@codemirror/language"),
        import("@codemirror/legacy-modes/mode/toml"),
      ]);
      return StreamLanguage.define(toml);
    }
    case "ini": {
      const [{ StreamLanguage }, { properties }] = await Promise.all([
        import("@codemirror/language"),
        import("@codemirror/legacy-modes/mode/properties"),
      ]);
      return StreamLanguage.define(properties);
    }
    case "diff": {
      const [{ StreamLanguage }, { diff }] = await Promise.all([
        import("@codemirror/language"),
        import("@codemirror/legacy-modes/mode/diff"),
      ]);
      return StreamLanguage.define(diff);
    }
  }
}
