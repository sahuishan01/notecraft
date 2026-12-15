import { useEffect, useState } from 'react';
import type { CommandRegistration, Item, SearchResult } from '../sdk';
import type { PluginHost } from './pluginHost';

interface CommandPaletteProps {
  host: PluginHost;
  activeItem: Item | null;
  onClose: () => void;
}

export function CommandPalette({ host, activeItem, onClose }: CommandPaletteProps) {
  const [query, setQuery] = useState('');
  const [searchResults, setSearchResults] = useState<SearchResult[]>([]);
  const [loading, setLoading] = useState(false);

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
        }
      } catch {
        if (!cancelled) setSearchResults([]);
      } finally {
        if (!cancelled) setLoading(false);
      }
    }, 150);

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [query, host]);

  return (
    <div
      style={{
        position: 'fixed',
        inset: 0,
        background: 'rgba(0,0,0,0.6)',
        display: 'flex',
        justifyContent: 'center',
        alignItems: 'flex-start',
        paddingTop: '12vh',
        zIndex: 1000,
      }}
      onClick={onClose}
    >
      <div
        style={{
          width: 'min(600px, 92vw)',
          background: 'var(--nc-surface)',
          border: '1px solid var(--nc-border)',
          borderRadius: '10px',
          overflow: 'hidden',
          boxShadow: '0 20px 50px rgba(0,0,0,0.45)',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ padding: '12px', borderBottom: '1px solid var(--nc-border)' }}>
          <input
            autoFocus
            className="nc-input"
            style={{ width: '100%', fontSize: '14px', padding: '8px 10px' }}
            placeholder="Search items or run a command..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Escape') onClose();
            }}
          />
        </div>

        <div style={{ maxHeight: '55vh', overflowY: 'auto', padding: '8px' }}>
          {loading && (
            <div className="nc-mono-label" style={{ padding: '8px' }}>
              Searching...
            </div>
          )}

          {searchResults.length > 0 && (
            <div style={{ marginBottom: '10px' }}>
              <div className="nc-mono-label" style={{ padding: '4px 8px' }}>
                Items
              </div>
              {searchResults.map((res) => (
                <button
                  key={res.id}
                  className="nc-btn"
                  style={{
                    width: '100%',
                    justifyContent: 'space-between',
                    border: 'none',
                    background: 'transparent',
                    textAlign: 'left',
                    padding: '8px',
                  }}
                  onClick={() => {
                    res.onSelect();
                    onClose();
                  }}
                >
                  <span>{res.title}</span>
                  {res.subtitle && <span className="nc-mono-label">{res.subtitle}</span>}
                </button>
              ))}
            </div>
          )}

          <div>
            <div className="nc-mono-label" style={{ padding: '4px 8px' }}>
              Commands ({commands.length})
            </div>
            {commands.length === 0 ? (
              <div style={{ padding: '8px', color: 'var(--nc-text-muted)' }}>
                No matching commands.
              </div>
            ) : (
              commands.map((cmd) => (
                <button
                  key={cmd.id}
                  className="nc-btn"
                  style={{
                    width: '100%',
                    justifyContent: 'space-between',
                    border: 'none',
                    background: 'transparent',
                    textAlign: 'left',
                    padding: '8px',
                  }}
                  onClick={async () => {
                    onClose();
                    await cmd.run({ activeItem, host: scopedHost });
                  }}
                >
                  <span>{cmd.label}</span>
                  {cmd.shortcut && <span className="nc-mono-label">{cmd.shortcut}</span>}
                </button>
              ))
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
