import { useCallback, useEffect, useMemo, useState } from 'react';
import type { Item, UpdateItemInput } from '../sdk';
import { AdminPanel } from './AdminPanel';
import { api, formatBytes, type AuthUser } from './api';
import { AuthGate } from './AuthGate';
import { CommandPalette } from './CommandPalette';
import { PluginHost, type NotificationToast } from './pluginHost';
import { PluginSettings } from './PluginSettings';
import { PublicShareView } from './PublicShareView';
import { ShareDialog } from './ShareDialog';
import { builtInPlugins } from '../plugins/registry';

function getPublicShareToken(): string | null {
  const path = window.location.pathname;
  if (!path.startsWith('/share/')) return null;
  const token = path.slice('/share/'.length).split('/')[0]?.trim();
  return token || null;
}

export function Shell() {
  const publicToken = getPublicShareToken();
  if (publicToken) {
    return <PublicShareView token={publicToken} />;
  }

  return <AuthenticatedShell />;
}

function AuthenticatedShell() {
  const [host] = useState(() => new PluginHost(builtInPlugins));
  const [, setVersion] = useState(0);
  const [authChecking, setAuthChecking] = useState(true);
  const [needsSetup, setNeedsSetup] = useState(false);
  const [user, setUser] = useState<AuthUser | null>(null);
  const [items, setItems] = useState<Item[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [adminOpen, setAdminOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);
  const [toasts, setToasts] = useState<NotificationToast[]>([]);
  const [loading, setLoading] = useState(true);

  const notify = useCallback((message: string, level: 'info' | 'success' | 'error' = 'info') => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    setToasts((prev) => [...prev, { id, message, level }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3200);
  }, []);

  const refreshUserQuota = useCallback(async () => {
    try {
      const me = await api.auth.me();
      if (me.authenticated && me.user) {
        setUser(me.user);
      }
    } catch {
      // ignore background refresh error
    }
  }, []);

  const loadWorkspace = useCallback(async () => {
    setLoading(true);
    try {
      const [remotePlugins, fetchedItems] = await Promise.all([
        api.plugins.list(),
        api.items.list(),
      ]);
      host.initAll(remotePlugins);
      setItems(fetchedItems);
      const firstRoot = fetchedItems.find((i) => i.type !== 'record');
      if (firstRoot) setActiveId(firstRoot.id);
    } catch (err) {
      notify(`Init failed: ${(err as Error).message}`, 'error');
      host.initAll([]);
    } finally {
      setLoading(false);
    }
  }, [host, notify]);

  useEffect(() => {
    host.setUIHandlers({
      onNotify: notify,
      onOpenItem: (id) => setActiveId(id),
    });

    const unsubHost = host.subscribe(() => setVersion((v) => v + 1));
    const unsubCreated = host.events.on('item:created', ({ item }) => {
      setItems((prev) => (prev.some((i) => i.id === item.id) ? prev : [item, ...prev]));
      void refreshUserQuota();
    });
    const unsubUpdated = host.events.on('item:updated', ({ item }) => {
      setItems((prev) => prev.map((i) => (i.id === item.id ? item : i)));
      void refreshUserQuota();
    });
    const unsubDeleted = host.events.on('item:deleted', ({ id }) => {
      setItems((prev) => prev.filter((i) => i.id !== id));
      setActiveId((curr) => (curr === id ? null : curr));
      void refreshUserQuota();
    });
    const unsubOpen = host.events.on('ui:open-item', ({ id }) => setActiveId(id));
    const unsubPalette = host.events.on('ui:open-command-palette', () => setPaletteOpen(true));
    const onUnauthorized = () => {
      setUser(null);
      setNeedsSetup(false);
    };
    window.addEventListener('notecraft:unauthorized', onUnauthorized);

    (async () => {
      try {
        const me = await api.auth.me();
        setNeedsSetup(me.needs_setup);
        if (me.authenticated && me.user) {
          setUser(me.user);
          await loadWorkspace();
        }
      } catch (err) {
        notify(`Auth check failed: ${(err as Error).message}`, 'error');
      } finally {
        setAuthChecking(false);
      }
    })();

    return () => {
      unsubHost();
      unsubCreated();
      unsubUpdated();
      unsubDeleted();
      unsubOpen();
      unsubPalette();
      window.removeEventListener('notecraft:unauthorized', onUnauthorized);
    };
  }, [host, loadWorkspace, notify, refreshUserQuota]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((open) => !open);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const scopedHost = useMemo(() => host.createScopedHost('core-shell'), [host]);
  const itemTypes = host.getItemTypes();
  const leftPanels = host.getPanels('left');
  const rightPanels = host.getPanels('right');
  const rootItems = items.filter((i) => i.type !== 'record');
  const ownedItems = rootItems.filter((i) => (i.access_role ?? 'owner') === 'owner');
  const sharedItems = rootItems.filter((i) => (i.access_role ?? 'owner') !== 'owner');
  const activeItem = items.find((i) => i.id === activeId) ?? null;
  const activeTypeReg = activeItem ? host.getItemType(activeItem.type) : undefined;
  const isReadOnly = activeItem?.access_role === 'view';
  const enabledCount = host.getPluginList().filter((p) => p.enabled).length;

  const handleCreateItem = async (type: string) => {
    const reg = host.getItemType(type);
    try {
      const created = await scopedHost.items.create({
        type,
        title: reg?.defaultTitle ?? `New ${type}`,
        content: reg?.defaultContent ?? {},
      });
      setActiveId(created.id);
    } catch (err) {
      notify((err as Error).message, 'error');
    }
  };

  const handleUpdateActive = async (patch: UpdateItemInput): Promise<Item> => {
    if (!activeItem) throw new Error('No active item');
    if (activeItem.access_role === 'view') {
      throw new Error('Read-only shared item');
    }
    try {
      return await scopedHost.items.update(activeItem.id, patch);
    } catch (err) {
      notify((err as Error).message, 'error');
      throw err;
    }
  };

  const handleDeleteItem = async (id: string) => {
    try {
      await scopedHost.items.remove(id);
    } catch (err) {
      notify((err as Error).message, 'error');
    }
  };

  const handleLogout = async () => {
    await api.auth.logout();
    setUser(null);
    setItems([]);
    setActiveId(null);
    setNeedsSetup(false);
  };

  if (authChecking) {
    return (
      <div
        style={{
          minHeight: '100vh',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          color: 'var(--nc-text-muted)',
        }}
      >
        Checking session...
      </div>
    );
  }

  if (!user) {
    return (
      <AuthGate
        needsSetup={needsSetup}
        onAuthenticated={(authedUser) => {
          setUser(authedUser);
          setNeedsSetup(false);
          void loadWorkspace();
        }}
      />
    );
  }

  const quotaPct = Math.min(
    100,
    Math.round((user.used_bytes / Math.max(1, user.quota_bytes)) * 100),
  );

  const renderSidebarRow = (item: Item) => {
    const reg = host.getItemType(item.type);
    const selected = item.id === activeId;
    const isOwner = (item.access_role ?? 'owner') === 'owner';
    return (
      <div
        key={item.id}
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          padding: '6px 8px',
          borderRadius: 'var(--nc-radius)',
          background: selected ? 'var(--nc-accent-soft)' : 'transparent',
          cursor: 'pointer',
          gap: '6px',
        }}
        onClick={() => setActiveId(item.id)}
      >
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: '6px',
            overflow: 'hidden',
            textOverflow: 'ellipsis',
            whiteSpace: 'nowrap',
          }}
        >
          <span>{reg?.icon ?? '📄'}</span>
          <span
            style={{
              overflow: 'hidden',
              textOverflow: 'ellipsis',
              color: selected ? 'var(--nc-accent)' : 'var(--nc-text)',
            }}
          >
            {item.title || 'Untitled'}
          </span>
        </div>
        {isOwner ? (
          <button
            aria-label={`Delete ${item.title}`}
            style={{
              background: 'transparent',
              border: 'none',
              color: 'var(--nc-text-muted)',
              cursor: 'pointer',
              fontSize: '12px',
            }}
            onClick={(e) => {
              e.stopPropagation();
              void handleDeleteItem(item.id);
            }}
          >
            ×
          </button>
        ) : (
          <span className="nc-mono-label" style={{ flexShrink: 0 }}>
            {item.access_role?.toUpperCase()}
          </span>
        )}
      </div>
    );
  };

  return (
    <div style={{ display: 'flex', height: '100vh', overflow: 'hidden' }}>
      {/* Left Sidebar */}
      <aside
        style={{
          width: '268px',
          minWidth: '268px',
          background: 'var(--nc-surface)',
          borderRight: '1px solid var(--nc-border)',
          display: 'flex',
          flexDirection: 'column',
        }}
      >
        <div
          style={{
            padding: '12px 14px',
            borderBottom: '1px solid var(--nc-border)',
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
          }}
        >
          <span className="nc-mono-label" style={{ color: 'var(--nc-text) !important' }}>
            NOTECRAFT
          </span>
          <button
            className="nc-btn"
            style={{ padding: '4px 8px', fontSize: '12px' }}
            onClick={() => setPaletteOpen(true)}
          >
            Ctrl+K
          </button>
        </div>

        <div style={{ padding: '10px', borderBottom: '1px solid var(--nc-border)' }}>
          <div className="nc-mono-label" style={{ marginBottom: '6px' }}>
            Create
          </div>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px' }}>
            {itemTypes.map((t) => (
              <button
                key={t.type}
                className="nc-btn"
                style={{ fontSize: '12px', padding: '4px 8px' }}
                onClick={() => handleCreateItem(t.type)}
              >
                <span>{t.icon}</span>
                <span>{t.label}</span>
              </button>
            ))}
          </div>
        </div>

        {leftPanels.map((panel) => (
          <div
            key={panel.id}
            style={{ padding: '10px', borderBottom: '1px solid var(--nc-border)' }}
          >
            <div className="nc-mono-label" style={{ marginBottom: '6px' }}>
              {panel.title}
            </div>
            <panel.Component activeItem={activeItem} host={scopedHost} />
          </div>
        ))}

        <div style={{ flex: 1, overflowY: 'auto', padding: '10px' }}>
          <div className="nc-mono-label" style={{ marginBottom: '6px' }}>
            My Workspace ({ownedItems.length})
          </div>
          {loading ? (
            <div style={{ color: 'var(--nc-text-muted)', fontSize: '13px' }}>Loading...</div>
          ) : ownedItems.length === 0 ? (
            <div style={{ color: 'var(--nc-text-muted)', fontSize: '13px', marginBottom: '12px' }}>
              No items yet. Create one above.
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '3px', marginBottom: '14px' }}>
              {ownedItems.map(renderSidebarRow)}
            </div>
          )}

          {sharedItems.length > 0 && (
            <>
              <div className="nc-mono-label" style={{ marginBottom: '6px' }}>
                Shared With Me ({sharedItems.length})
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: '3px' }}>
                {sharedItems.map(renderSidebarRow)}
              </div>
            </>
          )}
        </div>

        <div
          style={{
            padding: '10px 12px',
            borderTop: '1px solid var(--nc-border)',
            display: 'flex',
            flexDirection: 'column',
            gap: '8px',
          }}
        >
          {/* Storage Quota Bar */}
          <div>
            <div
              style={{
                display: 'flex',
                justifyContent: 'space-between',
                fontSize: '11px',
                marginBottom: '4px',
              }}
            >
              <span className="nc-mono-label">Storage</span>
              <span className="nc-mono-label">
                {formatBytes(user.used_bytes)} / {formatBytes(user.quota_bytes)}
              </span>
            </div>
            <div
              style={{
                height: '5px',
                background: 'var(--nc-bg)',
                borderRadius: '4px',
                overflow: 'hidden',
              }}
            >
              <div
                style={{
                  width: `${quotaPct}%`,
                  height: '100%',
                  background: quotaPct > 90 ? 'var(--nc-danger)' : 'var(--nc-accent)',
                }}
              />
            </div>
          </div>

          <button
            className="nc-btn"
            style={{ width: '100%', justifyContent: 'center' }}
            onClick={() => setSettingsOpen(true)}
          >
            Plugins ({enabledCount} active)
          </button>

          {user.role === 'admin' && (
            <button
              className="nc-btn nc-btn-primary"
              style={{ width: '100%', justifyContent: 'center' }}
              onClick={() => setAdminOpen(true)}
            >
              Admin Panel
            </button>
          )}

          <div
            style={{
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              gap: '8px',
            }}
          >
            <span className="nc-mono-label">
              {user.username} ({user.role})
            </span>
            <button
              className="nc-btn"
              style={{ padding: '4px 8px', fontSize: '12px' }}
              onClick={() => void handleLogout()}
            >
              Sign out
            </button>
          </div>
        </div>
      </aside>

      {/* Main Editor Pane */}
      <main style={{ flex: 1, display: 'flex', flexDirection: 'column', overflow: 'hidden' }}>
        {activeItem && (
          <div
            style={{
              padding: '8px 16px',
              background: 'var(--nc-surface)',
              borderBottom: '1px solid var(--nc-border)',
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              gap: '12px',
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
              <span className="nc-mono-label">
                {(activeItem.access_role ?? 'owner') === 'owner'
                  ? 'Owner'
                  : `Shared by ${activeItem.owner_username ?? 'unknown'} · ${
                      activeItem.access_role === 'edit' ? 'Can Edit' : 'View Only'
                    }`}
              </span>
            </div>
            {(activeItem.access_role ?? 'owner') === 'owner' && (
              <button
                className="nc-btn"
                style={{ padding: '4px 10px', fontSize: '12px' }}
                onClick={() => setShareOpen(true)}
              >
                Share
              </button>
            )}
          </div>
        )}

        {!activeItem ? (
          <div
            style={{
              flex: 1,
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              justifyContent: 'center',
              gap: '12px',
              color: 'var(--nc-text-muted)',
            }}
          >
            <div className="nc-mono-label">Plugin-First Workspace</div>
            <h1 style={{ margin: 0, color: 'var(--nc-text)', fontSize: '22px' }}>
              Select or create an item
            </h1>
            <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
              {itemTypes.map((t) => (
                <button
                  key={t.type}
                  className="nc-btn nc-btn-primary"
                  onClick={() => handleCreateItem(t.type)}
                >
                  {t.icon} New {t.label}
                </button>
              ))}
            </div>
          </div>
        ) : activeTypeReg ? (
          <div style={{ flex: 1, overflowY: 'auto', display: 'flex', flexDirection: 'column' }}>
            <activeTypeReg.Editor
              key={`${activeItem.id}-${isReadOnly ? 'ro' : 'rw'}`}
              item={activeItem}
              host={scopedHost}
              readOnly={isReadOnly}
              onChange={handleUpdateActive}
            />
          </div>
        ) : (
          <div style={{ padding: '24px', overflowY: 'auto' }}>
            <div className="nc-mono-label">Plugin Missing / Disabled</div>
            <h2 style={{ margin: '6px 0 12px 0' }}>{activeItem.title}</h2>
            <p style={{ color: 'var(--nc-text-muted)' }}>
              No active plugin handles item type <code>{activeItem.type}</code>. Enable its plugin
              to edit, or inspect raw JSON below:
            </p>
            <button
              className="nc-btn nc-btn-primary"
              style={{ marginBottom: '12px' }}
              onClick={() => setSettingsOpen(true)}
            >
              Open Plugin Manager
            </button>
            <pre
              style={{
                background: 'var(--nc-surface)',
                border: '1px solid var(--nc-border)',
                borderRadius: 'var(--nc-radius)',
                padding: '12px',
                overflowX: 'auto',
              }}
            >
              {JSON.stringify(activeItem, null, 2)}
            </pre>
          </div>
        )}
      </main>

      {/* Right Sidebar */}
      {rightPanels.length > 0 && (
        <aside
          style={{
            width: '260px',
            minWidth: '260px',
            background: 'var(--nc-surface)',
            borderLeft: '1px solid var(--nc-border)',
            overflowY: 'auto',
            padding: '12px',
            display: 'flex',
            flexDirection: 'column',
            gap: '16px',
          }}
        >
          {rightPanels.map((panel) => (
            <div key={panel.id}>
              <div className="nc-mono-label" style={{ marginBottom: '8px' }}>
                {panel.title}
              </div>
              <panel.Component activeItem={activeItem} host={scopedHost} />
            </div>
          ))}
        </aside>
      )}

      {paletteOpen && (
        <CommandPalette
          host={host}
          activeItem={activeItem}
          onClose={() => setPaletteOpen(false)}
        />
      )}

      {settingsOpen && <PluginSettings host={host} onClose={() => setSettingsOpen(false)} />}

      {adminOpen && user.role === 'admin' && (
        <AdminPanel
          currentUser={user}
          onClose={() => setAdminOpen(false)}
          onNotify={notify}
          onQuotaChanged={() => void refreshUserQuota()}
        />
      )}

      {shareOpen && activeItem && (
        <ShareDialog
          item={activeItem}
          onClose={() => setShareOpen(false)}
          onNotify={notify}
        />
      )}

      {/* Notifications */}
      <div
        style={{
          position: 'fixed',
          bottom: '16px',
          right: '16px',
          display: 'flex',
          flexDirection: 'column',
          gap: '8px',
          zIndex: 1100,
        }}
      >
        {toasts.map((t) => (
          <div
            key={t.id}
            style={{
              background: 'var(--nc-surface-2)',
              border: `1px solid ${
                t.level === 'error'
                  ? 'var(--nc-danger)'
                  : t.level === 'success'
                    ? 'var(--nc-success)'
                    : 'var(--nc-border)'
              }`,
              borderRadius: 'var(--nc-radius)',
              padding: '8px 12px',
              fontSize: '13px',
            }}
          >
            {t.message}
          </div>
        ))}
      </div>
    </div>
  );
}
