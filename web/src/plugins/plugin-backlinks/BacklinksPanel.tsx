import { useEffect, useState } from 'react';
import type { Item, PanelProps } from '../../sdk';

export function BacklinksPanel({ activeItem, host }: PanelProps) {
  const [backlinks, setBacklinks] = useState<Item[]>([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!activeItem) {
      setBacklinks([]);
      return;
    }

    let cancelled = false;
    const fetchLinks = async () => {
      setLoading(true);
      try {
        const rows = await host.items.getBacklinks(activeItem.id);
        if (!cancelled) setBacklinks(rows);
      } catch {
        if (!cancelled) setBacklinks([]);
      } finally {
        if (!cancelled) setLoading(false);
      }
    };

    void fetchLinks();
    const unsub = host.events.on('item:updated', () => {
      void fetchLinks();
    });

    return () => {
      cancelled = true;
      unsub();
    };
  }, [activeItem?.id, host]);

  if (!activeItem) {
    return (
      <div style={{ color: 'var(--nc-text-muted)', fontSize: '13px' }}>
        Select an item to view backlinks.
      </div>
    );
  }

  if (loading && backlinks.length === 0) {
    return <div style={{ color: 'var(--nc-text-muted)', fontSize: '13px' }}>Loading...</div>;
  }

  if (backlinks.length === 0) {
    return (
      <div style={{ color: 'var(--nc-text-muted)', fontSize: '13px' }}>
        No items link to <strong>{activeItem.title}</strong> yet.
      </div>
    );
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
      {backlinks.map((src) => (
        <button
          key={src.id}
          type="button"
          className="nc-btn"
          style={{
            width: '100%',
            justifyContent: 'space-between',
            textAlign: 'left',
            padding: '8px 10px',
          }}
          onClick={() => host.ui.openItem(src.id)}
        >
          <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {src.title}
          </span>
          <span className="nc-pill">{src.type}</span>
        </button>
      ))}
    </div>
  );
}
