import type { Item } from '../../sdk';
import type { DatabaseColumn } from './types';

interface TableViewProps {
  columns: DatabaseColumn[];
  records: Item[];
  readOnly?: boolean;
  onUpdateRecord: (id: string, patch: { title?: string; properties?: Record<string, unknown> }) => Promise<void>;
  onDeleteRecord: (id: string) => Promise<void>;
}

export function TableView({ columns, records, readOnly = false, onUpdateRecord, onDeleteRecord }: TableViewProps) {
  const renderCellControl = (rec: Item, col: DatabaseColumn) => {
    const val = rec.properties[col.id];
    if (col.type === 'checkbox') {
      return (
        <input
          type="checkbox"
          disabled={readOnly}
          checked={Boolean(val)}
          onChange={(e) =>
            void onUpdateRecord(rec.id, {
              properties: { ...rec.properties, [col.id]: e.target.checked },
            })
          }
        />
      );
    }
    if (col.type === 'select') {
      return (
        <select
          className="nc-select"
          disabled={readOnly}
          style={{ width: '100%' }}
          value={typeof val === 'string' ? val : ''}
          onChange={(e) =>
            void onUpdateRecord(rec.id, {
              properties: { ...rec.properties, [col.id]: e.target.value },
            })
          }
        >
          <option value="">—</option>
          {(col.options ?? []).map((opt) => (
            <option key={opt} value={opt}>
              {opt}
            </option>
          ))}
        </select>
      );
    }
    return (
      <input
        className="nc-input"
        readOnly={readOnly}
        style={{ width: '100%' }}
        type={col.type === 'number' ? 'number' : col.type === 'date' ? 'date' : 'text'}
        defaultValue={val === undefined || val === null ? '' : String(val)}
        onBlur={(e) => {
          const nextVal =
            col.type === 'number'
              ? e.target.value === ''
                ? null
                : Number(e.target.value)
              : e.target.value;
          void onUpdateRecord(rec.id, {
            properties: { ...rec.properties, [col.id]: nextVal },
          });
        }}
      />
    );
  };

  return (
    <>
      {/* Desktop Table */}
      <div className="nc-db-table-wrap">
        <table
          style={{
            width: '100%',
            borderCollapse: 'collapse',
            background: 'var(--nc-surface)',
            border: '1px solid var(--nc-border)',
            borderRadius: 'var(--nc-radius)',
          }}
        >
          <thead>
            <tr style={{ borderBottom: '1px solid var(--nc-border)' }}>
              <th style={{ textAlign: 'left', padding: '10px', minWidth: '200px' }}>
                <span className="nc-section-label">Title</span>
              </th>
              {columns.map((col) => (
                <th key={col.id} style={{ textAlign: 'left', padding: '10px', minWidth: '150px' }}>
                  <span className="nc-section-label">{col.name}</span>
                </th>
              ))}
              <th style={{ width: '60px', padding: '10px' }} />
            </tr>
          </thead>
          <tbody>
            {records.length === 0 ? (
              <tr>
                <td
                  colSpan={columns.length + 2}
                  style={{ padding: '16px', color: 'var(--nc-text-muted)' }}
                >
                  No rows yet. Add a row above to begin.
                </td>
              </tr>
            ) : (
              records.map((rec) => (
                <tr key={rec.id} style={{ borderBottom: '1px solid var(--nc-border)' }}>
                  <td style={{ padding: '6px 10px' }}>
                    <input
                      className="nc-input"
                      readOnly={readOnly}
                      style={{ width: '100%', borderColor: 'transparent', background: 'transparent' }}
                      defaultValue={rec.title}
                      onBlur={(e) => {
                        const next = e.target.value.trim() || 'Untitled';
                        if (next !== rec.title) {
                          void onUpdateRecord(rec.id, { title: next });
                        }
                      }}
                    />
                  </td>
                  {columns.map((col) => (
                    <td key={col.id} style={{ padding: '6px 10px' }}>
                      {renderCellControl(rec, col)}
                    </td>
                  ))}
                  <td style={{ padding: '6px 10px', textAlign: 'right' }}>
                    {!readOnly && (
                      <button
                        type="button"
                        className="nc-btn"
                        aria-label={`Delete ${rec.title}`}
                        style={{ padding: '4px 8px' }}
                        onClick={() => void onDeleteRecord(rec.id)}
                      >
                        ×
                      </button>
                    )}
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>

      {/* Mobile Stacked Record Cards */}
      <div className="nc-db-cards">
        {records.length === 0 ? (
          <div style={{ padding: '16px', color: 'var(--nc-text-muted)' }}>
            No rows yet. Tap "+ New row" to add one.
          </div>
        ) : (
          records.map((rec) => (
            <div
              key={rec.id}
              style={{
                padding: '12px',
                background: 'var(--nc-surface)',
                border: '1px solid var(--nc-border)',
                borderRadius: 'var(--nc-radius)',
                display: 'flex',
                flexDirection: 'column',
                gap: '10px',
              }}
            >
              <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
                <input
                  className="nc-input"
                  readOnly={readOnly}
                  style={{ flex: 1, fontWeight: 600 }}
                  defaultValue={rec.title}
                  onBlur={(e) => {
                    const next = e.target.value.trim() || 'Untitled';
                    if (next !== rec.title) {
                      void onUpdateRecord(rec.id, { title: next });
                    }
                  }}
                />
                {!readOnly && (
                  <button
                    type="button"
                    className="nc-btn nc-btn-danger"
                    aria-label={`Delete ${rec.title}`}
                    onClick={() => void onDeleteRecord(rec.id)}
                  >
                    Delete
                  </button>
                )}
              </div>

              {columns.map((col) => (
                <label
                  key={col.id}
                  style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}
                >
                  <span className="nc-section-label">{col.name}</span>
                  {renderCellControl(rec, col)}
                </label>
              ))}
            </div>
          ))
        )}
      </div>
    </>
  );
}
