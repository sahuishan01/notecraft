import { useEffect, useMemo, useState } from 'react';
import type { Item, PluginHostAPI } from '../sdk';
import { api, type PublicSharedItemResponse } from './api';
import { Icon } from './icons';
import { PluginHost } from './pluginHost';
import { useTheme } from './theme';
import { builtInPlugins } from '../plugins/registry';

interface PublicShareViewProps {
  token: string;
}

export function PublicShareView({ token }: PublicShareViewProps) {
  const { theme, toggleTheme } = useTheme();
  const [host] = useState(() => {
    const h = new PluginHost(builtInPlugins);
    h.initAll([]);
    return h;
  });
  const [data, setData] = useState<PublicSharedItemResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api.publicShare
      .get(token)
      .then((res) => {
        if (!cancelled) setData(res);
      })
      .catch((err) => {
        if (!cancelled) setError((err as Error).message);
      });
    return () => {
      cancelled = true;
    };
  }, [token]);

  const item: Item | null = useMemo(() => {
    if (!data) return null;
    return {
      id: data.id,
      type: data.type,
      title: data.title,
      parent_id: null,
      properties: data.properties,
      content: data.content,
      search_text: '',
      sort_order: 0,
      is_archived: false,
      created_at: data.created_at,
      updated_at: data.updated_at,
      access_role: 'view',
    };
  }, [data]);

  const readOnlyHost: PluginHostAPI = useMemo(() => {
    const scopedRecords: Item[] = (data?.records ?? []).map((r) => ({
      id: r.id,
      type: r.type,
      title: r.title,
      parent_id: data?.id ?? null,
      properties: r.properties,
      content: r.content,
      search_text: '',
      sort_order: 0,
      is_archived: false,
      created_at: r.created_at,
      updated_at: r.updated_at,
      access_role: 'view',
    }));

    return {
      items: {
        list: async (params) => {
          if (params?.type === 'record' && params.parent_id === data?.id) {
            return scopedRecords;
          }
          return [];
        },
        get: async () => {
          throw new Error('Read-only anonymous share');
        },
        create: async () => {
          throw new Error('Read-only anonymous share');
        },
        update: async () => {
          throw new Error('Read-only anonymous share');
        },
        remove: async () => {
          throw new Error('Read-only anonymous share');
        },
        setLinks: async () => {},
        getBacklinks: async () => [],
      },
      kv: {
        get: async () => null,
        set: async () => {},
      },
      ui: {
        openItem: () => {},
        notify: () => {},
      },
      events: {
        on: () => () => {},
        emit: () => {},
      },
      registerItemType: () => {},
      registerPanel: () => {},
      registerCommand: () => {},
      registerSearchProvider: () => {},
    };
  }, [data]);

  return (
    <div className="nc-workspace" style={{ height: '100dvh' }}>
      <header className="nc-topbar">
        <div className="nc-topbar-left">
          <Icon name="lock" size={16} style={{ color: 'var(--nc-text-muted)' }} />
          <span className="nc-topbar-title">
            {item ? item.title : 'NoteCraft Public Share'}
          </span>
          <span className="nc-pill">Read-only</span>
        </div>
        <div className="nc-topbar-right">
          <button
            type="button"
            className="nc-icon-btn"
            aria-label={`Switch to ${theme === 'dark' ? 'light' : 'dark'} theme`}
            onClick={toggleTheme}
          >
            <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={17} />
          </button>
          <a className="nc-btn" href="/">
            Sign in
          </a>
        </div>
      </header>

      <main className="nc-main-pane">
        {error ? (
          <div className="nc-empty-state">
            <h2 style={{ margin: 0 }}>Link unavailable or expired</h2>
            <p style={{ margin: 0, color: 'var(--nc-text-muted)' }}>{error}</p>
          </div>
        ) : !item ? (
          <div className="nc-empty-state">
            <div style={{ color: 'var(--nc-text-muted)' }}>Loading shared item...</div>
          </div>
        ) : (() => {
            const reg = host.getItemType(item.type);
            return reg ? (
              <reg.Editor
                item={item}
                host={readOnlyHost}
                readOnly={true}
                onChange={async () => item}
              />
            ) : (
              <pre style={{ padding: '24px' }}>{JSON.stringify(item, null, 2)}</pre>
            );
          })()}
      </main>
    </div>
  );
}
