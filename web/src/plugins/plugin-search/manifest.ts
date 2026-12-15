import type { PluginManifest } from '../../sdk';

export const manifest: PluginManifest = {
  id: 'plugin-search',
  name: 'Full-Text Search',
  version: '0.1.0',
  description: 'SQLite FTS5 search provider inside the Ctrl+K command palette across all item types.',
  defaultEnabled: true,
};
