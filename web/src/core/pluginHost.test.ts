import { describe, it, expect, vi } from 'vitest';
import type { PluginDefinition } from '../sdk';
import { PluginHost } from './pluginHost';

describe('PluginHost', () => {
  it('registers and unregisters plugin contributions cleanly', () => {
    const cleanupSpy = vi.fn();

    const dummyPlugin: PluginDefinition = {
      manifest: {
        id: 'plugin-dummy',
        name: 'Dummy Plugin',
        version: '0.1.0',
        description: 'Test plugin',
      },
      register(host) {
        host.registerItemType({
          type: 'dummy',
          label: 'Dummy',
          icon: '*',
          defaultTitle: 'New Dummy',
          defaultContent: {},
          Editor: () => null,
        });
        host.registerCommand({
          id: 'dummy.cmd',
          label: 'Run Dummy',
          run: () => {},
        });
        return cleanupSpy;
      },
    };

    const host = new PluginHost([dummyPlugin]);
    host.initAll([]);

    expect(host.getItemType('dummy')).toBeDefined();
    expect(host.getCommands()).toHaveLength(1);

    host.setPluginEnabledLocal('plugin-dummy', false);

    expect(cleanupSpy).toHaveBeenCalledTimes(1);
    expect(host.getItemType('dummy')).toBeUndefined();
    expect(host.getCommands()).toHaveLength(0);
  });
});
