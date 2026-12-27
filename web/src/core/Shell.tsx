import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode, type TouchEvent } from 'react';
import type { Item, UpdateItemInput } from '../sdk';
import { api, formatBytes, setDesktopToken, type AuthUser, type WorkspaceLockStatus } from './api';
import { getAndroidBridge } from './androidBridge';
import {
  getDesktopAutoSession,
  getDesktopSyncStatus,
  getDesktopUpdateStatus,
  isTauriDesktop,
  popOutDesktopNote,
  toggleDesktopBubble,
  type DesktopSyncStatus,
  type DesktopUpdateStatus,
} from './desktopBridge';
import { DesktopSyncModal } from './DesktopSyncModal';
import { AuthGate } from './AuthGate';
import { CommandPalette } from './CommandPalette';
import { FolderView } from './FolderView';
import {
  buildItemMap,
  buildTagHierarchy,
  buildWorkspaceTree,
  getItemAncestors,
  getItemTags,
  isContainerType,
  isDescendantOf,
  type FolderTreeNode,
  type TagTreeNode,
} from './hierarchy';
import {
  extractPlainSearchText,
  extractUnlockedTasks,
  toggleTaskInTipTapContent,
  type ExtractedTask,
} from './tasks';
import { Icon } from './icons';
import { OrganizeModal } from './OrganizeModal';
import { PluginHost, type NotificationToast } from './pluginHost';
import { PublicShareView } from './PublicShareView';
import { QuickActionFab } from './QuickActionFab';
import { SettingsPanel, type SettingsTab } from './SettingsPanel';
import { ShareDialog } from './ShareDialog';
import { DrawerDragTracker } from './swipe';
import { useTheme, useWorkspacePreferences } from './theme';
import { useAutoReloadOnWebUpdate } from './webUpdater';
import { builtInPlugins } from '../plugins/registry';

const ACTIVE_WORKSPACE_STORAGE_KEY = 'notecraft-active-workspace';

function getWorkspaceIdForItem(itemsById: Map<string, Item>, item: Item | null): string | null {
  if (!item) return null;
  let cursor: Item | undefined = item;
  const visited = new Set<string>();
  for (let i = 0; i < 32 && cursor; i++) {
    if (cursor.type === 'workspace') return cursor.id;
    if (!cursor.parent_id || visited.has(cursor.id)) break;
    visited.add(cursor.id);
    cursor = itemsById.get(cursor.parent_id);
  }
  return null;
}

function getPublicShareToken(): string | null {
  const path = window.location.pathname;
  if (!path.startsWith('/share/')) return null;
  const token = path.slice('/share/'.length).split('/')[0]?.trim();
  return token || null;
}

export function Shell() {
  useAutoReloadOnWebUpdate();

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
  const [settingsTab, setSettingsTab] = useState<SettingsTab | null>(null);
  const [shareOpen, setShareOpen] = useState(false);
  const [leftDrawerOpen, setLeftDrawerOpen] = useState(false);
  const [desktopSidebarHidden, setDesktopSidebarHidden] = useState(false);
  const [rightDrawerOpen, setRightDrawerOpen] = useState(false);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [fabOpen, setFabOpen] = useState(false);
  const [activeWorkspaceId, setActiveWorkspaceId] = useState<string | 'all'>(() => {
    try {
      return localStorage.getItem(ACTIVE_WORKSPACE_STORAGE_KEY) || 'all';
    } catch {
      return 'all';
    }
  });
  const [navMode, setNavMode] = useState<'folders' | 'tags' | 'tasks'>('folders');
  const [taskFilter, setTaskFilter] = useState<'open' | 'all'>('open');
  const [taskQuery, setTaskQuery] = useState('');
  const [collapsedIds, setCollapsedIds] = useState<Set<string>>(() => new Set());
  const [creatingWorkspace, setCreatingWorkspace] = useState(false);
  const [workspaceDraft, setWorkspaceDraft] = useState('');
  const [workspaceLocks, setWorkspaceLocks] = useState<Record<string, WorkspaceLockStatus>>({});
  const [organizeItemId, setOrganizeItemId] = useState<string | null>(null);
  const [dragOverId, setDragOverId] = useState<string | 'root' | null>(null);
  const [toasts, setToasts] = useState<NotificationToast[]>([]);
  const [loading, setLoading] = useState(true);
  const [openedNoteIds, setOpenedNoteIds] = useState<string[]>([]);
  const [desktopSync, setDesktopSync] = useState<DesktopSyncStatus | null>(null);
  const [desktopUpdate, setDesktopUpdate] = useState<DesktopUpdateStatus | null>(null);
  const [syncModalOpen, setSyncModalOpen] = useState(false);
  const dragTrackerRef = useRef<DrawerDragTracker | null>(null);
  const leftDrawerRef = useRef<HTMLElement | null>(null);
  const rightDrawerRef = useRef<HTMLElement | null>(null);
  const backdropRef = useRef<HTMLDivElement | null>(null);
  const activeWorkspaceRef = useRef<string | 'all'>(activeWorkspaceId);
  const activeItemRef = useRef<Item | null>(null);
  const resolveTargetWorkspaceRef = useRef<() => string | null>(() => null);
  const resolveDefaultParentRef = useRef<(type: string) => string | null>(() => null);
  activeWorkspaceRef.current = activeWorkspaceId;

  if (!dragTrackerRef.current) {
    dragTrackerRef.current = new DrawerDragTracker();
  }

  useEffect(() => {
    if (!isTauriDesktop()) return;
    let cancelled = false;
    const params = new URLSearchParams(window.location.search);
    const popoutId = params.get('popout')?.trim();
    const isBubble = params.get('bubble') === '1';
    if (popoutId) {
      setActiveId(popoutId);
      setDesktopSidebarHidden(true);
    } else if (isBubble) {
      setDesktopSidebarHidden(true);
    }
    const refresh = async () => {
      try {
        const [next, upd] = await Promise.all([
          getDesktopSyncStatus(),
          getDesktopUpdateStatus(),
        ]);
        if (!cancelled && next) setDesktopSync(next);
        if (!cancelled && upd) setDesktopUpdate(upd);
      } catch {
        // ignore transient IPC errors
      }
    };
    void refresh();
    const timer = setInterval(() => void refresh(), 12_000);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, []);

  const notify = useCallback((message: string, level: 'info' | 'success' | 'error' = 'info') => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    setToasts((prev) => [...prev, { id, message, level }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3200);
  }, []);

  const runShortcutAction = useCallback(
    async (
      rawAction: string | null | undefined,
      fallbackItem: Item | null,
      overrideWorkspaceId?: string | null,
    ) => {
      const action = rawAction?.trim().toLowerCase();
      if (!action) return;
      const scoped = host.createScopedHost('core-shell');
      const wsFromRef =
        activeWorkspaceRef.current !== 'all' ? activeWorkspaceRef.current : null;
      const targetWs = overrideWorkspaceId ?? wsFromRef ?? resolveTargetWorkspaceRef.current();
      const defaultParent = overrideWorkspaceId ?? resolveDefaultParentRef.current('note') ?? targetWs;
      if (action === 'open') {
        setPaletteOpen(false);
        return;
      }
      if (action === 'search') {
        setPaletteOpen(true);
        return;
      }
      if (action === 'tags') {
        setNavMode('tags');
        setDesktopSidebarHidden(false);
        setLeftDrawerOpen(true);
        return;
      }
      if (action === 'daily-note') {
        const cmd = host.getCommands().find((c) => c.id === 'daily-notes.today');
        if (cmd) {
          await cmd.run({ host: scoped, activeItem: fallbackItem ?? activeItemRef.current });
        }
        setLeftDrawerOpen(false);
        return;
      }
      if (action === 'new-folder') {
        const created = await scoped.items.create({
          type: 'folder',
          title: 'New Folder',
          parent_id: defaultParent ?? targetWs ?? undefined,
          content: {},
          search_text: 'New Folder',
        });
        setActiveId(created.id);
        setLeftDrawerOpen(false);
        return;
      }
      const typeMap: Record<string, { type: string; fallbackTitle: string; fallbackContent: Record<string, unknown> }> = {
        'new-note': {
          type: 'note',
          fallbackTitle: 'Untitled Note',
          fallbackContent: { type: 'doc', content: [{ type: 'paragraph' }] },
        },
        'new-board': {
          type: 'board',
          fallbackTitle: 'Untitled Board',
          fallbackContent: { elements: [], appState: {} },
        },
        'new-database': {
          type: 'database',
          fallbackTitle: 'Untitled Database',
          fallbackContent: { columns: [] },
        },
      };
      const target = typeMap[action];
      if (!target) return;
      const reg = host.getItemType(target.type);
      const created = await scoped.items.create({
        type: target.type,
        title: reg?.defaultTitle ?? target.fallbackTitle,
        parent_id: defaultParent ?? undefined,
        content: reg?.defaultContent ?? target.fallbackContent,
      });
      setActiveId(created.id);
      setLeftDrawerOpen(false);
    },
    [host],
  );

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

  const applyWorkspaceLocks = useCallback((list: WorkspaceLockStatus[]) => {
    const map: Record<string, WorkspaceLockStatus> = {};
    for (const entry of list) {
      map[entry.workspace_id] = entry;
    }
    setWorkspaceLocks(map);
  }, []);

  const loadWorkspace = useCallback(async (preferredActiveId?: unknown) => {
    setLoading(true);
    try {
      const [remotePlugins, fetchedItems, fetchedLocks] = await Promise.all([
        api.plugins.list(),
        api.items.list(),
        api.workspaces.locks().catch(() => [] as WorkspaceLockStatus[]),
      ]);
      host.initAll(remotePlugins);
      setItems(fetchedItems);
      applyWorkspaceLocks(fetchedLocks);
      const firstRoot =
        fetchedItems.find((i) => i.type !== 'record' && !isContainerType(i.type)) ??
        fetchedItems.find((i) => i.type !== 'record');
      const requestedId = typeof preferredActiveId === 'string' ? preferredActiveId : undefined;
      if (requestedId && fetchedItems.some((i) => i.id === requestedId)) {
        setActiveId(requestedId);
      } else {
        setActiveId((prev) => {
          if (prev && fetchedItems.some((i) => i.id === prev)) {
            return prev;
          }
          return firstRoot ? firstRoot.id : null;
        });
      }

      const win = window as Window & { __notecraftPendingAction?: string };
      const params = new URLSearchParams(window.location.search);
      const urlAction = params.get('action');
      const urlWorkspace = params.get('workspace');
      const urlItem = params.get('item');
      const queuedAction = win.__notecraftPendingAction;
      if (urlAction || urlWorkspace || urlItem) {
        window.history.replaceState({}, '', window.location.pathname || '/');
      }
      if (queuedAction) {
        delete win.__notecraftPendingAction;
      }

      const validWs = (candidate: string | null | undefined): string | null => {
        if (!candidate || candidate === 'all') return null;
        return fetchedItems.some((i) => i.id === candidate && i.type === 'workspace')
          ? candidate
          : null;
      };

      const lockMap = new Map(fetchedLocks.map((l) => [l.workspace_id, l]));
      const fetchedWorkspaces = fetchedItems
        .filter((i) => i.type === 'workspace' && (i.access_role ?? 'owner') === 'owner')
        .sort((a, b) => a.title.localeCompare(b.title));
      const fallbackWs =
        fetchedWorkspaces.find((w) => {
          const st = lockMap.get(w.id);
          return !st?.is_locked || st.is_unlocked;
        }) ??
        fetchedWorkspaces[0] ??
        null;

      const pickedWs = validWs(urlWorkspace);
      const effectiveWsForLaunch =
        pickedWs ??
        validWs(activeWorkspaceRef.current) ??
        fallbackWs?.id ??
        null;

      if (pickedWs) {
        setActiveWorkspaceId(pickedWs);
        activeWorkspaceRef.current = pickedWs;
        try {
          localStorage.setItem(ACTIVE_WORKSPACE_STORAGE_KEY, pickedWs);
        } catch {
          // ignore storage errors
        }
        const byId = buildItemMap(fetchedItems);
        if (!urlItem) {
          const firstInWs =
            fetchedItems.find(
              (i) =>
                i.type !== 'record' &&
                !isContainerType(i.type) &&
                getWorkspaceIdForItem(byId, i) === pickedWs,
            ) ?? fetchedItems.find((i) => i.id === pickedWs);
          if (firstInWs) setActiveId(firstInWs.id);
        }
      } else {
        setActiveWorkspaceId((prev) => {
          if (prev === 'all' || validWs(prev)) return prev;
          try {
            localStorage.setItem(ACTIVE_WORKSPACE_STORAGE_KEY, 'all');
          } catch {
            // ignore storage errors
          }
          return 'all';
        });
      }

      if (urlItem && fetchedItems.some((i) => i.id === urlItem)) {
        setActiveId(urlItem);
      }

      const pendingAction = urlAction || queuedAction;
      if (pendingAction) {
        await runShortcutAction(pendingAction, firstRoot ?? null, effectiveWsForLaunch);
      }
    } catch (err) {
      notify(`Init failed: ${(err as Error).message}`, 'error');
      host.initAll([]);
    } finally {
      setLoading(false);
    }
  }, [applyWorkspaceLocks, host, notify, runShortcutAction]);

  useEffect(() => {
    if (loading || !user) return;
    const onNativeShortcut = (event: Event) => {
      const detail = (event as CustomEvent<{ action?: string }>).detail;
      const win = window as Window & { __notecraftPendingAction?: string };
      if (win.__notecraftPendingAction) {
        delete win.__notecraftPendingAction;
      }
      void runShortcutAction(detail?.action, null).catch((err) => {
        notify(`Shortcut action failed: ${(err as Error).message}`, 'error');
      });
    };
    window.addEventListener('notecraft:shortcut', onNativeShortcut);
    return () => window.removeEventListener('notecraft:shortcut', onNativeShortcut);
  }, [loading, user, notify, runShortcutAction]);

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
      setItems((prev) => {
        const removed = prev.find((i) => i.id === id);
        const promotedParent = removed?.parent_id ?? null;
        return prev
          .filter(
            (i) =>
              i.id !== id &&
              !(removed?.type === 'database' && i.parent_id === id && i.type === 'record'),
          )
          .map((i) => (i.parent_id === id ? { ...i, parent_id: promotedParent } : i));
      });
      setActiveId((curr) => (curr === id ? null : curr));
      setActiveWorkspaceId((curr) => (curr === id ? 'all' : curr));
      void refreshUserQuota();
    });
    const unsubOpen = host.events.on('ui:open-item', ({ id }) => {
      setActiveId(id);
      setLeftDrawerOpen(false);
    });
    const unsubPalette = host.events.on('ui:open-command-palette', () => setPaletteOpen(true));
    const onUnauthorized = () => {
      setUser(null);
      setWorkspaceLocks({});
      setOpenedNoteIds([]);
      setNeedsSetup(false);
    };
    const onNativeOpenItem = (event: Event) => {
      const itemId = (event as CustomEvent<{ itemId?: string }>).detail?.itemId?.trim();
      if (itemId) {
        setActiveId(itemId);
        setLeftDrawerOpen(false);
      }
    };
    (window as Window).notecraftOpenItem = (itemId: string) => {
      const clean = itemId?.trim();
      if (clean) {
        setActiveId(clean);
        setLeftDrawerOpen(false);
      }
    };
    window.addEventListener('notecraft:unauthorized', onUnauthorized);
    window.addEventListener('notecraft:open-item', onNativeOpenItem);

    (async () => {
      try {
        let me = await api.auth.me();
        if ((!me.authenticated || !me.user) && isTauriDesktop()) {
          const autoToken = await getDesktopAutoSession();
          if (autoToken) {
            setDesktopToken(autoToken);
            me = await api.auth.me();
          }
        }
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
      window.removeEventListener('notecraft:open-item', onNativeOpenItem);
      delete (window as Window).notecraftOpenItem;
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
        setFabOpen(false);
        setOrganizeItemId(null);
        setCreatingWorkspace(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const scopedHost = useMemo(() => host.createScopedHost('core-shell'), [host]);
  const itemTypes = host.getItemTypes();
  const commands = host.getCommands();
  const leftPanels = host.getPanels('left');
  const rightPanels = host.getPanels('right');
  const rootItems = items.filter((i) => i.type !== 'record');
  const ownedItems = rootItems.filter((i) => (i.access_role ?? 'owner') === 'owner');
  const sharedItems = rootItems.filter((i) => (i.access_role ?? 'owner') !== 'owner');
  const workspaces = ownedItems
    .filter((i) => i.type === 'workspace')
    .sort((a, b) => a.title.localeCompare(b.title));
  const itemsById = buildItemMap(rootItems);
  const unlockedTasks = useMemo(
    () => extractUnlockedTasks(rootItems, itemsById, workspaceLocks),
    [rootItems, itemsById, workspaceLocks],
  );
  const openTasksCount = useMemo(
    () => unlockedTasks.filter((t) => !t.checked).length,
    [unlockedTasks],
  );
  const filteredTasks = useMemo(() => {
    const q = taskQuery.trim().toLowerCase();
    return unlockedTasks.filter((t) => {
      if (activeWorkspaceId !== 'all' && t.workspaceId !== activeWorkspaceId) return false;
      if (taskFilter === 'open' && t.checked) return false;
      if (!q) return true;
      return (
        t.text.toLowerCase().includes(q) ||
        t.itemTitle.toLowerCase().includes(q) ||
        t.workspaceTitle.toLowerCase().includes(q)
      );
    });
  }, [unlockedTasks, activeWorkspaceId, taskFilter, taskQuery]);
  const activeItem = items.find((i) => i.id === activeId) ?? null;
  activeItemRef.current = activeItem;
  const activeTypeReg = activeItem ? host.getItemType(activeItem.type) : undefined;
  const isReadOnly = activeItem?.access_role === 'view';
  const organizeTarget = organizeItemId ? (items.find((i) => i.id === organizeItemId) ?? null) : null;

  const resolveTargetWorkspaceId = (): string | null => {
    if (activeWorkspaceId !== 'all' && workspaces.some((w) => w.id === activeWorkspaceId)) {
      return activeWorkspaceId;
    }
    const activeItemWs = getWorkspaceIdForItem(itemsById, activeItem);
    if (activeItemWs && workspaces.some((w) => w.id === activeItemWs)) {
      return activeItemWs;
    }
    const firstUnlocked = workspaces.find(
      (w) => !workspaceLocks[w.id]?.is_locked || workspaceLocks[w.id]?.is_unlocked,
    );
    return (firstUnlocked ?? workspaces[0])?.id ?? null;
  };

  const resolveDefaultParentId = (type: string): string | null => {
    if (type === 'workspace') return null;
    const targetWs = resolveTargetWorkspaceId();
    const activeItemWs = getWorkspaceIdForItem(itemsById, activeItem);
    const aligned = !targetWs || activeItemWs === targetWs;
    if (
      aligned &&
      activeItem &&
      isContainerType(activeItem.type) &&
      (activeItem.access_role ?? 'owner') !== 'view'
    ) {
      return activeItem.id;
    }
    if (aligned && activeItem?.parent_id && (activeItem.access_role ?? 'owner') !== 'view') {
      const parentContainer = itemsById.get(activeItem.parent_id);
      if (parentContainer && isContainerType(parentContainer.type)) {
        return parentContainer.id;
      }
    }
    return targetWs;
  };

  resolveTargetWorkspaceRef.current = resolveTargetWorkspaceId;
  resolveDefaultParentRef.current = resolveDefaultParentId;

  useEffect(() => {
    host.setWorkspaceResolvers({
      resolveDefaultParent: () => resolveTargetWorkspaceRef.current(),
      filterItemForPlugin: (_pluginId, item, allItems) => {
        const targetWs = resolveTargetWorkspaceRef.current();
        if (!targetWs) return true;
        const map = buildItemMap(allItems);
        return getWorkspaceIdForItem(map, item) === targetWs;
      },
    });
  }, [host]);

  const targetWorkspaceObj = (() => {
    const id = resolveTargetWorkspaceId();
    return id ? (workspaces.find((w) => w.id === id) ?? null) : null;
  })();

  const isUnlockedItem = useCallback(
    (item: Item | undefined | null): boolean => {
      if (!item || item.is_archived || isContainerType(item.type) || item.type === 'record') {
        return false;
      }
      const wsId = getWorkspaceIdForItem(itemsById, item);
      if (wsId) {
        const lock = workspaceLocks[wsId];
        if (lock?.is_locked && !lock.is_unlocked) return false;
      }
      return true;
    },
    [itemsById, workspaceLocks],
  );

  useEffect(() => {
    if (!activeItem || !isUnlockedItem(activeItem)) return;
    setOpenedNoteIds((prev) => {
      if (prev[0] === activeItem.id) return prev;
      return [activeItem.id, ...prev.filter((id) => id !== activeItem.id)].slice(0, 10);
    });
  }, [activeItem, isUnlockedItem]);

  useEffect(() => {
    const bridge = getAndroidBridge();
    if (!bridge?.syncBubbleContext) return;
    const validOpened = openedNoteIds.filter((id) => isUnlockedItem(itemsById.get(id)));
    const activeUnlockedId = activeItem && isUnlockedItem(activeItem) ? activeItem.id : null;
    bridge.syncBubbleContext(
      JSON.stringify({
        workspaceId: targetWorkspaceObj?.id ?? null,
        workspaceTitle: targetWorkspaceObj?.title ?? null,
        activeNoteId: activeUnlockedId,
        openedIds: validOpened,
      }),
    );
  }, [openedNoteIds, activeItem, targetWorkspaceObj, itemsById, isUnlockedItem]);

  const handleCreateItem = async (type: string, explicitParentId?: string | null) => {
    const reg = host.getItemType(type);
    const parentId = explicitParentId !== undefined ? explicitParentId : resolveDefaultParentId(type);
    const targetWs =
      type === 'workspace'
        ? null
        : parentId
          ? getWorkspaceIdForItem(itemsById, itemsById.get(parentId) ?? null)
          : resolveTargetWorkspaceId();
    if (
      targetWs &&
      workspaceLocks[targetWs]?.is_locked &&
      !workspaceLocks[targetWs]?.is_unlocked
    ) {
      const wsTitle = itemsById.get(targetWs)?.title || 'this workspace';
      notify(`Unlock "${wsTitle}" before creating items inside it`, 'error');
      setActiveId(targetWs);
      return;
    }
    const fallbackTitle =
      type === 'workspace'
        ? 'Untitled Workspace'
        : type === 'folder'
          ? 'Untitled Folder'
          : (reg?.defaultTitle ?? `New ${type}`);

    try {
      const created = await scopedHost.items.create({
        type,
        title: fallbackTitle,
        parent_id: parentId,
        content: reg?.defaultContent ?? {},
      });
      if (parentId) {
        setCollapsedIds((prev) => {
          const next = new Set(prev);
          next.delete(parentId);
          return next;
        });
      }
      if (type === 'workspace') {
        setActiveWorkspaceId(created.id);
        try {
          localStorage.setItem(ACTIVE_WORKSPACE_STORAGE_KEY, created.id);
        } catch {
          // ignore storage errors
        }
      }
      setActiveId(created.id);
      if (!isContainerType(type)) {
        setLeftDrawerOpen(false);
      }
    } catch (err) {
      notify((err as Error).message, 'error');
    }
  };

  const handleCreateWorkspaceSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const title = workspaceDraft.trim();
    if (!title) return;
    try {
      const created = await scopedHost.items.create({
        type: 'workspace',
        title,
        parent_id: null,
        content: {},
      });
      setWorkspaceDraft('');
      setCreatingWorkspace(false);
      setActiveWorkspaceId(created.id);
      setActiveId(created.id);
      try {
        localStorage.setItem(ACTIVE_WORKSPACE_STORAGE_KEY, created.id);
      } catch {
        // ignore storage errors
      }
      setNavMode('folders');
    } catch (err) {
      notify((err as Error).message, 'error');
    }
  };

  const handleToggleSidebarTask = async (task: ExtractedTask) => {
    if (task.readOnly) return;
    const item = itemsById.get(task.itemId);
    if (!item) return;
    const nextContent = toggleTaskInTipTapContent(item.content, task.taskIndex, !task.checked);
    if (!nextContent) return;
    try {
      await scopedHost.items.update(item.id, {
        content: nextContent,
        search_text: extractPlainSearchText(nextContent),
      });
    } catch (err) {
      notify((err as Error).message, 'error');
    }
  };

  const handleMoveItem = async (movingId: string, nextParentId: string | null) => {
    const moving = itemsById.get(movingId);
    if (!moving) return;
    if (moving.type === 'workspace' && nextParentId !== null) return;
    if (moving.parent_id === nextParentId) return;
    if (nextParentId && isDescendantOf(itemsById, nextParentId, movingId)) {
      notify('Cannot move a folder inside itself', 'error');
      return;
    }
    try {
      await scopedHost.items.update(movingId, { parent_id: nextParentId });
      if (nextParentId) {
        setCollapsedIds((prev) => {
          const next = new Set(prev);
          next.delete(nextParentId);
          return next;
        });
      }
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
    setWorkspaceLocks({});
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

  const toggleCollapsed = (id: string) => {
    setCollapsedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleUnlockWorkspace = async (workspaceId: string, password: string, recovery: boolean) => {
    await api.workspaces.unlock(workspaceId, password, recovery);
    await loadWorkspace(workspaceId);
    notify('Workspace unlocked', 'success');
  };

  const handleRelockWorkspace = async (workspaceId: string) => {
    await api.workspaces.relock(workspaceId);
    await loadWorkspace(workspaceId);
    notify('Workspace locked', 'info');
  };

  const handleRelockAll = async () => {
    await api.workspaces.relockAll();
    const targetWsId =
      activeWorkspaceId !== 'all'
        ? activeWorkspaceId
        : activeItem?.type === 'workspace'
          ? activeItem.id
          : undefined;
    await loadWorkspace(targetWsId);
    notify('All protected workspaces relocked', 'info');
  };

  const hasUnlockedProtectedWorkspace = Object.values(workspaceLocks).some(
    (w) => w.is_locked && w.is_unlocked,
  );

  const renderSidebarRow = (
    item: Item,
    depth = 0,
    hasChildren = false,
  ) => {
    const reg = host.getItemType(item.type);
    const isContainer = isContainerType(item.type);
    const isExpanded = !collapsedIds.has(item.id);
    const selected = item.id === activeId;
    const isOwner = (item.access_role ?? 'owner') === 'owner';
    const confirming = confirmDeleteId === item.id;
    const tags = getItemTags(item);
    const iconName =
      item.type === 'workspace'
        ? 'workspace'
        : item.type === 'folder'
          ? isExpanded && hasChildren
            ? 'folderOpen'
            : 'folder'
          : (reg?.icon ?? 'note');

    return (
      <div
        key={item.id}
        className={`nc-nav-item ${selected ? 'nc-nav-item--active' : ''} ${
          dragOverId === item.id ? 'nc-nav-item--drop' : ''
        }`}
        style={depth > 0 ? { paddingLeft: `${Math.min(depth * 14 + 6, 76)}px` } : undefined}
        draggable={isOwner}
        onDragStart={(e) => {
          if (!isOwner) return;
          e.dataTransfer.setData('text/notecraft-item', item.id);
          e.dataTransfer.effectAllowed = 'move';
        }}
        onDragOver={(e) => {
          if (!isContainer || (item.access_role ?? 'owner') === 'view') return;
          if (!e.dataTransfer.types.includes('text/notecraft-item')) return;
          e.preventDefault();
          e.stopPropagation();
          setDragOverId(item.id);
        }}
        onDragLeave={() => {
          if (dragOverId === item.id) setDragOverId(null);
        }}
        onDrop={(e) => {
          if (!isContainer || (item.access_role ?? 'owner') === 'view') return;
          const draggedId = e.dataTransfer.getData('text/notecraft-item');
          setDragOverId(null);
          if (!draggedId || draggedId === item.id) return;
          e.preventDefault();
          e.stopPropagation();
          void handleMoveItem(draggedId, item.id);
        }}
      >
        {isContainer && (
          <button
            type="button"
            className={`nc-tree-chevron ${isExpanded ? 'nc-tree-chevron--open' : ''}`}
            aria-label={isExpanded ? `Collapse ${item.title}` : `Expand ${item.title}`}
            onClick={(e) => {
              e.stopPropagation();
              toggleCollapsed(item.id);
            }}
          >
            <Icon name="chevronRight" size={13} />
          </button>
        )}

        <button
          type="button"
          className="nc-nav-item-main"
          onClick={() => {
            setActiveId(item.id);
            if (!isContainer) {
              setLeftDrawerOpen(false);
            }
            setConfirmDeleteId(null);
          }}
        >
          <Icon name={iconName} size={15} />
          <span className="nc-nav-item-title">{item.title || 'Untitled'}</span>
          {item.type === 'workspace' && workspaceLocks[item.id]?.is_locked && (
            <span
              className="nc-ws-lock-badge"
              title={workspaceLocks[item.id]?.is_unlocked ? 'Workspace unlocked for session' : 'Workspace locked'}
              aria-label={
                workspaceLocks[item.id]?.is_unlocked
                  ? `${item.title} unlocked`
                  : `${item.title} locked`
              }
            >
              <Icon name={workspaceLocks[item.id]?.is_unlocked ? 'unlock' : 'lock'} size={12} />
            </span>
          )}
          {tags.length > 0 && navMode === 'folders' && (
            <span className="nc-nav-subtag">#{tags[0]}</span>
          )}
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
            <div className="nc-nav-actions">
              <button
                type="button"
                className="nc-icon-btn"
                style={{ width: '24px', height: '24px' }}
                aria-label={`Organize ${item.title}`}
                title="Move folder or manage tags"
                onClick={() => setOrganizeItemId(item.id)}
              >
                <Icon name="organize" size={13} />
              </button>
              <button
                type="button"
                className="nc-icon-btn"
                style={{ width: '24px', height: '24px' }}
                aria-label={`Delete ${item.title}`}
                onClick={() => setConfirmDeleteId(item.id)}
              >
                <Icon name="trash" size={13} />
              </button>
            </div>
          )
        ) : (
          <span className="nc-pill">{item.access_role}</span>
        )}
      </div>
    );
  };

  const renderFolderTreeNodes = (nodes: FolderTreeNode[]): ReactNode =>
    nodes.map((node) => {
      const hasChildren = node.children.length > 0;
      const expanded = !collapsedIds.has(node.item.id);
      return (
        <div key={node.item.id}>
          {renderSidebarRow(node.item, node.depth, hasChildren)}
          {hasChildren && expanded && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '2px' }}>
              {renderFolderTreeNodes(node.children)}
            </div>
          )}
        </div>
      );
    });

  const renderTagTreeNodes = (nodes: TagTreeNode[], depth = 0): ReactNode =>
    nodes.map((node) => {
      const tagCollapseKey = `tag:${node.fullPath}`;
      const expanded = !collapsedIds.has(tagCollapseKey);
      return (
        <div key={tagCollapseKey}>
          <div
            className="nc-nav-item"
            style={depth > 0 ? { paddingLeft: `${Math.min(depth * 14 + 6, 72)}px` } : undefined}
          >
            <button
              type="button"
              className={`nc-tree-chevron ${expanded ? 'nc-tree-chevron--open' : ''}`}
              aria-label={expanded ? `Collapse tag ${node.fullPath}` : `Expand tag ${node.fullPath}`}
              onClick={() => toggleCollapsed(tagCollapseKey)}
            >
              <Icon name="chevronRight" size={13} />
            </button>
            <button
              type="button"
              className="nc-nav-item-main"
              onClick={() => toggleCollapsed(tagCollapseKey)}
            >
              <Icon name="tag" size={14} />
              <span className="nc-nav-item-title">{node.name}</span>
            </button>
            <span className="nc-pill">{node.totalCount}</span>
          </div>

          {expanded && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '2px' }}>
              {renderTagTreeNodes(node.children, depth + 1)}
              {node.items.map((doc) => renderSidebarRow(doc, depth + 1, false))}
            </div>
          )}
        </div>
      );
    });

  const workspaceTree = buildWorkspaceTree(ownedItems, activeWorkspaceId);
  const tagHierarchy = buildTagHierarchy(
    activeWorkspaceId === 'all'
      ? rootItems
      : rootItems.filter((i) => isDescendantOf(itemsById, i.id, activeWorkspaceId)),
  );

  const sidebarClasses = [
    'nc-sidebar',
    leftDrawerOpen ? 'nc-sidebar--open' : '',
    desktopSidebarHidden ? 'nc-sidebar--collapsed' : '',
  ]
    .filter(Boolean)
    .join(' ');

  const swipeConfig = {
    disabled: settingsTab !== null || shareOpen || paletteOpen || organizeItemId !== null,
    isMobile: window.innerWidth < 1024,
    leftOpen: leftDrawerOpen,
    rightOpen: rightDrawerOpen,
    allowLeft: true,
    allowRight: true,
    leftRef: leftDrawerRef,
    rightRef: rightDrawerRef,
    backdropRef,
    onLeftChange: setLeftDrawerOpen,
    onRightChange: setRightDrawerOpen,
    onDesktopSwipe: (dir: 'left' | 'right') => setDesktopSidebarHidden(dir === 'left'),
  };

  const handleTouchStart = (e: TouchEvent<HTMLDivElement>) => {
    dragTrackerRef.current?.handleTouchStart(e, swipeConfig);
  };

  const handleTouchMove = (e: TouchEvent<HTMLDivElement>) => {
    dragTrackerRef.current?.handleTouchMove(e, swipeConfig);
  };

  const handleTouchEnd = (e: TouchEvent<HTMLDivElement>) => {
    dragTrackerRef.current?.handleTouchEnd(e, swipeConfig);
  };

  const handleTouchCancel = () => {
    dragTrackerRef.current?.handleTouchCancel(swipeConfig);
  };

  return (
    <div
      className="nc-app"
      onTouchStart={handleTouchStart}
      onTouchMove={handleTouchMove}
      onTouchEnd={handleTouchEnd}
      onTouchCancel={handleTouchCancel}
    >
      <div
        ref={backdropRef}
        className={`nc-drawer-backdrop ${
          leftDrawerOpen || rightDrawerOpen ? 'nc-drawer-backdrop--open' : ''
        }`}
        aria-hidden="true"
        onClick={() => {
          setLeftDrawerOpen(false);
          setRightDrawerOpen(false);
        }}
      />

      {/* Left Navigation Sidebar / Mobile Drawer */}
      <aside ref={leftDrawerRef} className={sidebarClasses} aria-label="Workspace navigation">
        <div className="nc-sidebar-header">
          <div className="nc-brand">
            <Icon name="brand" size={22} />
            <span>NoteCraft</span>
          </div>
        </div>

        {/* Workspace Switcher & Group Mode (Folders vs Tags) */}
        <div className="nc-sidebar-section" style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
          <div className="nc-ws-bar">
            <select
              className="nc-select"
              aria-label="Active workspace"
              style={{ flex: 1, fontSize: '12.5px', padding: '5px 8px' }}
              value={activeWorkspaceId}
              onChange={(e) => {
                const next = e.target.value as string | 'all';
                setActiveWorkspaceId(next);
                try {
                  localStorage.setItem(ACTIVE_WORKSPACE_STORAGE_KEY, next);
                } catch {
                  // ignore storage errors
                }
                if (next !== 'all') {
                  const currentWs = activeItem ? getWorkspaceIdForItem(itemsById, activeItem) : null;
                  if (currentWs !== next) {
                    const firstInWs =
                      rootItems.find(
                        (i) =>
                          !isContainerType(i.type) && getWorkspaceIdForItem(itemsById, i) === next,
                      ) ?? rootItems.find((i) => i.id === next);
                    if (firstInWs) setActiveId(firstInWs.id);
                  }
                }
              }}
            >
              <option value="all">All Workspaces</option>
              {workspaces.map((ws) => (
                <option key={ws.id} value={ws.id}>
                  {ws.title || 'Untitled Workspace'}
                  {workspaceLocks[ws.id]?.is_locked
                    ? workspaceLocks[ws.id]?.is_unlocked
                      ? ' (Unlocked)'
                      : ' (Locked)'
                    : ''}
                </option>
              ))}
            </select>
            {hasUnlockedProtectedWorkspace && (
              <button
                type="button"
                className="nc-icon-btn"
                style={{ width: '30px', height: '30px' }}
                aria-label="Relock all workspaces"
                title="Relock all unlocked workspaces"
                onClick={() => void handleRelockAll()}
              >
                <Icon name="lock" size={14} />
              </button>
            )}
            <button
              type="button"
              className="nc-icon-btn"
              style={{ width: '30px', height: '30px' }}
              aria-label="New workspace"
              title="Create workspace"
              onClick={() => setCreatingWorkspace((v) => !v)}
            >
              <Icon name="plus" size={15} />
            </button>
          </div>

          {creatingWorkspace && (
            <form
              onSubmit={(e) => void handleCreateWorkspaceSubmit(e)}
              style={{ display: 'flex', gap: '6px' }}
            >
              <input
                className="nc-input"
                placeholder="Workspace name"
                aria-label="Workspace name"
                style={{ fontSize: '12.5px', padding: '5px 8px' }}
                value={workspaceDraft}
                autoFocus
                onChange={(e) => setWorkspaceDraft(e.target.value)}
              />
              <button type="submit" className="nc-btn nc-btn-primary" style={{ fontSize: '12px', padding: '4px 8px' }}>
                Add
              </button>
            </form>
          )}

          <div className="nc-mode-bar">
            <div className="nc-segmented" role="tablist" aria-label="Grouping mode">
              <button
                type="button"
                role="tab"
                aria-selected={navMode === 'folders'}
                className={`nc-seg-btn ${navMode === 'folders' ? 'nc-seg-btn--active' : ''}`}
                onClick={() => setNavMode('folders')}
              >
                <Icon name="folder" size={13} />
                <span>Folders</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={navMode === 'tags'}
                className={`nc-seg-btn ${navMode === 'tags' ? 'nc-seg-btn--active' : ''}`}
                onClick={() => setNavMode('tags')}
              >
                <Icon name="tag" size={13} />
                <span>Tags</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={navMode === 'tasks'}
                className={`nc-seg-btn ${navMode === 'tasks' ? 'nc-seg-btn--active' : ''}`}
                onClick={() => setNavMode('tasks')}
              >
                <Icon name="check" size={13} />
                <span>Tasks{openTasksCount > 0 ? ` (${openTasksCount})` : ''}</span>
              </button>
            </div>
            {navMode === 'folders' && (
              <button
                type="button"
                className="nc-icon-btn"
                style={{ width: '30px', height: '30px' }}
                aria-label="New folder"
                title="Create folder"
                onClick={() => void handleCreateItem('folder')}
              >
                <Icon name="folder" size={15} />
              </button>
            )}
          </div>
        </div>

        {navMode === 'folders' &&
          leftPanels.map((panel) => (
            <div key={panel.id} className="nc-sidebar-section">
              <div className="nc-section-label" style={{ marginBottom: '6px' }}>
                {panel.title}
              </div>
              <panel.Component activeItem={activeItem} host={scopedHost} />
            </div>
          ))}

        <nav className="nc-sidebar-scroll" aria-label="Workspace items">
          <div
            className={`nc-section-label ${dragOverId === 'root' ? 'nc-nav-item--drop' : ''}`}
            style={{ marginBottom: '6px', padding: '4px', borderRadius: 'var(--nc-radius-sm)' }}
            onDragOver={(e) => {
              if (!e.dataTransfer.types.includes('text/notecraft-item')) return;
              e.preventDefault();
              setDragOverId('root');
            }}
            onDragLeave={() => {
              if (dragOverId === 'root') setDragOverId(null);
            }}
            onDrop={(e) => {
              const draggedId = e.dataTransfer.getData('text/notecraft-item');
              setDragOverId(null);
              if (!draggedId) return;
              e.preventDefault();
              void handleMoveItem(
                draggedId,
                activeWorkspaceId === 'all' ? null : activeWorkspaceId,
              );
            }}
          >
            {navMode === 'tasks'
              ? `My Tasks (${openTasksCount} open)`
              : navMode === 'tags'
                ? `Tags (${tagHierarchy.groups.length})`
                : activeWorkspaceId === 'all'
                  ? `My Workspace (${ownedItems.length})`
                  : `${itemsById.get(activeWorkspaceId)?.title || 'Workspace'}`}
          </div>
          {loading ? (
            <div className="nc-loader-wrap" style={{ minHeight: '90px', padding: '12px' }} role="status">
              <div className="nc-spinner" />
              <span>Loading workspace...</span>
            </div>
          ) : navMode === 'tasks' ? (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', marginBottom: '14px' }}>
              <div style={{ display: 'flex', gap: '6px', alignItems: 'center' }}>
                <input
                  type="search"
                  className="nc-input"
                  placeholder="Filter tasks or notes..."
                  aria-label="Filter tasks"
                  value={taskQuery}
                  onChange={(e) => setTaskQuery(e.target.value)}
                  style={{ flex: 1, minWidth: 0, fontSize: '12px', padding: '6px 8px' }}
                />
                <button
                  type="button"
                  className="nc-btn"
                  style={{ padding: '5px 8px', fontSize: '11px' }}
                  onClick={() => setTaskFilter((f) => (f === 'open' ? 'all' : 'open'))}
                >
                  {taskFilter === 'open' ? 'Open' : 'All'}
                </button>
              </div>
              {filteredTasks.length === 0 ? (
                <div style={{ color: 'var(--nc-text-muted)', padding: '6px 4px', fontSize: '13px' }}>
                  {unlockedTasks.length === 0
                    ? 'No checklist tasks in unlocked notes.'
                    : 'No matching tasks.'}
                </div>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                  {filteredTasks.map((task) => (
                    <div
                      key={`${task.itemId}:${task.taskIndex}`}
                      className="nc-nav-item"
                      style={{
                        alignItems: 'flex-start',
                        gap: '8px',
                        padding: '7px 8px',
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={task.checked}
                        disabled={task.readOnly}
                        aria-label={`Toggle task ${task.text}`}
                        onChange={() => void handleToggleSidebarTask(task)}
                        style={{ marginTop: '2px', accentColor: 'var(--nc-accent)' }}
                      />
                      <button
                        type="button"
                        onClick={() => {
                          setActiveId(task.itemId);
                          setLeftDrawerOpen(false);
                        }}
                        style={{
                          flex: 1,
                          minWidth: 0,
                          border: 'none',
                          background: 'transparent',
                          color: 'inherit',
                          textAlign: 'left',
                          padding: 0,
                          cursor: 'pointer',
                        }}
                      >
                        <div
                          style={{
                            fontSize: '13px',
                            textDecoration: task.checked ? 'line-through' : 'none',
                            opacity: task.checked ? 0.65 : 1,
                            wordBreak: 'break-word',
                          }}
                        >
                          {task.text}
                        </div>
                        <div
                          style={{
                            fontSize: '11px',
                            color: 'var(--nc-text-muted)',
                            overflow: 'hidden',
                            textOverflow: 'ellipsis',
                            whiteSpace: 'nowrap',
                          }}
                        >
                          {task.itemTitle} · {task.workspaceTitle}
                        </div>
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          ) : navMode === 'folders' ? (
            workspaceTree.length === 0 ? (
              <div
                style={{
                  color: 'var(--nc-text-muted)',
                  padding: '6px 4px',
                  fontSize: '13px',
                  marginBottom: '10px',
                }}
              >
                No items yet. Use + at bottom right.
              </div>
            ) : (
              <div style={{ display: 'flex', flexDirection: 'column', gap: '2px', marginBottom: '14px' }}>
                {renderFolderTreeNodes(workspaceTree)}
              </div>
            )
          ) : tagHierarchy.groups.length === 0 && tagHierarchy.untagged.length === 0 ? (
            <div style={{ color: 'var(--nc-text-muted)', padding: '6px 4px', fontSize: '13px', marginBottom: '10px' }}>
              No documents or tags yet.
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '2px', marginBottom: '14px' }}>
              {renderTagTreeNodes(tagHierarchy.groups)}
              {tagHierarchy.untagged.length > 0 && (
                <div>
                  <div className="nc-section-label" style={{ padding: '8px 4px 4px' }}>
                    Untagged ({tagHierarchy.untagged.length})
                  </div>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: '2px' }}>
                    {tagHierarchy.untagged.map((doc) => renderSidebarRow(doc, 0, false))}
                  </div>
                </div>
              )}
            </div>
          )}

          {sharedItems.length > 0 && (
            <>
              <div className="nc-section-label" style={{ marginBottom: '6px', paddingLeft: '4px' }}>
                Shared With Me ({sharedItems.length})
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: '2px' }}>
                {sharedItems.map((item) => renderSidebarRow(item, 0, false))}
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

          <div
            style={{
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              gap: '8px',
            }}
          >
            <span className="nc-mono-meta">
              {user.username}
              {user.role === 'admin' ? ' · admin' : ''}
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
                {(activeItem.access_role ?? 'owner') !== 'owner' && (
                  <span className="nc-pill">
                    {`${activeItem.owner_username ?? 'Shared'} · ${
                      activeItem.access_role === 'edit' ? 'Edit' : 'View'
                    }`}
                  </span>
                )}
              </>
            ) : (
              <span className="nc-topbar-title">Workspace</span>
            )}
          </div>

          <div className="nc-topbar-right">
            {desktopUpdate?.update_available && desktopUpdate.latest_version && (
              <button
                type="button"
                className="nc-sync-pill"
                style={{ borderColor: 'var(--nc-accent)', color: 'var(--nc-accent)' }}
                aria-label="Update available"
                onClick={() => setSettingsTab('desktop')}
              >
                Update v{desktopUpdate.latest_version}
              </button>
            )}

            {desktopSync && (
              <button
                type="button"
                className="nc-sync-pill"
                aria-label="Local node and sync status"
                title={`Local API: ${desktopSync.local_api_url}`}
                onClick={() => setSyncModalOpen(true)}
              >
                <span
                  className={`nc-sync-dot ${
                    desktopSync.state === 'synced'
                      ? 'nc-sync-dot--ok'
                      : desktopSync.state === 'syncing'
                        ? 'nc-sync-dot--busy'
                        : 'nc-sync-dot--warn'
                  }`}
                />
                <span>
                  {desktopSync.state === 'synced'
                    ? 'Synced'
                    : desktopSync.state === 'syncing'
                      ? 'Syncing'
                      : desktopSync.state === 'auth_required'
                        ? 'Connect Sync'
                        : 'Offline'}
                </span>
              </button>
            )}

            {isTauriDesktop() && (
              <button
                type="button"
                className="nc-icon-btn"
                aria-label="Toggle floating bubble"
                title="Toggle always-on-top floating bubble"
                onClick={() => void toggleDesktopBubble()}
              >
                <Icon name="bubble" size={17} />
              </button>
            )}

            <button
              type="button"
              className="nc-icon-btn"
              aria-label="Open search and commands"
              onClick={() => setPaletteOpen(true)}
            >
              <Icon name="search" size={17} />
            </button>

            {activeItem && (activeItem.access_role ?? 'owner') !== 'view' && (
              <button
                type="button"
                className="nc-icon-btn"
                aria-label="Organize and tag item"
                title="Move folder or manage tags"
                onClick={() => setOrganizeItemId(activeItem.id)}
              >
                <Icon name="organize" size={17} />
              </button>
            )}

            {activeItem &&
              isUnlockedItem(activeItem) &&
              (isTauriDesktop() || getAndroidBridge()?.popOutBubble) && (
                <button
                  type="button"
                  className="nc-icon-btn"
                  aria-label="Pop out note as bubble"
                  title="Pop out as always-on-top floating note"
                  onClick={() => {
                    if (isTauriDesktop()) {
                      void popOutDesktopNote(activeItem.id, activeItem.title);
                    } else {
                      getAndroidBridge()?.popOutBubble?.(activeItem.id);
                    }
                  }}
                >
                  <Icon name="bubble" size={17} />
                </button>
              )}

            {activeItem && (activeItem.access_role ?? 'owner') === 'owner' && (
              <button
                type="button"
                className="nc-icon-btn"
                aria-label="Share item"
                onClick={() => setShareOpen(true)}
              >
                <Icon name="share" size={17} />
              </button>
            )}

            <button
              type="button"
              className="nc-icon-btn"
              aria-label="Workspace settings"
              onClick={() => setSettingsTab('general')}
            >
              <Icon name="settings" size={17} />
            </button>
          </div>
        </header>

        <main className="nc-main-pane">
          {!activeItem ? (
            <div className="nc-empty-state">
              <h1 style={{ margin: 0, fontSize: '22px', fontWeight: 600, letterSpacing: '-0.02em' }}>
                Your local-first second brain
              </h1>
              <p style={{ margin: 0, color: 'var(--nc-text-muted)', maxWidth: '42ch', fontSize: '13.5px' }}>
                Capture a note, sketch on a whiteboard, organize a database, or press Ctrl+K to jump anywhere.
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
          ) : activeItem && isContainerType(activeItem.type) ? (
            <FolderView
              container={activeItem}
              ancestors={getItemAncestors(itemsById, activeItem)}
              childrenItems={rootItems.filter((c) => c.parent_id === activeItem.id)}
              itemTypes={itemTypes}
              readOnly={isReadOnly}
              lockStatus={
                activeItem.type === 'workspace' ? (workspaceLocks[activeItem.id] ?? null) : null
              }
              getIcon={(type) => host.getItemType(type)?.icon ?? 'note'}
              onOpenItem={(id) => setActiveId(id)}
              onCreateChild={(type, parentId) => void handleCreateItem(type, parentId)}
              onOrganize={(target) => setOrganizeItemId(target.id)}
              onUnlockWorkspace={handleUnlockWorkspace}
              onRelockWorkspace={handleRelockWorkspace}
            />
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
                onClick={() => setSettingsTab('plugins')}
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

        <QuickActionFab
          itemTypes={itemTypes}
          commands={commands}
          activeItem={activeItem}
          targetWorkspaceTitle={targetWorkspaceObj?.title ?? null}
          host={scopedHost}
          hasRightPanels={rightPanels.length > 0}
          open={fabOpen}
          onToggle={() => setFabOpen((v) => !v)}
          onClose={() => setFabOpen(false)}
          onCreateItem={handleCreateItem}
          onOpenSearch={() => {
            setFabOpen(false);
            setPaletteOpen(true);
          }}
          onToggleRightDrawer={() => {
            setFabOpen(false);
            setRightDrawerOpen((v) => !v);
          }}
        />
      </div>

      {/* Right Context Drawer */}
      <aside
        ref={rightDrawerRef}
        className={`nc-right-drawer ${rightDrawerOpen ? 'nc-right-drawer--open' : ''}`}
        aria-label="Context panels"
      >
        {rightPanels.length > 0 ? (
          rightPanels.map((panel) => (
            <div key={panel.id}>
              <div className="nc-section-label" style={{ marginBottom: '8px' }}>
                {panel.title}
              </div>
              <panel.Component activeItem={activeItem} host={scopedHost} />
            </div>
          ))
        ) : (
          <div style={{ color: 'var(--nc-text-muted)', fontSize: '13px' }}>
            No active context panels.
          </div>
        )}
      </aside>

      {paletteOpen && (
        <CommandPalette
          host={host}
          activeItem={activeItem}
          onClose={() => setPaletteOpen(false)}
        />
      )}

      {settingsTab && (
        <SettingsPanel
          user={user}
          host={host}
          initialTab={settingsTab}
          theme={theme}
          onToggleTheme={toggleTheme}
          prefs={prefs}
          onUpdatePrefs={updatePrefs}
          onNotify={notify}
          onQuotaChanged={() => void refreshUserQuota()}
          onLogout={() => void handleLogout()}
          onClose={() => setSettingsTab(null)}
        />
      )}

      {shareOpen && activeItem && (
        <ShareDialog
          item={activeItem}
          onClose={() => setShareOpen(false)}
          onNotify={notify}
        />
      )}

      {organizeTarget && (
        <OrganizeModal
          item={organizeTarget}
          allItems={rootItems}
          lockStatus={
            organizeTarget.type === 'workspace' ? (workspaceLocks[organizeTarget.id] ?? null) : null
          }
          onSave={async (id, patch) => {
            await scopedHost.items.update(id, patch);
          }}
          onLockChanged={async (wsId) => {
            await loadWorkspace(wsId);
          }}
          onNotify={notify}
          onClose={() => setOrganizeItemId(null)}
        />
      )}

      {syncModalOpen && desktopSync && (
        <DesktopSyncModal
          status={desktopSync}
          onStatusChange={setDesktopSync}
          onSynced={() => void loadWorkspace()}
          onClose={() => setSyncModalOpen(false)}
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
