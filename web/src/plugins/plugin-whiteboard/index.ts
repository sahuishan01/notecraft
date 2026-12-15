import type { PluginDefinition } from '../../sdk';
import { manifest } from './manifest';
import { LazyWhiteboardEditor } from './LazyWhiteboardEditor';

export const pluginWhiteboard: PluginDefinition = {
  manifest,
  register(host) {
    host.registerItemType({
      type: 'board',
      label: 'Whiteboard',
      icon: 'board',
      defaultTitle: 'Untitled Board',
      defaultContent: {
        elements: [],
        appState: { viewBackgroundColor: '#1d211f', gridSize: null },
      },
      Editor: LazyWhiteboardEditor,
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
            appState: { viewBackgroundColor: '#1d211f', gridSize: null },
          },
        });
        h.ui.openItem(created.id);
      },
    });
  },
};
