import type { Item } from '../../sdk';
import { groupRecordsByColumn, type DatabaseColumn } from './types';

interface KanbanViewProps {
  groupByColumn: DatabaseColumn | undefined;
  records: Item[];
  readOnly?: boolean;
  onUpdateRecord: (id: string, patch: { properties: Record<string, unknown> }) => Promise<void>;
  onCreateRecord: (initialGroupValue: string) => Promise<void>;
}

export function KanbanView({
  groupByColumn,
  records,
  readOnly = false,
  onUpdateRecord,
  onCreateRecord,
}: KanbanViewProps) {
  const columns = groupRecordsByColumn(records, groupByColumn);
  const colId = groupByColumn?.id ?? 'status';

  return (
    <div style={{ display: 'flex', gap: '14px', overflowX: 'auto', paddingBottom: '12px' }}>
      {columns.map(({ group, items }) => (
        <div
          key={group}
          onDragOver={(e) => e.preventDefault()}
          onDrop={(e) => {
            e.preventDefault();
            if (readOnly) return;
            const draggedId = e.dataTransfer.getData('text/plain');
            const rec = records.find((r) => r.id === draggedId);
            if (!rec) return;
            void onUpdateRecord(rec.id, {
              properties: { ...rec.properties, [colId]: group === 'Uncategorized' ? '' : group },
            });
          }}
          style={{
            minWidth: '260px',
            width: '260px',
            background: 'var(--nc-surface)',
            border: '1px solid var(--nc-border)',
            borderRadius: 'var(--nc-radius)',
            padding: '10px',
            display: 'flex',
            flexDirection: 'column',
            gap: '8px',
          }}
        >
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
            <span className="nc-mono-label">
              {group} ({items.length})
            </span>
            {group !== 'Uncategorized' && !readOnly && (
              <button
                className="nc-btn"
                style={{ padding: '2px 6px', fontSize: '12px' }}
                onClick={() => void onCreateRecord(group)}
              >
                +
              </button>
            )}
          </div>

          {items.map((rec) => (
            <div
              key={rec.id}
              draggable={!readOnly}
              onDragStart={(e) => e.dataTransfer.setData('text/plain', rec.id)}
              style={{
                background: 'var(--nc-bg)',
                border: '1px solid var(--nc-border)',
                borderRadius: 'var(--nc-radius)',
                padding: '10px',
                cursor: 'grab',
              }}
            >
              <div style={{ fontWeight: 600, marginBottom: '6px' }}>{rec.title}</div>
              {groupByColumn?.options && (
                <select
                  className="nc-select"
                  disabled={readOnly}
                  style={{ width: '100%', fontSize: '12px' }}
                  value={typeof rec.properties[colId] === 'string' ? (rec.properties[colId] as string) : ''}
                  onChange={(e) =>
                    void onUpdateRecord(rec.id, {
                      properties: { ...rec.properties, [colId]: e.target.value },
                    })
                  }
                >
                  {groupByColumn.options.map((opt) => (
                    <option key={opt} value={opt}>
                      {opt}
                    </option>
                  ))}
                </select>
              )}
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
