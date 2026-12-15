import type { PluginDefinition } from '../../sdk';
import { DatabaseView } from './DatabaseView';
import { manifest } from './manifest';
import { DEFAULT_DATABASE_SCHEMA } from './types';

export const pluginDatabase: PluginDefinition = {
  manifest,
  register(host) {
    host.registerItemType({
      type: 'database',
      label: 'Database',
      icon: 'database',
      defaultTitle: 'Untitled Database',
      defaultContent: { schema: DEFAULT_DATABASE_SCHEMA },
      Editor: DatabaseView,
    });

    host.registerCommand({
      id: 'database.create',
      label: 'New Database',
      group: 'Database',
      run: async ({ host: h }) => {
        const created = await h.items.create({
          type: 'database',
          title: 'Untitled Database',
          content: { schema: DEFAULT_DATABASE_SCHEMA },
        });
        h.ui.openItem(created.id);
      },
    });
  },
};
