import type { PluginDefinition } from '../../sdk';
import { manifest } from './manifest';

export const pluginSearch: PluginDefinition = {
  manifest,
  register(host) {
    host.registerSearchProvider({
      id: 'fts5-items',
      async search(query, h) {
        const items = await h.items.list({ q: query });
        return items.map((item) => ({
          id: item.id,
          title: item.title || 'Untitled',
          subtitle: item.type.toUpperCase(),
          onSelect: () => {
            const targetId = item.type === 'record' && item.parent_id ? item.parent_id : item.id;
            h.ui.openItem(targetId);
          },
        }));
      },
    });
  },
};
