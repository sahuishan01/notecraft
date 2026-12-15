import type { PluginDefinition } from '../../sdk';
import { BacklinksPanel } from './BacklinksPanel';
import { manifest } from './manifest';

export const pluginBacklinks: PluginDefinition = {
  manifest,
  register(host) {
    host.registerPanel({
      id: 'backlinks',
      title: 'Backlinks',
      position: 'right',
      Component: BacklinksPanel,
    });
  },
};
