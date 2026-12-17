import type {
  CommandRegistration,
  CreateItemInput,
  Item,
  ItemTypeRegistration,
  PluginDefinition,
  PluginHostAPI,
  PluginStateRecord,
  SearchProviderRegistration,
  SidebarPanelRegistration,
  UpdateItemInput,
} from '../sdk';
import { api } from './api';
import { TypedEventBus } from './eventBus';

export interface NotificationToast {
  id: string;
  message: string;
  level: 'info' | 'success' | 'error';
}

interface PluginRegistrationEntry {
  definition: PluginDefinition;
  enabled: boolean;
  cleanups: Array<() => void>;
}

export class PluginHost {
  readonly events = new TypedEventBus();
  private plugins = new Map<string, PluginRegistrationEntry>();
  private itemTypes = new Map<string, { pluginId: string; reg: ItemTypeRegistration }>();
  private panels = new Map<string, { pluginId: string; reg: SidebarPanelRegistration }>();
  private commands = new Map<string, { pluginId: string; reg: CommandRegistration }>();
  private searchProviders = new Map<string, { pluginId: string; reg: SearchProviderRegistration }>();
  private subscribers = new Set<() => void>();
  private notifyHandler: (msg: string, level: 'info' | 'success' | 'error') => void;
  private openItemHandler: (id: string) => void;
  private defaultParentResolver: () => string | null = () => null;
  private itemScopeFilter: ((pluginId: string, item: Item, allItems: Item[]) => boolean) | null = null;

  constructor(
    definitions: PluginDefinition[],
    options?: {
      onNotify?: (msg: string, level: 'info' | 'success' | 'error') => void;
      onOpenItem?: (id: string) => void;
    },
  ) {
    this.notifyHandler = options?.onNotify ?? (() => {});
    this.openItemHandler = options?.onOpenItem ?? ((id) => this.events.emit('ui:open-item', { id }));

    for (const def of definitions) {
      this.plugins.set(def.manifest.id, {
        definition: def,
        enabled: def.manifest.defaultEnabled ?? true,
        cleanups: [],
      });
    }
  }

  setUIHandlers(handlers: {
    onNotify: (msg: string, level: 'info' | 'success' | 'error') => void;
    onOpenItem: (id: string) => void;
  }): void {
    this.notifyHandler = handlers.onNotify;
    this.openItemHandler = handlers.onOpenItem;
  }

  setWorkspaceResolvers(resolvers: {
    resolveDefaultParent: () => string | null;
    filterItemForPlugin?: ((pluginId: string, item: Item, allItems: Item[]) => boolean) | null;
  }): void {
    this.defaultParentResolver = resolvers.resolveDefaultParent;
    this.itemScopeFilter = resolvers.filterItemForPlugin ?? null;
  }

  subscribe(listener: () => void): () => void {
    this.subscribers.add(listener);
    return () => {
      this.subscribers.delete(listener);
    };
  }

  private notifyChange(): void {
    for (const fn of [...this.subscribers]) {
      fn();
    }
  }

  initAll(remoteStates: PluginStateRecord[] = []): void {
    const stateMap = new Map(remoteStates.map((s) => [s.plugin_id, s.enabled]));

    for (const [id, entry] of this.plugins.entries()) {
      const enabled = stateMap.has(id)
        ? (stateMap.get(id) ?? true)
        : (entry.definition.manifest.defaultEnabled ?? true);
      entry.enabled = enabled;
      if (enabled) {
        this.activatePlugin(id);
      }
    }
    this.notifyChange();
  }

  async togglePlugin(id: string, enabled: boolean): Promise<void> {
    const entry = this.plugins.get(id);
    if (!entry) return;

    await api.plugins.setEnabled(id, enabled);
    entry.enabled = enabled;
    if (enabled) {
      this.activatePlugin(id);
    } else {
      this.deactivatePlugin(id);
    }
    this.events.emit('plugin:toggled', { id, enabled });
    this.notifyChange();
  }

  setPluginEnabledLocal(id: string, enabled: boolean): void {
    const entry = this.plugins.get(id);
    if (!entry) return;
    entry.enabled = enabled;
    if (enabled) {
      this.activatePlugin(id);
    } else {
      this.deactivatePlugin(id);
    }
    this.events.emit('plugin:toggled', { id, enabled });
    this.notifyChange();
  }

  private activatePlugin(id: string): void {
    const entry = this.plugins.get(id);
    if (!entry) return;
    this.deactivatePlugin(id);

    const scopedHost = this.createScopedHost(id, entry.cleanups);
    try {
      const cleanup = entry.definition.register(scopedHost);
      if (typeof cleanup === 'function') {
        entry.cleanups.push(cleanup);
      }
    } catch (err) {
      console.error(`Failed to register plugin "${id}":`, err);
      this.notifyHandler(
        `Plugin "${entry.definition.manifest.name}" failed to load`,
        'error',
      );
    }
  }

  private deactivatePlugin(id: string): void {
    const entry = this.plugins.get(id);
    if (!entry) return;

    for (const cleanup of entry.cleanups) {
      try {
        cleanup();
      } catch {
        // ignore cleanup errors
      }
    }
    entry.cleanups = [];

    for (const [k, v] of this.itemTypes.entries()) {
      if (v.pluginId === id) this.itemTypes.delete(k);
    }
    for (const [k, v] of this.panels.entries()) {
      if (v.pluginId === id) this.panels.delete(k);
    }
    for (const [k, v] of this.commands.entries()) {
      if (v.pluginId === id) this.commands.delete(k);
    }
    for (const [k, v] of this.searchProviders.entries()) {
      if (v.pluginId === id) this.searchProviders.delete(k);
    }
  }

  createScopedHost(pluginId: string, cleanups?: Array<() => void>): PluginHostAPI {
    const hostEvents = this.events;
    return {
      items: {
        list: async (params) => {
          const all = await api.items.list(params);
          if (!this.itemScopeFilter || pluginId !== 'plugin-daily-notes') {
            return all;
          }
          const fullList = params ? await api.items.list() : all;
          return all.filter((item) => this.itemScopeFilter?.(pluginId, item, fullList) ?? true);
        },
        get: (id) => api.items.get(id),
        create: async (input: CreateItemInput): Promise<Item> => {
          const effectiveInput =
            input.type !== 'workspace' &&
            (input.parent_id === undefined || input.parent_id === null)
              ? { ...input, parent_id: this.defaultParentResolver() }
              : input;
          const created = await api.items.create(effectiveInput);
          hostEvents.emit('item:created', { item: created });
          return created;
        },
        update: async (id: string, patch: UpdateItemInput): Promise<Item> => {
          const updated = await api.items.update(id, patch);
          hostEvents.emit('item:updated', { item: updated });
          return updated;
        },
        remove: async (id: string): Promise<void> => {
          await api.items.remove(id);
          hostEvents.emit('item:deleted', { id });
        },
        setLinks: (sourceId, targetIds, relation) =>
          api.items.setLinks(sourceId, targetIds, relation),
        getBacklinks: (targetId) => api.items.getBacklinks(targetId),
      },
      kv: {
        get: <T = unknown>(pid: string, key: string) => api.plugins.getKv<T>(pid, key),
        set: (pid: string, key: string, value: unknown) => api.plugins.setKv(pid, key, value),
      },
      ui: {
        openItem: (id) => this.openItemHandler(id),
        notify: (message, level = 'info') => this.notifyHandler(message, level),
      },
      events: {
        on: (event, cb) => {
          const unsub = hostEvents.on(event, cb);
          cleanups?.push(unsub);
          return unsub;
        },
        emit: (event, payload) => hostEvents.emit(event, payload),
      },
      registerItemType: (reg) => {
        this.itemTypes.set(reg.type, { pluginId, reg });
        this.notifyChange();
      },
      registerPanel: (reg) => {
        this.panels.set(reg.id, { pluginId, reg });
        this.notifyChange();
      },
      registerCommand: (reg) => {
        this.commands.set(reg.id, { pluginId, reg });
        this.notifyChange();
      },
      registerSearchProvider: (reg) => {
        this.searchProviders.set(reg.id, { pluginId, reg });
        this.notifyChange();
      },
    };
  }

  getPluginList(): Array<{ manifest: PluginDefinition['manifest']; enabled: boolean }> {
    return [...this.plugins.values()].map((e) => ({
      manifest: e.definition.manifest,
      enabled: e.enabled,
    }));
  }

  getItemTypes(): ItemTypeRegistration[] {
    return [...this.itemTypes.values()].map((e) => e.reg);
  }

  getItemType(type: string): ItemTypeRegistration | undefined {
    return this.itemTypes.get(type)?.reg;
  }

  getPanels(position: 'left' | 'right'): SidebarPanelRegistration[] {
    return [...this.panels.values()]
      .map((e) => e.reg)
      .filter((p) => p.position === position);
  }

  getCommands(): CommandRegistration[] {
    return [...this.commands.values()].map((e) => e.reg);
  }

  getSearchProviders(): SearchProviderRegistration[] {
    return [...this.searchProviders.values()].map((e) => e.reg);
  }
}
