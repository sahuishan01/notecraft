import type { ComponentType } from 'react';

export interface Item {
  id: string;
  type: string;
  title: string;
  parent_id: string | null;
  owner_id?: string | null;
  owner_username?: string | null;
  access_role?: 'owner' | 'edit' | 'view';
  properties: Record<string, unknown>;
  content: Record<string, unknown>;
  search_text: string;
  sort_order: number;
  is_archived: boolean;
  created_at: number;
  updated_at: number;
}

export interface CreateItemInput {
  type: string;
  title?: string;
  parent_id?: string | null;
  properties?: Record<string, unknown>;
  content?: Record<string, unknown>;
  search_text?: string;
}

export interface UpdateItemInput {
  title?: string;
  parent_id?: string | null;
  properties?: Record<string, unknown>;
  content?: Record<string, unknown>;
  search_text?: string;
  sort_order?: number;
  is_archived?: boolean;
}

export interface ItemLink {
  source_id: string;
  target_id: string;
  relation: string;
}

export type EventMap = {
  'item:created': { item: Item };
  'item:updated': { item: Item };
  'item:deleted': { id: string };
  'ui:open-item': { id: string };
  'ui:open-command-palette': undefined;
  'plugin:toggled': { id: string; enabled: boolean };
};

export interface ItemEditorProps {
  item: Item;
  host: PluginHostAPI;
  readOnly?: boolean;
  onChange: (patch: UpdateItemInput) => Promise<Item>;
}

export interface PanelProps {
  activeItem: Item | null;
  host: PluginHostAPI;
}

export interface ItemTypeRegistration {
  type: string;
  label: string;
  icon: string;
  defaultTitle: string;
  defaultContent: Record<string, unknown>;
  Editor: ComponentType<ItemEditorProps>;
}

export interface SidebarPanelRegistration {
  id: string;
  title: string;
  position: 'left' | 'right';
  Component: ComponentType<PanelProps>;
}

export interface CommandRegistration {
  id: string;
  label: string;
  shortcut?: string;
  group?: string;
  run: (ctx: { activeItem: Item | null; host: PluginHostAPI }) => void | Promise<void>;
}

export interface SearchResult {
  id: string;
  title: string;
  subtitle?: string;
  onSelect: () => void;
}

export interface SearchProviderRegistration {
  id: string;
  search: (query: string, host: PluginHostAPI) => Promise<SearchResult[]>;
}

export interface PluginManifest {
  id: string;
  name: string;
  version: string;
  description: string;
  defaultEnabled?: boolean;
}

export interface PluginDefinition {
  manifest: PluginManifest;
  register: (host: PluginHostAPI) => void | (() => void);
}

export interface PluginStateRecord {
  plugin_id: string;
  enabled: boolean;
  settings: Record<string, unknown>;
  updated_at: number;
}

export interface PluginHostAPI {
  items: {
    list: (params?: { type?: string; parent_id?: string | null; q?: string }) => Promise<Item[]>;
    get: (id: string) => Promise<Item>;
    create: (input: CreateItemInput) => Promise<Item>;
    update: (id: string, patch: UpdateItemInput) => Promise<Item>;
    remove: (id: string) => Promise<void>;
    setLinks: (sourceId: string, targetIds: string[], relation?: string) => Promise<void>;
    getBacklinks: (targetId: string) => Promise<Item[]>;
  };
  kv: {
    get: <T = unknown>(pluginId: string, key: string) => Promise<T | null>;
    set: (pluginId: string, key: string, value: unknown) => Promise<void>;
  };
  ui: {
    openItem: (id: string) => void;
    notify: (message: string, level?: 'info' | 'success' | 'error') => void;
  };
  events: {
    on: <K extends keyof EventMap>(event: K, cb: (payload: EventMap[K]) => void) => () => void;
    emit: <K extends keyof EventMap>(event: K, payload: EventMap[K]) => void;
  };
  registerItemType: (reg: ItemTypeRegistration) => void;
  registerPanel: (reg: SidebarPanelRegistration) => void;
  registerCommand: (reg: CommandRegistration) => void;
  registerSearchProvider: (reg: SearchProviderRegistration) => void;
}
