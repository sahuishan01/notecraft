import type { Item, PluginDefinition, SearchResult } from '../../sdk';
import { manifest } from './manifest';

function extractItemTags(item: Item): string[] {
  const tags: string[] = [];
  for (const field of [item.properties?.tags, item.properties?.inline_tags]) {
    if (Array.isArray(field)) {
      for (const raw of field) {
        const clean = String(raw).trim().replace(/^#+/, '').toLowerCase();
        if (clean) tags.push(clean);
      }
    }
  }
  return tags;
}

export const pluginSearch: PluginDefinition = {
  manifest,
  register(host) {
    host.registerSearchProvider({
      id: 'fts5-items',
      async search(query, h) {
        const trimmed = query.trim();
        const tagTerm = trimmed.replace(/^#+/, '').toLowerCase();
        const [ftsItems, allItems] = await Promise.all([
          trimmed.startsWith('#') ? Promise.resolve([] as Item[]) : h.items.list({ q: trimmed }),
          tagTerm ? h.items.list() : Promise.resolve([] as Item[]),
        ]);

        const byId = new Map<string, Item>();
        for (const it of ftsItems) byId.set(it.id, it);
        if (tagTerm) {
          for (const it of allItems) {
            if (it.type === 'record') continue;
            if (extractItemTags(it).some((t) => t === tagTerm || t.includes(tagTerm))) {
              byId.set(it.id, it);
            }
          }
        }

        const results: SearchResult[] = [];
        for (const item of byId.values()) {
          const tags = extractItemTags(item);
          const tagSuffix = tags.length > 0 ? ` · #${tags.slice(0, 2).join(' #')}` : '';
          results.push({
            id: item.id,
            title: item.title || 'Untitled',
            subtitle: `${item.type.toUpperCase()}${tagSuffix}`,
            onSelect: () => {
              const targetId = item.type === 'record' && item.parent_id ? item.parent_id : item.id;
              h.ui.openItem(targetId);
            },
          });
        }
        return results;
      },
    });
  },
};
