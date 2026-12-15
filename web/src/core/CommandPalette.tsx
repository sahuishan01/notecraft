import { useEffect, useState } from 'react';
import type { CommandRegistration, Item, SearchResult } from '../sdk';
import { Icon } from './icons';
import type { PluginHost } from './pluginHost';

interface CommandPaletteProps {
  host: PluginHost;
  activeItem: Item | null;
  onClose: () => void;
}

type PaletteEntry =
  | { kind: 'item'; key: string; label: string; meta?: string; run: () => void }
  | { kind: 'cmd'; key: string; label: string; meta?: string; run: () => Promise<void> };

export function CommandPalette({ host, activeItem, onClose }: CommandPaletteProps) {
  const [query, setQuery] = useState('');
  const [searchResults, setSearchResults] = useState<SearchResult[]>([]);
  const [loading, setLoading] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState(0);

  const scopedHost = host.createScopedHost('core-palette');
  const commands: CommandRegistration[] = host.getCommands().filter((c) => {
    const q = query.trim().toLowerCase();
    return !q || c.label.toLowerCase().includes(q) || (c.group?.toLowerCase().includes(q) ?? false);
  });

  useEffect(() => {
    const q = query.trim();
    if (!q) {
      setSearchResults([]);
      return;
    }

    let cancelled = false;
    const timer = setTimeout(async () => {
      setLoading(true);
      try {
        const providers = host.getSearchProviders();
        const nested = await Promise.all(providers.map((p) => p.search(q, scopedHost)));
        if (!cancelled) {
          setSearchResults(nested.flat());
          setSelectedIndex(0);
        }
      } catch {
        if (!cancelled) setSearchResults([]);
      } finally {
        if (!cancelled) setLoading(false);
      }
    }, 140);

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [query, host]);

  const entries: PaletteEntry[] = [
    ...searchResults.map((res) => ({
      kind: 'item' as const,
      key: `item-${res.id}`,
      label: res.title,
      meta: res.subtitle,
      run: () => {
        res.onSelect();
        onClose();
      },
    })),
    ...commands.map((cmd) => ({
      kind: 'cmd' as const,
      key: `cmd-${cmd.id}`,
      label: cmd.label,
      meta: cmd.shortcut,
      run: async () => {
        onClose();
        await cmd.run({ activeItem, host: scopedHost });
      },
    })),
  ];

  return (
    <div className="nc-modal-overlay" onClick={onClose}>
      <div
        className="nc-modal"
        role="dialog"
        aria-modal="true"
        aria-label="Search and commands"
        style={{ padding: 0, gap: 0, overflow: 'hidden' }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: '8px',
            padding: '12px 14px',
            borderBottom: '1px solid var(--nc-border)',
          }}
        >
          <Icon name="search" size={16} style={{ color: 'var(--nc-text-muted)' }} />
          <input
            autoFocus
            className="nc-input"
            style={{
              flex: 1,
              border: 'none',
              background: 'transparent',
              padding: '4px',
              boxShadow: 'none',
            }}
            placeholder="Search items or run a command..."
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                onClose();
              } else if (e.key === 'ArrowDown') {
                e.preventDefault();
                setSelectedIndex((i) => Math.min(Math.max(0, entries.length - 1), i + 1));
              } else if (e.key === 'ArrowUp') {
                e.preventDefault();
                setSelectedIndex((i) => Math.max(0, i - 1));
              } else if (e.key === 'Enter' && entries[selectedIndex]) {
                e.preventDefault();
                void entries[selectedIndex]?.run();
              }
            }}
          />
          <button
            type="button"
            className="nc-icon-btn"
            aria-label="Close search"
            onClick={onClose}
          >
            <Icon name="close" size={16} />
          </button>
        </div>

        <div style={{ maxHeight: '55dvh', overflowY: 'auto', padding: '8px' }}>
          {loading && (
            <div className="nc-mono-meta" style={{ padding: '8px 10px' }}>
              Searching...
            </div>
          )}

          {entries.length === 0 && !loading ? (
            <div style={{ padding: '16px 10px', color: 'var(--nc-text-muted)' }}>
              No matching items or commands.
            </div>
          ) : (
            entries.map((entry, idx) => {
              const active = idx === selectedIndex;
              return (
                <button
                  key={entry.key}
                  type="button"
                  className="nc-btn nc-btn-ghost"
                  style={{
                    width: '100%',
                    justifyContent: 'space-between',
                    padding: '9px 10px',
                    background: active ? 'var(--nc-accent-soft)' : 'transparent',
                    color: active ? 'var(--nc-accent)' : 'var(--nc-text)',
                  }}
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={() => void entry.run()}
                >
                  <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {entry.label}
                  </span>
                  {entry.meta && <span className="nc-mono-meta">{entry.meta}</span>}
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
