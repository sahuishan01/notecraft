import type { Item } from '../../sdk';

const WIKILINK_RE = /\[\[([^\[\]]+?)\]\]/g;

export function extractWikilinkTitles(text: string): string[] {
  const seen = new Set<string>();
  const titles: string[] = [];

  for (const match of text.matchAll(WIKILINK_RE)) {
    const raw = match[1]?.trim();
    if (!raw) continue;
    const target = raw.split('|')[0]?.trim() ?? '';
    if (!target || seen.has(target.toLowerCase())) continue;
    seen.add(target.toLowerCase());
    titles.push(target);
  }

  return titles;
}

export function resolveWikilinkIds(titles: string[], allItems: Item[]): string[] {
  const byLowerTitle = new Map<string, string>();
  for (const item of allItems) {
    const key = item.title.trim().toLowerCase();
    if (key && !byLowerTitle.has(key)) {
      byLowerTitle.set(key, item.id);
    }
  }

  const ids: string[] = [];
  for (const t of titles) {
    const id = byLowerTitle.get(t.toLowerCase());
    if (id) ids.push(id);
  }
  return ids;
}
