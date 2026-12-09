import { t } from "@/i18n";
import type { CompletionCandidate } from "./draft";

export interface MergedCandidate extends CompletionCandidate {
  sourceTag: "规则" | "历史" | "收藏" | "路径";
  replaceWholeDraft?: boolean;
  historyId?: string;
}

export interface HistoryCandidateDto {
  id: string;
  command: string;
  title: string | null;
  source: "history" | "snippet";
  sameHost: boolean;
  useCount: number;
  score: number;
}

/**
 * Finds the first `{{placeholder}}` token in a snippet draft so the command bar can
 * immediately highlight it for quick user replacement.
 */
export function findNextPlaceholder(
  draft: string,
): { start: number; end: number; name: string } | null {
  const match = /\{\{([^}]+)\}\}/.exec(draft);
  if (!match || match.index === undefined) {
    return null;
  }
  return {
    start: match.index,
    end: match.index + match[0].length,
    name: match[1].trim(),
  };
}

/**
 * Merges multi-source candidates cleanly (rules, history/snippets, remote SFTP paths),
 * deduplicating values while preserving deterministic group ordering.
 */
export function mergeCandidates(
  ruleCandidates: CompletionCandidate[],
  historyCandidates: HistoryCandidateDto[],
  remotePathCandidates: CompletionCandidate[],
  draft: string,
): MergedCandidate[] {
  const merged: MergedCandidate[] = [];
  const seenKey = new Set<string>();

  const pushUnique = (item: MergedCandidate) => {
    const key = `${item.replaceWholeDraft ? "W" : "T"}:${item.value}`;
    if (seenKey.has(key)) {
      return;
    }
    seenKey.add(key);
    merged.push(item);
  };

  // 1. Remote SFTP paths take top priority when user is actively typing an absolute path
  for (const p of remotePathCandidates) {
    pushUnique({ ...p, sourceTag: "路径" });
  }

  // 2. Local rule matches for active token
  for (const r of ruleCandidates) {
    pushUnique({ ...r, sourceTag: "规则" });
  }

  // 3. History & Snippets (replace whole draft when selected)
  const trimmedDraft = draft.trim();
  for (const h of historyCandidates) {
    if (h.command === trimmedDraft) {
      continue;
    }
    pushUnique({
      value: h.command,
      label: h.title ? `${h.title} · ${h.command}` : h.command,
      kind: "command",
      description:
        h.source === "snippet"
          ? t("completion.desc.snippet")
          : h.sameHost
            ? t("completion.desc.hostHistory", { count: h.useCount })
            : t("completion.desc.history", { count: h.useCount }),
      sourceTag: h.source === "snippet" ? "收藏" : "历史",
      replaceWholeDraft: true,
      historyId: h.source === "history" ? h.id : undefined,
    });
  }

  return merged.slice(0, 14);
}
