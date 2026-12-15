import { describe, it, expect } from 'vitest';
import type { Item } from '../../sdk';
import { DEFAULT_DATABASE_SCHEMA, groupRecordsByColumn, parseDatabaseSchema } from './types';

describe('plugin-database helpers', () => {
  it('falls back to default schema when content is empty', () => {
    const schema = parseDatabaseSchema({});
    expect(schema.activeView).toBe('table');
    expect(schema.columns).toHaveLength(DEFAULT_DATABASE_SCHEMA.columns.length);
  });

  it('groups records by select column options', () => {
    const records: Item[] = [
      {
        id: '1',
        type: 'record',
        title: 'Task A',
        parent_id: 'db1',
        properties: { status: 'Todo' },
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
      {
        id: '2',
        type: 'record',
        title: 'Task B',
        parent_id: 'db1',
        properties: { status: 'Done' },
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
    ];

    const grouped = groupRecordsByColumn(records, DEFAULT_DATABASE_SCHEMA.columns[0]);
    expect(grouped.find((g) => g.group === 'Todo')?.items).toHaveLength(1);
    expect(grouped.find((g) => g.group === 'In Progress')?.items).toHaveLength(0);
    expect(grouped.find((g) => g.group === 'Done')?.items).toHaveLength(1);
  });
});
