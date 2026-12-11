import { describe, expect, it } from "vitest";
import {
  renderMarkdownToSafeHtml,
  resolveLocalizedReleaseNotes,
  sanitizeMarkdownUrl,
} from "./markdown";

describe("safe markdown renderer", () => {
  it("renders TermPulse release notes with headings, nested lists, code blocks, quotes, and links", () => {
    const sample = `## TermPulse v1.3.1

跨平台开源 SSH 终端、实时服务器监控。

### 安装包说明
- **Windows (x64)**: 下载 \`*_x64-setup.exe\`（推荐）或 \`*.msi\`
- **若手机上已安装 \`v1.2.1\` 或更早版本**：
  1. 打开「导入/导出」→ 导出**加密配置包**（牢记口令）；
  2. 下载 \`TermPulse_1.3.1_android_arm64.apk\` 到手机本地；
  3. 卸载旧版后安装新版。

### macOS 首次启动教程
首次打开若提示 **“APP 已被修改 / 已损坏，无法打开”** 或 **“无法验证开发者”**，按以下步骤操作：
1. 拖入「应用程序（\`/Applications\`）」；
2. 运行以下命令：
   \`\`\`bash
   xattr -cr /Applications/TermPulse.app
   \`\`\`
   > 若提示 \`Permission denied\` 请改用 \`sudo xattr -cr /Applications/TermPulse.app\`。

> 完整变更记录请查看 [CHANGELOG.md](https://github.com/pppolf/TermPulse/blob/main/CHANGELOG.md)。`;

    const html = renderMarkdownToSafeHtml(sample);

    expect(html).toContain('<h3 class="md-h2">TermPulse v1.3.1</h3>');
    expect(html).toContain('<h4 class="md-h3">安装包说明</h4>');
    expect(html).toContain("<strong>Windows (x64)</strong>");
    // Asterisks & underscores inside backticks must stay untouched
    expect(html).toContain("<code>*_x64-setup.exe</code>");
    expect(html).toContain("<code>TermPulse_1.3.1_android_arm64.apk</code>");
    // Bold wrapping CJK curly quotes and adjacent CJK characters
    expect(html).toContain("<strong>“APP 已被修改 / 已损坏，无法打开”</strong>");
    expect(html).toContain("<strong>加密配置包</strong>");
    // Nested ordered list inside unordered list item
    expect(html).toContain("<ul><li>");
    expect(html).toContain("<ol><li>");
    // Indented fenced code block and blockquote inside ordered list item
    expect(html).toContain(
      '<pre class="md-code"><code>xattr -cr /Applications/TermPulse.app</code></pre>',
    );
    expect(html).toContain("<blockquote><p>若提示 <code>Permission denied</code>");
    // Safe external link
    expect(html).toContain(
      '<a href="https://github.com/pppolf/TermPulse/blob/main/CHANGELOG.md" target="_blank" rel="noopener noreferrer">CHANGELOG.md</a>',
    );
  });

  it("escapes raw HTML and blocks unsafe link protocols (XSS protection)", () => {
    const hostile = [
      `<script>alert("xss")</script>`,
      `<img src=x onerror=alert(1)>`,
      `[click me](javascript:alert(1))`,
      `[data link](data:text/html,<script>alert(1)</script>)`,
      `[safe](https://example.com/path?a=1&b=2)`,
    ].join("\n\n");

    const html = renderMarkdownToSafeHtml(hostile);

    expect(html).not.toContain("<script>");
    expect(html).not.toContain("<img");
    expect(html).not.toContain("javascript:");
    expect(html).not.toContain("data:text/html");
    expect(html).toContain("&lt;script&gt;alert(&quot;xss&quot;)&lt;/script&gt;");
    expect(html).toContain("<p>click me</p>");
    expect(html).toContain(
      '<a href="https://example.com/path?a=1&amp;b=2" target="_blank" rel="noopener noreferrer">safe</a>',
    );
  });

  it("preserves snake_case identifiers while still supporting emphasis and bare URLs", () => {
    const html = renderMarkdownToSafeHtml(
      "File foo_bar_baz.txt with *italic*, _emph_, ~~old~~ and https://yanghyy.com/termpulse/.",
    );

    expect(html).toContain("foo_bar_baz.txt");
    expect(html).toContain("<em>italic</em>");
    expect(html).toContain("<em>emph</em>");
    expect(html).toContain("<del>old</del>");
    expect(html).toContain(
      '<a href="https://yanghyy.com/termpulse/" target="_blank" rel="noopener noreferrer">https://yanghyy.com/termpulse/</a>.',
    );
  });

  it("validates URL protocols strictly", () => {
    expect(sanitizeMarkdownUrl("https://github.com/pppolf/TermPulse")).toBe(
      "https://github.com/pppolf/TermPulse",
    );
    expect(sanitizeMarkdownUrl("http://localhost:1420")).toBe("http://localhost:1420/");
    expect(sanitizeMarkdownUrl("javascript:alert(1)")).toBeNull();
    expect(sanitizeMarkdownUrl("file:///etc/passwd")).toBeNull();
    expect(sanitizeMarkdownUrl("")).toBeNull();
  });

  it("selects localized Chinese or English section from bilingual release notes", () => {
    const bilingual = `## 简体中文

新增实时 GPU 显卡监控。

### 更新亮点
- 支持 NVIDIA 与 AMD

---

## English

Added live GPU monitoring.

### Highlights
- Supports NVIDIA and AMD`;

    const zh = resolveLocalizedReleaseNotes(bilingual, "zh-CN");
    expect(zh).toContain("新增实时 GPU 显卡监控。");
    expect(zh).toContain("- 支持 NVIDIA 与 AMD");
    expect(zh).not.toContain("Added live GPU monitoring");
    expect(zh).not.toContain("## 简体中文");
    expect(zh).not.toMatch(/---$/);

    const en = resolveLocalizedReleaseNotes(bilingual, "en");
    expect(en).toContain("Added live GPU monitoring.");
    expect(en).toContain("- Supports NVIDIA and AMD");
    expect(en).not.toContain("新增实时 GPU 显卡监控");
    expect(en).not.toContain("## English");
  });

  it("leaves single-language release notes intact and ignores headings inside code fences", () => {
    const single = `### Highlights
- Only English notes here
\`\`\`markdown
## 简体中文
demo
## English
demo
\`\`\``;
    expect(resolveLocalizedReleaseNotes(single, "zh-CN")).toBe(single);
    expect(resolveLocalizedReleaseNotes(single, "en")).toBe(single);
  });
});
