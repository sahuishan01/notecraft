import { useEffect, useMemo, useState } from 'react';
import type { Item, PluginHostAPI } from '../sdk';
import { api, type PublicSharedItemResponse } from './api';
import { PluginHost } from './pluginHost';
import { builtInPlugins } from '../plugins/registry';

interface PublicShareViewProps {
  token: string;
}

export function PublicShareView({ token }: PublicShareViewProps) {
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

  if (error) {
    return (
      <div style={{ padding: '48px', textAlign: 'center', color: 'var(--nc-text-muted)' }}>
        <div className="nc-mono-label">Public Share</div>
        <h2 style={{ color: 'var(--nc-text)' }}>Link unavailable or expired</h2>
        <p>{error}</p>
      </div>
    );
  }

  if (!item) {
    return (
      <div style={{ padding: '48px', textAlign: 'center', color: 'var(--nc-text-muted)' }}>
        Loading shared item...
      </div>
    );
  }

  const reg = host.getItemType(item.type);

  return (
    <div style={{ display: 'flex', flexDirection: 'column', height: '100vh' }}>
      <header
        style={{
          padding: '10px 18px',
          background: 'var(--nc-surface)',
          borderBottom: '1px solid var(--nc-border)',
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px' }}>
          <span className="nc-mono-label">NOTECRAFT · PUBLIC READ-ONLY SHARE</span>
        </div>
        <a className="nc-btn" href="/">
          Sign In
        </a>
      </header>
      <main style={{ flex: 1, overflowY: 'auto' }}>
        {reg ? (
          <reg.Editor
            item={item}
            host={readOnlyHost}
            readOnly={true}
            onChange={async () => item}
          />
        ) : (
          <pre style={{ padding: '24px' }}>{JSON.stringify(item, null, 2)}</pre>
        )}
      </main>
    </div>
  );
}
