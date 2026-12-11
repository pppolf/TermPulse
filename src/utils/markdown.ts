/**
 * Lightweight, zero-dependency, XSS-safe Markdown renderer tailored for
 * release notes and changelogs inside TermPulse.
 *
 * Security model:
 * - Raw HTML in the input is always escaped and never passed through.
 * - Link URLs are restricted strictly to `http://` and `https://`.
 */

const ESCAPE_MAP: Record<string, string> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  '"': "&quot;",
  "'": "&#39;",
};

function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (ch) => ESCAPE_MAP[ch] ?? ch);
}

export function sanitizeMarkdownUrl(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed || /[\u0000-\u001f\s]/.test(trimmed)) {
    return null;
  }
  try {
    const parsed = new URL(trimmed);
    if (parsed.protocol === "https:" || parsed.protocol === "http:") {
      return parsed.href;
    }
    return null;
  } catch {
    return null;
  }
}

function isWordChar(ch: string | undefined): boolean {
  return Boolean(ch && /[A-Za-z0-9]/.test(ch));
}

function isWhitespace(ch: string | undefined): boolean {
  return Boolean(ch && /\s/.test(ch));
}

function findClosingDelimiter(
  src: string,
  start: number,
  delim: string,
  requireBoundary = false,
): number {
  const len = delim.length;
  let i = start;
  while (i <= src.length - len) {
    if (src[i] === "\\") {
      i += 2;
      continue;
    }
    if (src[i] === "`") {
      // Skip inline code spans when scanning for closing emphasis delimiters
      let ticks = 1;
      while (src[i + ticks] === "`") {
        ticks += 1;
      }
      const closeTicks = src.indexOf("`".repeat(ticks), i + ticks);
      if (closeTicks !== -1) {
        i = closeTicks + ticks;
        continue;
      }
    }
    if (src.startsWith(delim, i)) {
      const prev = src[i - 1];
      const next = src[i + len];
      const boundaryOk = !requireBoundary || !isWordChar(next);
      if (!isWhitespace(prev) && boundaryOk && i > start) {
        return i;
      }
    }
    i += 1;
  }
  return -1;
}

function parseLinkAt(
  src: string,
  start: number,
): { label: string; url: string; end: number } | null {
  if (src[start] !== "[") {
    return null;
  }
  // Find matching `]` respecting nested brackets and inline code spans
  let depth = 0;
  let i = start;
  let closeBracket = -1;
  while (i < src.length) {
    const ch = src[i];
    if (ch === "\\") {
      i += 2;
      continue;
    }
    if (ch === "`") {
      let ticks = 1;
      while (src[i + ticks] === "`") {
        ticks += 1;
      }
      const closeTicks = src.indexOf("`".repeat(ticks), i + ticks);
      if (closeTicks !== -1) {
        i = closeTicks + ticks;
        continue;
      }
    }
    if (ch === "[") {
      depth += 1;
    } else if (ch === "]") {
      depth -= 1;
      if (depth === 0) {
        closeBracket = i;
        break;
      }
    }
    i += 1;
  }
  if (closeBracket === -1 || src[closeBracket + 1] !== "(") {
    return null;
  }

  // Find matching `)` respecting balanced parentheses in URLs
  let parenDepth = 0;
  let j = closeBracket + 1;
  let closeParen = -1;
  while (j < src.length) {
    const ch = src[j];
    if (ch === "\\") {
      j += 2;
      continue;
    }
    if (ch === "(") {
      parenDepth += 1;
    } else if (ch === ")") {
      parenDepth -= 1;
      if (parenDepth === 0) {
        closeParen = j;
        break;
      }
    }
    j += 1;
  }
  if (closeParen === -1) {
    return null;
  }

  const label = src.slice(start + 1, closeBracket);
  const rawDest = src.slice(closeBracket + 2, closeParen).trim();
  // Strip optional angle brackets `<url>` and optional `"title"` suffix
  const destToken = rawDest.startsWith("<")
    ? rawDest.slice(1, rawDest.indexOf(">") > 0 ? rawDest.indexOf(">") : rawDest.length)
    : rawDest.split(/\s+/)[0] ?? "";

  return {
    label,
    url: destToken,
    end: closeParen + 1,
  };
}

function renderInline(src: string): string {
  let out = "";
  let i = 0;

  while (i < src.length) {
    const ch = src[i];

    // 1. Escaped ASCII punctuation
    if (ch === "\\" && i + 1 < src.length && /[\\`*_{}[\]()#+\-.!~>]/.test(src[i + 1])) {
      out += escapeHtml(src[i + 1]);
      i += 2;
      continue;
    }

    // 2. Inline code span (`...` or ``...``)
    if (ch === "`") {
      let ticks = 1;
      while (src[i + ticks] === "`") {
        ticks += 1;
      }
      const fence = "`".repeat(ticks);
      const close = src.indexOf(fence, i + ticks);
      if (close !== -1) {
        let code = src.slice(i + ticks, close);
        if (code.length >= 2 && code.startsWith(" ") && code.endsWith(" ") && code.trim().length > 0) {
          code = code.slice(1, -1);
        }
        out += `<code>${escapeHtml(code)}</code>`;
        i = close + ticks;
        continue;
      }
      out += fence;
      i += ticks;
      continue;
    }

    // 3. Markdown link `[label](url)`
    if (ch === "[") {
      const link = parseLinkAt(src, i);
      if (link) {
        const safeUrl = sanitizeMarkdownUrl(link.url);
        const labelHtml = renderInline(link.label);
        if (safeUrl) {
          out += `<a href="${escapeHtml(safeUrl)}" target="_blank" rel="noopener noreferrer">${labelHtml}</a>`;
        } else {
          out += labelHtml;
        }
        i = link.end;
        continue;
      }
    }

    // 4. Auto-link bare `https://` or `http://` URLs
    if (
      (src.startsWith("https://", i) || src.startsWith("http://", i)) &&
      !isWordChar(src[i - 1])
    ) {
      const match = src.slice(i).match(/^https?:\/\/[^\s<>"'`\u3000-\u303f\uff00-\uffef]+/);
      if (match) {
        let rawUrl = match[0];
        while (/[.,;:!?)]$/.test(rawUrl)) {
          if (rawUrl.endsWith(")")) {
            const opens = (rawUrl.match(/\(/g) ?? []).length;
            const closes = (rawUrl.match(/\)/g) ?? []).length;
            if (closes <= opens) {
              break;
            }
          }
          rawUrl = rawUrl.slice(0, -1);
        }
        const safeUrl = sanitizeMarkdownUrl(rawUrl);
        if (safeUrl) {
          out += `<a href="${escapeHtml(safeUrl)}" target="_blank" rel="noopener noreferrer">${escapeHtml(rawUrl)}</a>`;
          i += rawUrl.length;
          continue;
        }
      }
    }

    // 5. Bold + italic `***...***`
    if (src.startsWith("***", i) && !isWhitespace(src[i + 3])) {
      const close = findClosingDelimiter(src, i + 3, "***");
      if (close !== -1) {
        out += `<strong><em>${renderInline(src.slice(i + 3, close))}</em></strong>`;
        i = close + 3;
        continue;
      }
    }

    // 6. Bold `**...**`
    if (src.startsWith("**", i) && !isWhitespace(src[i + 2])) {
      const close = findClosingDelimiter(src, i + 2, "**");
      if (close !== -1) {
        out += `<strong>${renderInline(src.slice(i + 2, close))}</strong>`;
        i = close + 2;
        continue;
      }
    }

    // 7. Bold `__...__` (word-boundary guarded to avoid breaking snake_case)
    if (src.startsWith("__", i) && !isWordChar(src[i - 1]) && !isWhitespace(src[i + 2])) {
      const close = findClosingDelimiter(src, i + 2, "__", true);
      if (close !== -1) {
        out += `<strong>${renderInline(src.slice(i + 2, close))}</strong>`;
        i = close + 2;
        continue;
      }
    }

    // 8. Strikethrough `~~...~~`
    if (src.startsWith("~~", i) && !isWhitespace(src[i + 2])) {
      const close = findClosingDelimiter(src, i + 2, "~~");
      if (close !== -1) {
        out += `<del>${renderInline(src.slice(i + 2, close))}</del>`;
        i = close + 2;
        continue;
      }
    }

    // 9. Italic `*...*`
    if (ch === "*" && src[i + 1] !== "*" && !isWhitespace(src[i + 1])) {
      const close = findClosingDelimiter(src, i + 1, "*");
      if (close !== -1) {
        out += `<em>${renderInline(src.slice(i + 1, close))}</em>`;
        i = close + 1;
        continue;
      }
    }

    // 10. Italic `_..._` (word-boundary guarded)
    if (ch === "_" && src[i + 1] !== "_" && !isWordChar(src[i - 1]) && !isWhitespace(src[i + 1])) {
      const close = findClosingDelimiter(src, i + 1, "_", true);
      if (close !== -1) {
        out += `<em>${renderInline(src.slice(i + 1, close))}</em>`;
        i = close + 1;
        continue;
      }
    }

    out += escapeHtml(ch);
    i += 1;
  }

  return out;
}

function leadingIndent(line: string): number {
  let count = 0;
  for (let i = 0; i < line.length; i += 1) {
    if (line[i] === " ") {
      count += 1;
    } else if (line[i] === "\t") {
      count += 2;
    } else {
      break;
    }
  }
  return count;
}

function stripIndent(line: string, amount: number): string {
  let removed = 0;
  let idx = 0;
  while (idx < line.length && removed < amount) {
    if (line[idx] === " ") {
      removed += 1;
      idx += 1;
    } else if (line[idx] === "\t") {
      removed += 2;
      idx += 1;
    } else {
      break;
    }
  }
  return line.slice(idx);
}

interface ListMarkerMatch {
  type: "ul" | "ol";
  indent: number;
  contentIndent: number;
  content: string;
}

function matchListMarker(line: string): ListMarkerMatch | null {
  const ul = line.match(/^([ \t]*)([-*+])[ \t]+(.*)$/);
  if (ul) {
    const indent = leadingIndent(ul[1]);
    return {
      type: "ul",
      indent,
      contentIndent: indent + 2,
      content: ul[3],
    };
  }
  const ol = line.match(/^([ \t]*)(\d+)[.)][ \t]+(.*)$/);
  if (ol) {
    const indent = leadingIndent(ol[1]);
    return {
      type: "ol",
      indent,
      contentIndent: indent + ol[2].length + 2,
      content: ol[3],
    };
  }
  return null;
}

function isHorizontalRule(line: string): boolean {
  return /^[ \t]{0,3}(?:(-[ \t]*){3,}|(\*[ \t]*){3,}|(_[ \t]*){3,})$/.test(line);
}

function matchHeading(line: string): { level: number; text: string } | null {
  const m = line.match(/^[ \t]{0,3}(#{1,6})[ \t]+(.+?)(?:[ \t]+#+[ \t]*)?$/);
  if (!m) {
    return null;
  }
  return { level: m[1].length, text: m[2].trim() };
}

function matchFenceOpen(line: string): { marker: string; indent: number } | null {
  const m = line.match(/^([ \t]*)(`{3,}|~{3,})/);
  if (!m) {
    return null;
  }
  return { marker: m[2][0].repeat(m[2].length), indent: leadingIndent(m[1]) };
}

function isBlockStart(line: string): boolean {
  return Boolean(
    matchHeading(line) ||
      matchFenceOpen(line) ||
      isHorizontalRule(line) ||
      /^[ \t]{0,3}>/.test(line) ||
      matchListMarker(line),
  );
}

function renderBlocks(lines: string[]): string {
  const html: string[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Blank line or standalone HTML comment
    if (!line.trim() || /^[ \t]*<!--.*-->[ \t]*$/.test(line)) {
      i += 1;
      continue;
    }

    // Fenced code block (``` or ~~~)
    const fence = matchFenceOpen(line);
    if (fence) {
      const codeLines: string[] = [];
      i += 1;
      const closeRe = new RegExp(`^[ \\t]*${fence.marker[0]}{${fence.marker.length},}[ \\t]*$`);
      while (i < lines.length && !closeRe.test(lines[i])) {
        codeLines.push(stripIndent(lines[i], fence.indent));
        i += 1;
      }
      if (i < lines.length) {
        i += 1; // consume closing fence
      }
      html.push(`<pre class="md-code"><code>${escapeHtml(codeLines.join("\n"))}</code></pre>`);
      continue;
    }

    // Heading (# .. ###### -> mapped cleanly to h2..h4 inside dialogs)
    const heading = matchHeading(line);
    if (heading) {
      const tagLevel = Math.min(4, Math.max(2, heading.level + 1));
      html.push(`<h${tagLevel} class="md-h${heading.level}">${renderInline(heading.text)}</h${tagLevel}>`);
      i += 1;
      continue;
    }

    // Horizontal rule
    if (isHorizontalRule(line)) {
      html.push("<hr />");
      i += 1;
      continue;
    }

    // Blockquote (`> ...`)
    if (/^[ \t]{0,3}>/.test(line)) {
      const quoteLines: string[] = [];
      while (i < lines.length) {
        const cur = lines[i];
        if (/^[ \t]{0,3}>/.test(cur)) {
          quoteLines.push(cur.replace(/^[ \t]{0,3}>[ \t]?/, ""));
          i += 1;
        } else if (!cur.trim() && i + 1 < lines.length && /^[ \t]{0,3}>/.test(lines[i + 1])) {
          quoteLines.push("");
          i += 1;
        } else {
          break;
        }
      }
      html.push(`<blockquote>${renderBlocks(quoteLines)}</blockquote>`);
      continue;
    }

    // Ordered / unordered list (supports nested sublists, fenced code, and blockquotes)
    const listStart = matchListMarker(line);
    if (listStart) {
      const listType = listStart.type;
      const baseIndent = listStart.indent;
      const itemsHtml: string[] = [];

      while (i < lines.length) {
        const marker = matchListMarker(lines[i]);
        if (!marker || marker.type !== listType || marker.indent !== baseIndent) {
          break;
        }

        const itemLines: string[] = [marker.content];
        const contentIndent = marker.contentIndent;
        i += 1;

        while (i < lines.length) {
          const next = lines[i];
          if (!next.trim()) {
            // Keep blank line inside item only if followed by a more-indented continuation
            let look = i + 1;
            while (look < lines.length && !lines[look].trim()) {
              look += 1;
            }
            if (look < lines.length && leadingIndent(lines[look]) > baseIndent) {
              itemLines.push("");
              i += 1;
              continue;
            }
            break;
          }

          const nextIndent = leadingIndent(next);
          if (nextIndent > baseIndent) {
            itemLines.push(stripIndent(next, Math.min(nextIndent, contentIndent)));
            i += 1;
            continue;
          }

          // Stop on sibling item or lower-indent block
          break;
        }

        const hasNestedBlock =
          itemLines.length > 1 &&
          itemLines.slice(1).some((l) => !l.trim() || isBlockStart(l));

        if (hasNestedBlock) {
          itemsHtml.push(`<li>${renderBlocks(itemLines)}</li>`);
        } else {
          itemsHtml.push(
            `<li>${itemLines.map((l) => renderInline(l.trim())).join("<br />")}</li>`,
          );
        }
      }

      html.push(`<${listType}>${itemsHtml.join("")}</${listType}>`);
      continue;
    }

    // Paragraph
    const paraLines: string[] = [];
    while (i < lines.length && lines[i].trim() && !isBlockStart(lines[i])) {
      paraLines.push(lines[i].trim());
      i += 1;
    }
    if (paraLines.length > 0) {
      html.push(`<p>${paraLines.map((l) => renderInline(l)).join("<br />")}</p>`);
    }
  }

  return html.join("");
}

/**
 * Selects the matching language section from bilingual release notes generated
 * by `scripts/extract-release-notes.mjs` (`## 简体中文` + `---` + `## English`
 * or `<!-- lang:zh-CN -->` / `<!-- lang:en -->`).
 *
 * Returns the original text untouched for single-language release notes.
 */
export function resolveLocalizedReleaseNotes(
  markdown: string,
  locale: "en" | "zh-CN",
): string {
  const normalized = markdown.replace(/\r\n?/g, "\n").trim();
  if (!normalized) {
    return "";
  }

  const lines = normalized.split("\n");
  const sections: Partial<Record<"zh-CN" | "en", string[]>> = {};
  let currentLang: "zh-CN" | "en" | null = null;
  let activeFence: RegExp | null = null;

  for (const line of lines) {
    if (activeFence) {
      if (activeFence.test(line)) {
        activeFence = null;
      }
      if (currentLang) {
        sections[currentLang]?.push(line);
      }
      continue;
    }

    const fence = matchFenceOpen(line);
    if (fence) {
      activeFence = new RegExp(
        `^[ \\t]*${fence.marker[0]}{${fence.marker.length},}[ \\t]*$`,
      );
      if (currentLang) {
        sections[currentLang]?.push(line);
      }
      continue;
    }

    const trimmed = line.trim();
    if (
      /^#{1,3}\s+(?:简体中文|中文|Chinese(?:\s*\(Simplified\))?)\s*$/i.test(trimmed) ||
      /^<!--\s*lang:\s*(?:zh|zh-CN)\s*-->$/i.test(trimmed)
    ) {
      currentLang = "zh-CN";
      sections["zh-CN"] = sections["zh-CN"] ?? [];
      continue;
    }
    if (
      /^#{1,3}\s+(?:English|英文)\s*$/i.test(trimmed) ||
      /^<!--\s*lang:\s*en\s*-->$/i.test(trimmed)
    ) {
      currentLang = "en";
      sections.en = sections.en ?? [];
      continue;
    }

    if (currentLang) {
      sections[currentLang]?.push(line);
    }
  }

  const cleanSection = (rawLines: string[] | undefined): string => {
    if (!rawLines) {
      return "";
    }
    const copy = [...rawLines];
    while (copy.length > 0 && (!copy[0].trim() || isHorizontalRule(copy[0]))) {
      copy.shift();
    }
    while (
      copy.length > 0 &&
      (!copy[copy.length - 1].trim() || isHorizontalRule(copy[copy.length - 1]))
    ) {
      copy.pop();
    }
    return copy.join("\n").trim();
  };

  const zhBody = cleanSection(sections["zh-CN"]);
  const enBody = cleanSection(sections.en);

  // Only split when both Chinese and English sections are genuinely present
  if (!zhBody || !enBody) {
    return normalized;
  }

  return locale === "zh-CN" ? zhBody : enBody;
}

/**
 * Renders Markdown text into sanitized, CSP-friendly HTML suitable for `v-html`.
 */
export function renderMarkdownToSafeHtml(markdown: string): string {
  const normalized = markdown.replace(/\r\n?/g, "\n").trim();
  if (!normalized) {
    return "";
  }
  return renderBlocks(normalized.split("\n"));
}
