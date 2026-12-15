import type { PluginDefinition } from '../../sdk';
import { manifest } from './manifest';
import { WhiteboardEditor } from './WhiteboardEditor';

export const pluginWhiteboard: PluginDefinition = {
  manifest,
  register(host) {
    host.registerItemType({
      type: 'board',
      label: 'Whiteboard',
      icon: '🎨',
      defaultTitle: 'Untitled Board',
      defaultContent: {
        elements: [],
        appState: { viewBackgroundColor: '#0f1115', gridSize: null },
      },
      Editor: WhiteboardEditor,
    });

    host.registerCommand({
      id: 'whiteboard.create',
      label: 'New Whiteboard',
      group: 'Whiteboard',
      run: async ({ host: h }) => {
        const created = await h.items.create({
          type: 'board',
          title: 'Untitled Board',
          content: {
            elements: [],
            appState: { viewBackgroundColor: '#0f1115', gridSize: null },
          },
        });
        h.ui.openItem(created.id);
      },
    });
  },
};
