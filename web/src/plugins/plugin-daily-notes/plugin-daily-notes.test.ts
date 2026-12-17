import { describe, it, expect } from 'vitest';
import { openOrCreateDailyNote, organizeExistingDailyNotes } from './DailyNotesPanel';
import type { CreateItemInput, Item, PluginHostAPI, UpdateItemInput } from '../../sdk';

function createInMemoryHost(initial: Item[] = []): { host: PluginHostAPI; items: Item[] } {
  const items: Item[] = [...initial];
  let seq = 1;
  const host: PluginHostAPI = {
    items: {
      list: async (params) =>
        items.filter((i) => {
          if (params?.type && i.type !== params.type) return false;
          if (params?.parent_id !== undefined && i.parent_id !== params.parent_id) return false;
          return true;
        }),
      get: async (id) => {
        const found = items.find((i) => i.id === id);
        if (!found) throw new Error('not found');
        return found;
      },
      create: async (input: CreateItemInput) => {
        const created: Item = {
          id: `item-${seq++}`,
          type: input.type,
          title: input.title ?? 'Untitled',
          parent_id: input.parent_id ?? null,
          properties: input.properties ?? {},
          content: input.content ?? {},
          search_text: input.search_text ?? '',
          sort_order: 0,
          is_archived: false,
          created_at: 1000 + seq,
          updated_at: 1000 + seq,
        };
        items.push(created);
        return created;
      },
      update: async (id: string, patch: UpdateItemInput) => {
        const idx = items.findIndex((i) => i.id === id);
        if (idx < 0) throw new Error('not found');
        const prev = items[idx]!;
        const next: Item = {
          ...prev,
          title: patch.title ?? prev.title,
          parent_id: patch.parent_id !== undefined ? patch.parent_id : prev.parent_id,
          properties: patch.properties ?? prev.properties,
          content: patch.content ?? prev.content,
          search_text: patch.search_text ?? prev.search_text,
        };
        items[idx] = next;
        return next;
      },
      remove: async () => {},
      setLinks: async () => {},
      getBacklinks: async () => [],
    },
    kv: { get: async () => null, set: async () => {} },
    ui: { openItem: () => {}, notify: () => {} },
    events: { on: () => () => {}, emit: () => {} },
    registerItemType: () => {},
    registerPanel: () => {},
    registerCommand: () => {},
    registerSearchProvider: () => {},
  };
  return { host, items };
}

describe('plugin-daily-notes auto grouping', () => {
  it('automatically creates Daily Notes -> YYYY-MM folders and nests daily notes inside', async () => {
    const { host, items } = createInMemoryHost();
    await openOrCreateDailyNote(host, '2026-12-17');
    await openOrCreateDailyNote(host, '2026-12-18');

    const rootFolder = items.find((i) => i.type === 'folder' && i.title === 'Daily Notes');
    const monthFolder = items.find((i) => i.type === 'folder' && i.title === '2026-12');
    const note1 = items.find((i) => i.type === 'note' && i.title === '2026-12-17');
    const note2 = items.find((i) => i.type === 'note' && i.title === '2026-12-18');

    expect(rootFolder).toBeDefined();
    expect(monthFolder?.parent_id).toBe(rootFolder?.id);
    expect(note1?.parent_id).toBe(monthFolder?.id);
    expect(note2?.parent_id).toBe(monthFolder?.id);
    expect(note1?.properties.tags).toEqual(['daily']);
  });

  it('organizes legacy ungrouped daily notes without touching manually placed notes', async () => {
    const { host, items } = createInMemoryHost([
      {
        id: 'legacy-1',
        type: 'note',
        title: '2026-11-05',
        parent_id: null,
        properties: { is_daily: true, daily_date: '2026-11-05' },
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
      {
        id: 'custom-placed',
        type: 'note',
        title: '2026-11-06',
        parent_id: 'custom-folder',
        properties: { is_daily: true, daily_date: '2026-11-06' },
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 2,
        updated_at: 2,
      },
    ]);

    const moved = await organizeExistingDailyNotes(host);
    expect(moved).toBe(1);

    const monthNov = items.find((i) => i.type === 'folder' && i.title === '2026-11');
    expect(items.find((i) => i.id === 'legacy-1')?.parent_id).toBe(monthNov?.id);
    expect(items.find((i) => i.id === 'custom-placed')?.parent_id).toBe('custom-folder');
  });
});
