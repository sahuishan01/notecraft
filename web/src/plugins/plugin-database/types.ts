import type { Item } from '../../sdk';

export type ColumnType = 'text' | 'number' | 'select' | 'date' | 'checkbox';

export interface DatabaseColumn {
  id: string;
  name: string;
  type: ColumnType;
  options?: string[];
}

export interface DatabaseSchema {
  activeView: 'table' | 'kanban';
  groupByColumnId: string;
  columns: DatabaseColumn[];
}

export const DEFAULT_DATABASE_SCHEMA: DatabaseSchema = {
  activeView: 'table',
  groupByColumnId: 'status',
  columns: [
    {
      id: 'status',
      name: 'Status',
      type: 'select',
      options: ['Todo', 'In Progress', 'Done'],
    },
    {
      id: 'priority',
      name: 'Priority',
      type: 'select',
      options: ['Low', 'Medium', 'High'],
    },
    {
      id: 'due',
      name: 'Due Date',
      type: 'date',
    },
  ],
};

export function parseDatabaseSchema(content: Record<string, unknown>): DatabaseSchema {
  const raw =
    content.schema && typeof content.schema === 'object'
      ? (content.schema as Partial<DatabaseSchema>)
      : undefined;

  if (!raw || !Array.isArray(raw.columns) || raw.columns.length === 0) {
    return {
      ...DEFAULT_DATABASE_SCHEMA,
      columns: DEFAULT_DATABASE_SCHEMA.columns.map((c) => ({ ...c })),
    };
  }

  return {
    activeView: raw.activeView === 'kanban' ? 'kanban' : 'table',
    groupByColumnId:
      typeof raw.groupByColumnId === 'string' && raw.groupByColumnId
        ? raw.groupByColumnId
        : (raw.columns[0]?.id ?? 'status'),
    columns: raw.columns,
  };
}

export function groupRecordsByColumn(
  records: Item[],
  column: DatabaseColumn | undefined,
): Array<{ group: string; items: Item[] }> {
  const options = column?.options && column.options.length > 0 ? column.options : ['Todo', 'Done'];
  const buckets = new Map<string, Item[]>();
  for (const opt of options) {
    buckets.set(opt, []);
  }
  buckets.set('Uncategorized', []);

  for (const rec of records) {
    const rawVal = column ? rec.properties[column.id] : undefined;
    const key = typeof rawVal === 'string' && buckets.has(rawVal) ? rawVal : 'Uncategorized';
    buckets.get(key)?.push(rec);
  }

  const result: Array<{ group: string; items: Item[] }> = [];
  for (const opt of options) {
    result.push({ group: opt, items: buckets.get(opt) ?? [] });
  }
  const uncategorized = buckets.get('Uncategorized') ?? [];
  if (uncategorized.length > 0) {
    result.push({ group: 'Uncategorized', items: uncategorized });
  }
  return result;
}
