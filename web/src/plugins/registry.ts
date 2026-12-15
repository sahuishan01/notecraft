import type { PluginDefinition } from '../sdk';
import { pluginNotes } from './plugin-notes';
import { pluginWhiteboard } from './plugin-whiteboard';
import { pluginDatabase } from './plugin-database';
import { pluginBacklinks } from './plugin-backlinks';
import { pluginDailyNotes } from './plugin-daily-notes';
import { pluginSearch } from './plugin-search';
import { pluginExport } from './plugin-export';

export const builtInPlugins: PluginDefinition[] = [
  pluginNotes,
  pluginWhiteboard,
  pluginDatabase,
  pluginBacklinks,
  pluginDailyNotes,
  pluginSearch,
  pluginExport,
];
