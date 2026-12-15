import { useCallback, useEffect, useState } from 'react';
import type { Item, ItemEditorProps } from '../../sdk';
import { KanbanView } from './KanbanView';
import { TableView } from './TableView';
import { parseDatabaseSchema, type ColumnType, type DatabaseSchema } from './types';

export function DatabaseView({ item, host, readOnly = false, onChange }: ItemEditorProps) {
  const [title, setTitle] = useState(item.title);
  const [schema, setSchema] = useState<DatabaseSchema>(() => parseDatabaseSchema(item.content));
  const [records, setRecords] = useState<Item[]>([]);
  const [addingCol, setAddingCol] = useState(false);
  const [newColName, setNewColName] = useState('');
  const [newColType, setNewColType] = useState<ColumnType>('text');

  const loadRecords = useCallback(async () => {
    const rows = await host.items.list({ type: 'record', parent_id: item.id });
    setRecords(rows);
  }, [host, item.id]);

  useEffect(() => {
    void loadRecords();
  }, [loadRecords]);

  const saveSchema = async (next: DatabaseSchema) => {
    setSchema(next);
    if (!readOnly) {
      await onChange({
        content: { ...item.content, schema: next },
      });
    }
  };

  const handleCreateRecord = async (defaultGroup?: string) => {
    const groupCol = schema.columns.find((c) => c.id === schema.groupByColumnId);
    const props: Record<string, unknown> = {};
    if (groupCol) {
      props[groupCol.id] = defaultGroup ?? groupCol.options?.[0] ?? '';
    }
    const created = await host.items.create({
      type: 'record',
      title: `Row ${records.length + 1}`,
      parent_id: item.id,
      properties: props,
      content: {},
      search_text: `Row ${records.length + 1}`,
    });
    setRecords((prev) => [created, ...prev]);
  };

  const handleUpdateRecord = async (
    id: string,
    patch: { title?: string; properties?: Record<string, unknown> },
  ) => {
    const existing = records.find((r) => r.id === id);
    const nextTitle = patch.title ?? existing?.title ?? 'Untitled';
    const nextProps = patch.properties ?? existing?.properties ?? {};
    const searchText = [nextTitle, ...Object.values(nextProps).map((v) => String(v ?? ''))].join(' ');
    const updated = await host.items.update(id, {
      ...patch,
      search_text: searchText,
    });
    setRecords((prev) => prev.map((r) => (r.id === id ? updated : r)));
  };

  const handleDeleteRecord = async (id: string) => {
    await host.items.remove(id);
    setRecords((prev) => prev.filter((r) => r.id !== id));
  };

  const handleAddColumn = async () => {
    const name = newColName.trim();
    if (!name) return;
    const id = name.toLowerCase().replace(/[^a-z0-9]+/g, '_') || `col_${Date.now()}`;
    const nextCols = [
      ...schema.columns,
      {
        id,
        name,
        type: newColType,
        options: newColType === 'select' ? ['Option 1', 'Option 2'] : undefined,
      },
    ];
    await saveSchema({ ...schema, columns: nextCols });
    setNewColName('');
    setAddingCol(false);
  };

  const groupCol =
    schema.columns.find((c) => c.id === schema.groupByColumnId) ??
    schema.columns.find((c) => c.type === 'select');

  return (
    <div className="nc-db-container">
      <div
        style={{
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
          flexWrap: 'wrap',
          gap: '12px',
        }}
      >
        <div style={{ minWidth: '180px', flex: 1 }}>
          <div className="nc-mono-meta">Database</div>
          <input
            className="nc-note-title"
            readOnly={readOnly}
            style={{ fontSize: '22px', marginBottom: 0 }}
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            onBlur={() => {
              if (!readOnly && title.trim() && title !== item.title) {
                void onChange({ title: title.trim() });
              }
            }}
          />
        </div>

        <div style={{ display: 'flex', gap: '8px', alignItems: 'center', flexWrap: 'wrap' }}>
          <button
            type="button"
            className={`nc-btn ${schema.activeView === 'table' ? 'nc-btn-primary' : ''}`}
            onClick={() => void saveSchema({ ...schema, activeView: 'table' })}
          >
            Table
          </button>
          <button
            type="button"
            className={`nc-btn ${schema.activeView === 'kanban' ? 'nc-btn-primary' : ''}`}
            onClick={() => void saveSchema({ ...schema, activeView: 'kanban' })}
          >
            Kanban
          </button>
          {!readOnly && (
            <>
              <button type="button" className="nc-btn" onClick={() => setAddingCol((v) => !v)}>
                + Column
              </button>
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                onClick={() => void handleCreateRecord()}
              >
                + New row
              </button>
            </>
          )}
        </div>
      </div>

      {addingCol && !readOnly && (
        <div
          style={{
            display: 'flex',
            gap: '8px',
            alignItems: 'center',
            padding: '10px',
            background: 'var(--nc-surface)',
            border: '1px solid var(--nc-border)',
            borderRadius: 'var(--nc-radius)',
          }}
        >
          <input
            className="nc-input"
            placeholder="Column name..."
            value={newColName}
            onChange={(e) => setNewColName(e.target.value)}
          />
          <select
            className="nc-select"
            value={newColType}
            onChange={(e) => setNewColType(e.target.value as ColumnType)}
          >
            <option value="text">Text</option>
            <option value="number">Number</option>
            <option value="select">Select</option>
            <option value="date">Date</option>
            <option value="checkbox">Checkbox</option>
          </select>
          <button className="nc-btn nc-btn-primary" onClick={() => void handleAddColumn()}>
            Add
          </button>
          <button className="nc-btn" onClick={() => setAddingCol(false)}>
            Cancel
          </button>
        </div>
      )}

      {schema.activeView === 'table' ? (
        <TableView
          columns={schema.columns}
          records={records}
          readOnly={readOnly}
          onUpdateRecord={handleUpdateRecord}
          onDeleteRecord={handleDeleteRecord}
        />
      ) : (
        <KanbanView
          groupByColumn={groupCol}
          records={records}
          readOnly={readOnly}
          onUpdateRecord={handleUpdateRecord}
          onCreateRecord={(val) => handleCreateRecord(val)}
        />
      )}
    </div>
  );
}
