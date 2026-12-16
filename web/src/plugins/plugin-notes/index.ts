import type { PluginDefinition } from '../../sdk';
import { manifest } from './manifest';
import { NoteEditor } from './NoteEditor';
import { OutlinePanel } from './OutlinePanel';

export const pluginNotes: PluginDefinition = {
  manifest,
  register(host) {
    host.registerItemType({
      type: 'note',
      label: 'Note',
      icon: 'note',
      defaultTitle: 'Untitled Note',
      defaultContent: {
        type: 'doc',
        content: [{ type: 'paragraph' }],
      },
      Editor: NoteEditor,
    });

    host.registerPanel({
      id: 'outline',
      title: 'Outline',
      position: 'right',
      Component: OutlinePanel,
    });

    host.registerCommand({
      id: 'notes.create',
      label: 'New Note',
      group: 'Notes',
      run: async ({ host: h }) => {
        const created = await h.items.create({
          type: 'note',
          title: 'Untitled Note',
          content: { type: 'doc', content: [{ type: 'paragraph' }] },
        });
        h.ui.openItem(created.id);
      },
    });
  },
};
