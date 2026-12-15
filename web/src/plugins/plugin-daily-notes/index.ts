import type { PluginDefinition } from '../../sdk';
import { DailyNotesPanel, openOrCreateDailyNote, todayISO } from './DailyNotesPanel';
import { manifest } from './manifest';

export const pluginDailyNotes: PluginDefinition = {
  manifest,
  register(host) {
    host.registerPanel({
      id: 'daily-notes',
      title: 'Daily Notes',
      position: 'left',
      Component: DailyNotesPanel,
    });

    host.registerCommand({
      id: 'daily-notes.today',
      label: "Open Today's Daily Note",
      shortcut: 'Ctrl+Alt+D',
      group: 'Daily',
      run: async ({ host: h }) => {
        await openOrCreateDailyNote(h, todayISO());
      },
    });
  },
};
