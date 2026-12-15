import { useCallback, useEffect, useMemo, useRef, useState, type TouchEvent } from 'react';
import type { Item, UpdateItemInput } from '../sdk';
import { AdminPanel } from './AdminPanel';
import { api, formatBytes, type AuthUser } from './api';
import { AuthGate } from './AuthGate';
import { CommandPalette } from './CommandPalette';
import { Icon } from './icons';
import { PluginHost, type NotificationToast } from './pluginHost';
import { PluginSettings } from './PluginSettings';
import { PublicShareView } from './PublicShareView';
import { SettingsPanel } from './SettingsPanel';
import { ShareDialog } from './ShareDialog';
import { createSwipeStart, resolveSwipeDirection, type SwipeStart } from './swipe';
import { useTheme, useWorkspacePreferences } from './theme';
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
  const { theme, toggleTheme } = useTheme();
  const { prefs, updatePrefs } = useWorkspacePreferences();
  const [host] = useState(() => new PluginHost(builtInPlugins));
  const [, setVersion] = useState(0);
  const [authChecking, setAuthChecking] = useState(true);
  const [needsSetup, setNeedsSetup] = useState(false);
  const [user, setUser] = useState<AuthUser | null>(null);
  const [items, setItems] = useState<Item[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [workspaceSettingsOpen, setWorkspaceSettingsOpen] = useState(false);
  const [adminOpen, setAdminOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);
  const [leftDrawerOpen, setLeftDrawerOpen] = useState(false);
  const [desktopSidebarHidden, setDesktopSidebarHidden] = useState(false);
  const [rightDrawerOpen, setRightDrawerOpen] = useState(false);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [toasts, setToasts] = useState<NotificationToast[]>([]);
  const [loading, setLoading] = useState(true);
  const swipeStartRef = useRef<SwipeStart | null>(null);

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

      const params = new URLSearchParams(window.location.search);
      const pendingAction = params.get('action');
      if (pendingAction) {
        window.history.replaceState({}, '', window.location.pathname || '/');
        const scoped = host.createScopedHost('core-shell');
        if (pendingAction === 'search') {
          setPaletteOpen(true);
        } else if (pendingAction === 'daily-note') {
          const cmd = host.getCommands().find((c) => c.id === 'daily-notes.today');
          if (cmd) {
            await cmd.run({ host: scoped, activeItem: firstRoot ?? null });
          }
        } else if (pendingAction === 'new-note') {
          const reg = host.getItemType('note');
          const created = await scoped.items.create({
            type: 'note',
            title: reg?.defaultTitle ?? 'Untitled Note',
            content: reg?.defaultContent ?? { type: 'doc', content: [{ type: 'paragraph' }] },
          });
          setActiveId(created.id);
        }
      }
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
      onOpenItem: (id) => {
        setActiveId(id);
        setLeftDrawerOpen(false);
      },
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
    const unsubOpen = host.events.on('ui:open-item', ({ id }) => {
      setActiveId(id);
      setLeftDrawerOpen(false);
    });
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
      } else if (e.key === 'Escape') {
        setLeftDrawerOpen(false);
        setRightDrawerOpen(false);
        setConfirmDeleteId(null);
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
      setLeftDrawerOpen(false);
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
      setConfirmDeleteId(null);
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
      <div className="nc-loader-wrap" style={{ height: '100dvh' }} role="status" aria-live="polite">
        <div className="nc-spinner" />
        <span>Checking session...</span>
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
    const confirming = confirmDeleteId === item.id;

    return (
      <div
        key={item.id}
        className={`nc-nav-item ${selected ? 'nc-nav-item--active' : ''}`}
      >
        <button
          type="button"
          className="nc-nav-item-main"
          onClick={() => {
            setActiveId(item.id);
            setLeftDrawerOpen(false);
            setConfirmDeleteId(null);
          }}
        >
          <Icon name={reg?.icon ?? 'note'} size={15} />
          <span className="nc-nav-item-title">{item.title || 'Untitled'}</span>
        </button>

        {isOwner ? (
          confirming ? (
            <div style={{ display: 'flex', gap: '4px', flexShrink: 0 }}>
              <button
                type="button"
                className="nc-btn nc-btn-danger"
                style={{ padding: '2px 6px', minHeight: '26px', fontSize: '11px' }}
                aria-label={`Confirm delete ${item.title}`}
                onClick={() => void handleDeleteItem(item.id)}
              >
                Delete
              </button>
              <button
                type="button"
                className="nc-btn"
                style={{ padding: '2px 6px', minHeight: '26px', fontSize: '11px' }}
                onClick={() => setConfirmDeleteId(null)}
              >
                Cancel
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="nc-icon-btn"
              style={{ width: '28px', height: '28px' }}
              aria-label={`Delete ${item.title}`}
              onClick={() => setConfirmDeleteId(item.id)}
            >
              <Icon name="trash" size={14} />
            </button>
          )
        ) : (
          <span className="nc-pill">{item.access_role}</span>
        )}
      </div>
    );
  };

  const sidebarClasses = [
    'nc-sidebar',
    leftDrawerOpen ? 'nc-sidebar--open' : '',
    desktopSidebarHidden ? 'nc-sidebar--collapsed' : '',
  ]
    .filter(Boolean)
    .join(' ');

  const handleTouchStart = (e: TouchEvent<HTMLDivElement>) => {
    if (
      e.touches.length !== 1 ||
      settingsOpen ||
      workspaceSettingsOpen ||
      adminOpen ||
      shareOpen ||
      paletteOpen
    ) {
      swipeStartRef.current = null;
      return;
    }
    const touch = e.touches[0];
    if (!touch) return;
    swipeStartRef.current = createSwipeStart(
      touch.clientX,
      touch.clientY,
      window.innerWidth,
      e.target,
    );
  };

  const handleTouchEnd = (e: TouchEvent<HTMLDivElement>) => {
    const start = swipeStartRef.current;
    swipeStartRef.current = null;
    if (!start || e.changedTouches.length === 0) return;
    const touch = e.changedTouches[0];
    if (!touch) return;

    const dir = resolveSwipeDirection(start, touch.clientX, touch.clientY);
    if (!dir) return;

    if (window.innerWidth < 1024) {
      if (dir === 'right') {
        if (rightDrawerOpen) {
          setRightDrawerOpen(false);
        } else {
          setLeftDrawerOpen(true);
        }
      } else if (leftDrawerOpen) {
        setLeftDrawerOpen(false);
      } else {
        setRightDrawerOpen(true);
      }
    } else {
      setDesktopSidebarHidden(dir === 'left');
    }
  };

  return (
    <div
      className="nc-app"
      onTouchStart={handleTouchStart}
      onTouchEnd={handleTouchEnd}
    >
      {(leftDrawerOpen || rightDrawerOpen) && (
        <div
          className="nc-drawer-backdrop"
          aria-hidden="true"
          onClick={() => {
            setLeftDrawerOpen(false);
            setRightDrawerOpen(false);
          }}
        />
      )}

      {/* Left Navigation Sidebar / Mobile Drawer */}
      <aside className={sidebarClasses} aria-label="Workspace navigation">
        <div className="nc-sidebar-header">
          <div className="nc-brand">
            <Icon name="brand" size={22} />
            <span>NoteCraft</span>
          </div>
          <button
            type="button"
            className="nc-btn"
            style={{ padding: '4px 8px', fontSize: '12px' }}
            onClick={() => setPaletteOpen(true)}
          >
            <Icon name="search" size={13} />
            <span className="nc-mono-meta">Ctrl+K</span>
          </button>
        </div>

        <div className="nc-sidebar-section">
          <div className="nc-section-label">Create</div>
          <div className="nc-create-grid">
            {itemTypes.map((t) => (
              <button
                key={t.type}
                type="button"
                className="nc-btn"
                style={{ fontSize: '12px', padding: '6px 8px' }}
                onClick={() => void handleCreateItem(t.type)}
              >
                <Icon name={t.icon} size={14} />
                <span>{t.label}</span>
              </button>
            ))}
          </div>
        </div>

        {leftPanels.map((panel) => (
          <div key={panel.id} className="nc-sidebar-section">
            <div className="nc-section-label" style={{ marginBottom: '6px' }}>
              {panel.title}
            </div>
            <panel.Component activeItem={activeItem} host={scopedHost} />
          </div>
        ))}

        <nav className="nc-sidebar-scroll" aria-label="Workspace items">
          <div className="nc-section-label" style={{ marginBottom: '6px', paddingLeft: '4px' }}>
            My Workspace ({ownedItems.length})
          </div>
          {loading ? (
            <div className="nc-loader-wrap" style={{ minHeight: '90px', padding: '12px' }} role="status">
              <div className="nc-spinner" />
              <span>Loading workspace...</span>
            </div>
          ) : ownedItems.length === 0 ? (
            <div
              style={{
                color: 'var(--nc-text-muted)',
                padding: '6px 4px',
                fontSize: '13px',
                marginBottom: '10px',
              }}
            >
              No items yet. Create one above.
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '2px', marginBottom: '14px' }}>
              {ownedItems.map(renderSidebarRow)}
            </div>
          )}

          {sharedItems.length > 0 && (
            <>
              <div className="nc-section-label" style={{ marginBottom: '6px', paddingLeft: '4px' }}>
                Shared With Me ({sharedItems.length})
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: '2px' }}>
                {sharedItems.map(renderSidebarRow)}
              </div>
            </>
          )}
        </nav>

        <div className="nc-sidebar-footer">
          <div>
            <div
              style={{
                display: 'flex',
                justifyContent: 'space-between',
                marginBottom: '5px',
              }}
            >
              <span className="nc-section-label">Storage</span>
              <span className="nc-mono-meta">
                {formatBytes(user.used_bytes)} / {formatBytes(user.quota_bytes)}
              </span>
            </div>
            <div className="nc-quota-track">
              <div
                className={`nc-quota-fill ${quotaPct > 90 ? 'nc-quota-fill--warn' : ''}`}
                style={{ width: `${quotaPct}%` }}
              />
            </div>
          </div>

          <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
            <button
              type="button"
              className="nc-btn"
              style={{ flex: 1 }}
              onClick={() => {
                setWorkspaceSettingsOpen(true);
                setLeftDrawerOpen(false);
              }}
            >
              <Icon name="settings" size={14} />
              <span>Settings</span>
            </button>
            <button
              type="button"
              className="nc-btn"
              style={{ flex: 1 }}
              onClick={() => {
                setSettingsOpen(true);
                setLeftDrawerOpen(false);
              }}
            >
              <Icon name="plugins" size={14} />
              <span>Plugins ({enabledCount})</span>
            </button>
            {user.role === 'admin' && (
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                style={{ flex: 1 }}
                onClick={() => {
                  setAdminOpen(true);
                  setLeftDrawerOpen(false);
                }}
              >
                <Icon name="admin" size={14} />
                <span>Admin</span>
              </button>
            )}
          </div>

          <div
            style={{
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              gap: '8px',
            }}
          >
            <span className="nc-mono-meta">
              {user.username} ({user.role})
            </span>
            <button
              type="button"
              className="nc-btn nc-btn-ghost"
              style={{ padding: '4px 8px', fontSize: '12px' }}
              onClick={() => void handleLogout()}
            >
              <Icon name="signout" size={14} />
              <span>Sign out</span>
            </button>
          </div>
        </div>
      </aside>

      {/* Main Workspace */}
      <div className="nc-workspace">
        <header className="nc-topbar">
          <div className="nc-topbar-left">
            <button
              type="button"
              className="nc-icon-btn"
              aria-label="Toggle navigation sidebar"
              onClick={() => {
                if (window.innerWidth < 1024) {
                  setLeftDrawerOpen((v) => !v);
                } else {
                  setDesktopSidebarHidden((v) => !v);
                }
              }}
            >
              <Icon name="menu" size={18} />
            </button>

            {activeItem ? (
              <>
                <span className="nc-topbar-title">{activeItem.title || 'Untitled'}</span>
                <span className="nc-pill">
                  {(activeItem.access_role ?? 'owner') === 'owner'
                    ? 'Owner'
                    : `${activeItem.owner_username ?? 'Shared'} · ${
                        activeItem.access_role === 'edit' ? 'Edit' : 'View'
                      }`}
                </span>
              </>
            ) : (
              <span className="nc-topbar-title">Workspace</span>
            )}
          </div>

          <div className="nc-topbar-right">
            <button
              type="button"
              className="nc-icon-btn"
              aria-label="Open search and commands"
              onClick={() => setPaletteOpen(true)}
            >
              <Icon name="search" size={17} />
            </button>

            {activeItem && (activeItem.access_role ?? 'owner') === 'owner' && (
              <button
                type="button"
                className="nc-btn"
                style={{ padding: '6px 10px' }}
                onClick={() => setShareOpen(true)}
              >
                <Icon name="share" size={14} />
                <span>Share</span>
              </button>
            )}

            <button
              type="button"
              className="nc-icon-btn"
              aria-label="Workspace settings"
              onClick={() => setWorkspaceSettingsOpen(true)}
            >
              <Icon name="settings" size={17} />
            </button>

            <button
              type="button"
              className="nc-icon-btn"
              aria-label={`Switch to ${theme === 'dark' ? 'light' : 'dark'} theme`}
              onClick={toggleTheme}
            >
              <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={17} />
            </button>

            <button
              type="button"
              className="nc-icon-btn"
              aria-label="Toggle context panels"
              onClick={() => setRightDrawerOpen((v) => !v)}
            >
              <Icon name="panelRight" size={17} />
            </button>
          </div>
        </header>

        <main className="nc-main-pane">
          {!activeItem ? (
            <div className="nc-empty-state">
              <div className="nc-section-label">Plugin-first workspace</div>
              <h1 style={{ margin: 0, fontSize: '24px', letterSpacing: '-0.02em' }}>
                Select or create an item
              </h1>
              <p style={{ margin: 0, color: 'var(--nc-text-muted)', maxWidth: '42ch' }}>
                Start a note, sketch on an infinite whiteboard, or organize structured data.
              </p>
              <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap', justifyContent: 'center' }}>
                {itemTypes.map((t) => (
                  <button
                    key={t.type}
                    type="button"
                    className="nc-btn nc-btn-primary"
                    onClick={() => void handleCreateItem(t.type)}
                  >
                    <Icon name={t.icon} size={15} />
                    <span>New {t.label}</span>
                  </button>
                ))}
              </div>
            </div>
          ) : activeTypeReg ? (
            <activeTypeReg.Editor
              key={`${activeItem.id}-${isReadOnly ? 'ro' : 'rw'}`}
              item={activeItem}
              host={scopedHost}
              readOnly={isReadOnly}
              onChange={handleUpdateActive}
            />
          ) : (
            <div style={{ padding: '24px' }}>
              <div className="nc-section-label">Plugin missing or disabled</div>
              <h2 style={{ margin: '6px 0 10px 0' }}>{activeItem.title}</h2>
              <p style={{ color: 'var(--nc-text-muted)' }}>
                No active plugin handles item type <code>{activeItem.type}</code>. Enable its
                plugin to edit, or inspect raw JSON below:
              </p>
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                style={{ marginBottom: '14px' }}
                onClick={() => setSettingsOpen(true)}
              >
                Open plugin manager
              </button>
              <pre
                style={{
                  background: 'var(--nc-surface)',
                  border: '1px solid var(--nc-border)',
                  borderRadius: 'var(--nc-radius)',
                  padding: '14px',
                  overflowX: 'auto',
                }}
              >
                {JSON.stringify(activeItem, null, 2)}
              </pre>
            </div>
          )}
        </main>
      </div>

      {/* Right Context & Settings Drawer */}
      <aside
        className={`nc-right-drawer ${rightDrawerOpen ? 'nc-right-drawer--open' : ''}`}
        aria-label="Context panels"
      >
        {rightPanels.map((panel) => (
          <div key={panel.id}>
            <div className="nc-section-label" style={{ marginBottom: '8px' }}>
              {panel.title}
            </div>
            <panel.Component activeItem={activeItem} host={scopedHost} />
          </div>
        ))}

        <div style={{ marginTop: 'auto', borderTop: '1px solid var(--nc-border)', paddingTop: '12px' }}>
          <div className="nc-section-label" style={{ marginBottom: '8px' }}>
            Settings
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
            <button
              type="button"
              className="nc-btn nc-btn-primary"
              style={{ justifyContent: 'flex-start' }}
              onClick={() => {
                setWorkspaceSettingsOpen(true);
                setRightDrawerOpen(false);
              }}
            >
              <Icon name="settings" size={14} />
              <span>Settings & Password Reset</span>
            </button>
            <button
              type="button"
              className="nc-btn"
              style={{ justifyContent: 'flex-start' }}
              onClick={toggleTheme}
            >
              <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={14} />
              <span>Switch to {theme === 'dark' ? 'Light' : 'Dark'} theme</span>
            </button>
            <button
              type="button"
              className="nc-btn"
              style={{ justifyContent: 'flex-start' }}
              onClick={() => {
                setSettingsOpen(true);
                setRightDrawerOpen(false);
              }}
            >
              <Icon name="plugins" size={14} />
              <span>Plugins ({enabledCount})</span>
            </button>
            {user.role === 'admin' && (
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                style={{ justifyContent: 'flex-start' }}
                onClick={() => {
                  setAdminOpen(true);
                  setRightDrawerOpen(false);
                }}
              >
                <Icon name="admin" size={14} />
                <span>Admin Panel</span>
              </button>
            )}
            <button
              type="button"
              className="nc-btn"
              style={{ justifyContent: 'flex-start' }}
              onClick={() => {
                setPaletteOpen(true);
                setRightDrawerOpen(false);
              }}
            >
              <Icon name="search" size={14} />
              <span>Search & Commands</span>
            </button>
            <button
              type="button"
              className="nc-btn nc-btn-ghost"
              style={{ justifyContent: 'flex-start' }}
              onClick={() => void handleLogout()}
            >
              <Icon name="signout" size={14} />
              <span>Sign out ({user.username})</span>
            </button>
          </div>
        </div>
      </aside>

      {paletteOpen && (
        <CommandPalette
          host={host}
          activeItem={activeItem}
          onClose={() => setPaletteOpen(false)}
        />
      )}

      {settingsOpen && <PluginSettings host={host} onClose={() => setSettingsOpen(false)} />}

      {workspaceSettingsOpen && (
        <SettingsPanel
          user={user}
          theme={theme}
          onToggleTheme={toggleTheme}
          prefs={prefs}
          onUpdatePrefs={updatePrefs}
          onOpenPlugins={() => setSettingsOpen(true)}
          onOpenAdmin={user.role === 'admin' ? () => setAdminOpen(true) : undefined}
          onNotify={notify}
          onClose={() => setWorkspaceSettingsOpen(false)}
        />
      )}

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

      <div className="nc-toast-stack" aria-live="polite">
        {toasts.map((t) => (
          <div
            key={t.id}
            className="nc-toast"
            style={{
              borderColor:
                t.level === 'error'
                  ? 'var(--nc-danger)'
                  : t.level === 'success'
                    ? 'var(--nc-success)'
                    : 'var(--nc-border-strong)',
            }}
          >
            {t.message}
          </div>
        ))}
      </div>
    </div>
  );
}
