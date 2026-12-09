import { t } from "@/i18n";

export type PaletteCategory = "session" | "host" | "snippet" | "action";

export interface PaletteItem {
  id: string;
  category: PaletteCategory;
  title: string;
  subtitle?: string;
  keywords?: string[];
  badge?: string;
  shortcut?: string;
  run: () => void;
}

const CATEGORY_ORDER: Record<PaletteCategory, number> = {
  session: 0,
  host: 1,
  snippet: 2,
  action: 3,
};

export const PALETTE_CATEGORY_LABELS: Record<PaletteCategory, string> = {
  session: "Active Sessions",
  host: "Saved Hosts",
  snippet: "Saved Snippets",
  action: "Workspace Actions",
};

export function getPaletteCategoryLabel(category: PaletteCategory): string {
  switch (category) {
    case "session":
      return t("palette.category.session");
    case "host":
      return t("palette.category.host");
    case "snippet":
      return t("palette.category.snippet");
    case "action":
      return t("palette.category.action");
  }
}

function fuzzySubsequenceScore(text: string, query: string): number {
  let ti = 0;
  let qi = 0;
  let consecutive = 0;
  let bestRun = 0;
  while (ti < text.length && qi < query.length) {
    if (text[ti] === query[qi]) {
      qi += 1;
      consecutive += 1;
      if (consecutive > bestRun) {
        bestRun = consecutive;
      }
    } else {
      consecutive = 0;
    }
    ti += 1;
  }
  if (qi < query.length) {
    return 0;
  }
  return 10 + bestRun * 4 - Math.min(9, Math.floor((text.length - query.length) / 6));
}

function scoreField(raw: string | undefined, query: string, weight: number): number {
  if (!raw) {
    return 0;
  }
  const text = raw.toLowerCase();
  if (text === query) {
    return 120 * weight;
  }
  if (text.startsWith(query)) {
    return 90 * weight;
  }
  const idx = text.indexOf(query);
  if (idx !== -1) {
    // Word-boundary match ranks higher than mid-word match
    const boundaryBonus = idx === 0 || /[\s\-_.:/@]/.test(text[idx - 1]) ? 15 : 0;
    return (60 + boundaryBonus) * weight;
  }
  const fuzzy = fuzzySubsequenceScore(text, query);
  return fuzzy > 0 ? fuzzy * weight : 0;
}

/**
 * Filters and ranks Command Palette items across active sessions, saved hosts,
 * command snippets, and workspace actions using multi-term substring & fuzzy scoring.
 */
export function filterPaletteItems(
  items: readonly PaletteItem[],
  rawQuery: string,
  limit = 40,
): PaletteItem[] {
  const query = rawQuery.trim().toLowerCase();
  if (!query) {
    return [...items]
      .sort((a, b) => CATEGORY_ORDER[a.category] - CATEGORY_ORDER[b.category])
      .slice(0, limit);
  }

  const terms = query.split(/\s+/).filter(Boolean);
  const scored: Array<{ item: PaletteItem; score: number; index: number }> = [];

  for (let i = 0; i < items.length; i += 1) {
    const item = items[i];
    let total = 0;
    let allMatched = true;

    for (const term of terms) {
      let best = Math.max(
        scoreField(item.title, term, 2),
        scoreField(item.subtitle, term, 1.25),
        scoreField(item.badge, term, 1),
      );
      if (item.keywords) {
        for (const kw of item.keywords) {
          const s = scoreField(kw, term, 1.1);
          if (s > best) {
            best = s;
          }
        }
      }
      if (best <= 0) {
        allMatched = false;
        break;
      }
      total += best;
    }

    if (allMatched) {
      scored.push({ item, score: total, index: i });
    }
  }

  scored.sort(
    (a, b) =>
      b.score - a.score ||
      CATEGORY_ORDER[a.item.category] - CATEGORY_ORDER[b.item.category] ||
      a.index - b.index,
  );
  return scored.slice(0, limit).map((s) => s.item);
}
