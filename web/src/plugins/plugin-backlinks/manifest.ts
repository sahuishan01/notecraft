import type { PluginManifest } from '../../sdk';

export const manifest: PluginManifest = {
  id: 'plugin-backlinks',
  name: 'Backlinks Panel',
  version: '0.1.0',
  description: 'Displays incoming [[wikilinks]] pointing to the active item in the right sidebar.',
  defaultEnabled: true,
};
