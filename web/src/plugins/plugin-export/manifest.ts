import type { PluginManifest } from '../../sdk';

export const manifest: PluginManifest = {
  id: 'plugin-export',
  name: 'Markdown & ZIP Export/Import',
  version: '0.1.0',
  description: 'Zero-lock-in export of notes (.md), boards (.excalidraw), and databases (.csv) as ZIP, plus .md import.',
  defaultEnabled: true,
};
