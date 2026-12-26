import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { act, render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';

vi.mock('@excalidraw/excalidraw', () => ({
  Excalidraw: () => <div data-testid="excalidraw-mock" />,
}));

import { Shell } from './Shell';
import { checkForWebUpdate, extractIndexAssetPath } from './webUpdater';

describe('Shell & AuthGate responsive UI', () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.setAttribute('data-theme', 'dark');
    window.history.replaceState({}, '', '/');
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it('renders AuthGate on unauthenticated session and toggles theme', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(
      new Response(JSON.stringify({ authenticated: false, needs_setup: false, user: null }), {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      }),
    );

    render(<Shell />);
    await screen.findByText('Sign in to workspace');

    const themeBtn = screen.getByRole('button', { name: /Switch to light theme/i });
    fireEvent.click(themeBtn);
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
    expect(localStorage.getItem('notecraft-theme')).toBe('light');
  });

  it('requires two-step inline confirmation before deleting an item', async () => {
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200, headers: { 'Content-Type': 'application/json' } },
        );
      }
      if (url === '/api/v1/plugins') {
        return new Response(JSON.stringify([]), { status: 200 });
      }
      if (url === '/api/v1/items') {
        return new Response(
          JSON.stringify([
            {
              id: 'n1',
              type: 'note',
              title: 'Sprint Plan',
              parent_id: null,
              owner_id: 'u1',
              owner_username: 'admin',
              access_role: 'owner',
              properties: {},
              content: { type: 'doc', content: [] },
              search_text: '',
              sort_order: 0,
              is_archived: false,
              created_at: 1,
              updated_at: 1,
            },
          ]),
          { status: 200 },
        );
      }
      if (url === '/api/v1/items/n1' && init?.method === 'DELETE') {
        return new Response(null, { status: 204 });
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await waitFor(() => expect(screen.getAllByText('Sprint Plan').length).toBeGreaterThan(0));

    const firstTrashBtn = screen.getByRole('button', { name: 'Delete Sprint Plan' });
    fireEvent.click(firstTrashBtn);

    // Must not call DELETE yet; confirmation button must appear
    expect(fetchMock).not.toHaveBeenCalledWith('/api/v1/items/n1', expect.objectContaining({ method: 'DELETE' }));

    const confirmBtn = screen.getByRole('button', { name: 'Confirm delete Sprint Plan' });
    fireEvent.click(confirmBtn);

    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith(
        '/api/v1/items/n1',
        expect.objectContaining({ method: 'DELETE' }),
      ),
    );
  });

  it('opens and closes left and right settings drawers via horizontal touch swipe on mobile', async () => {
    Object.defineProperty(window, 'innerWidth', { writable: true, configurable: true, value: 390 });
    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    const { container } = render(<Shell />);
    await screen.findByText('Your local-first second brain');

    const app = container.querySelector('.nc-app') as HTMLElement;
    const leftAside = container.querySelector('.nc-sidebar') as HTMLElement;
    const rightAside = container.querySelector('.nc-right-drawer') as HTMLElement;

    expect(leftAside.classList.contains('nc-sidebar--open')).toBe(false);
    expect(rightAside.classList.contains('nc-right-drawer--open')).toBe(false);

    // Swipe right opens left sidebar
    fireEvent.touchStart(app, { touches: [{ clientX: 60, clientY: 240 }] });
    fireEvent.touchEnd(app, { changedTouches: [{ clientX: 190, clientY: 248 }] });
    expect(leftAside.classList.contains('nc-sidebar--open')).toBe(true);

    // Swipe left closes left sidebar first
    fireEvent.touchStart(app, { touches: [{ clientX: 200, clientY: 240 }] });
    fireEvent.touchEnd(app, { changedTouches: [{ clientX: 80, clientY: 245 }] });
    expect(leftAside.classList.contains('nc-sidebar--open')).toBe(false);
    expect(rightAside.classList.contains('nc-right-drawer--open')).toBe(false);

    // Second swipe left opens right settings & context drawer
    fireEvent.touchStart(app, { touches: [{ clientX: 300, clientY: 240 }] });
    fireEvent.touchEnd(app, { changedTouches: [{ clientX: 140, clientY: 244 }] });
    expect(rightAside.classList.contains('nc-right-drawer--open')).toBe(true);

    // Swipe right closes right drawer
    fireEvent.touchStart(app, { touches: [{ clientX: 160, clientY: 240 }] });
    fireEvent.touchEnd(app, { changedTouches: [{ clientX: 290, clientY: 245 }] });
    expect(rightAside.classList.contains('nc-right-drawer--open')).toBe(false);

    // Mid-screen horizontal drag inside a .nc-kanban-board must not steal scroll,
    // while starting near the left edge (<= 48px) still opens the left drawer
    const kanban = document.createElement('div');
    kanban.className = 'nc-kanban-board';
    app.appendChild(kanban);

    fireEvent.touchStart(kanban, { touches: [{ clientX: 140, clientY: 240 }] });
    fireEvent.touchEnd(kanban, { changedTouches: [{ clientX: 280, clientY: 245 }] });
    expect(leftAside.classList.contains('nc-sidebar--open')).toBe(false);

    fireEvent.touchStart(kanban, { touches: [{ clientX: 24, clientY: 240 }] });
    fireEvent.touchEnd(kanban, { changedTouches: [{ clientX: 180, clientY: 245 }] });
    expect(leftAside.classList.contains('nc-sidebar--open')).toBe(true);
  });

  it('executes ?action=search deep-link from widgets and quick tiles and cleans URL', async () => {
    window.history.replaceState({}, '', '/?action=search');
    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await screen.findByPlaceholderText(/Search items or run a command/i);
    expect(window.location.search).toBe('');
  });

  it('handles warm notecraft:shortcut custom events for repeated widget launches', async () => {
    window.history.replaceState({}, '', '/');
    let createCalls = 0;
    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
      const url = typeof input === 'string' ? input : input.toString();
      const method = (init?.method ?? 'GET').toUpperCase();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'alice',
              role: 'user',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/items' && method === 'POST') {
        createCalls += 1;
        const body = JSON.parse(String(init?.body ?? '{}'));
        return new Response(
          JSON.stringify({
            id: `created-${createCalls}`,
            type: body.type,
            title: body.title,
            parent_id: body.parent_id ?? null,
            owner_id: 'u1',
            access_role: 'owner',
            content: body.content ?? {},
            properties: {},
            search_text: '',
            created_at: 1,
            updated_at: 1,
          }),
          { status: 201 },
        );
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    const tagsTab = await screen.findByRole('tab', { name: /^Tags$/i });

    await act(async () => {
      window.dispatchEvent(new CustomEvent('notecraft:shortcut', { detail: { action: 'new-board' } }));
    });
    await waitFor(() => expect(createCalls).toBe(1));

    // Repeat widget tap of the same action runs cleanly again without reloading
    await act(async () => {
      window.dispatchEvent(new CustomEvent('notecraft:shortcut', { detail: { action: 'new-board' } }));
    });
    await waitFor(() => expect(createCalls).toBe(2));

    // Tags action switches sidebar into Tags mode
    await act(async () => {
      window.dispatchEvent(new CustomEvent('notecraft:shortcut', { detail: { action: 'tags' } }));
    });
    await screen.findByText(/Tags \(0\)/i);
    expect(tagsTab.getAttribute('aria-selected')).toBe('true');
  });

  it('opens Workspace Settings panel for font customizations and password change', async () => {
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'alice',
              role: 'user',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 2048,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/auth/password') {
        return new Response(null, { status: 204 });
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await screen.findByText('Your local-first second brain');

    fireEvent.click(screen.getByRole('button', { name: 'Workspace settings' }));
    await screen.findByRole('heading', { name: 'Settings' });

    expect(screen.getByRole('tab', { name: /General/i })).toBeTruthy();
    expect(screen.getByRole('tab', { name: /Plugins/i })).toBeTruthy();
    expect(screen.queryByRole('tab', { name: /Admin/i })).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Serif (Editorial)' }));
    expect(document.documentElement.style.getPropertyValue('--nc-editor-font-family')).toBe(
      'var(--nc-font-serif)',
    );

    fireEvent.change(screen.getByPlaceholderText('Current password'), {
      target: { value: 'old-password-1' },
    });
    fireEvent.change(screen.getByPlaceholderText('New password (min 8 chars)'), {
      target: { value: 'new-password-2' },
    });
    fireEvent.change(screen.getByPlaceholderText('Confirm new password'), {
      target: { value: 'new-password-2' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Update Password' }));

    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith(
        '/api/v1/auth/password',
        expect.objectContaining({ method: 'POST' }),
      ),
    );
  });

  it('tracks interactive drag transform during touchmove and integrates Admin + Android inside Settings', async () => {
    Object.defineProperty(window, 'innerWidth', { writable: true, configurable: true, value: 390 });
    const openAppSettings = vi.fn();
    window.NoteCraftAndroid = {
      openAppSettings,
      lockApp: vi.fn(),
      reloadPage: vi.fn(),
      canLock: () => true,
    };

    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 2048,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/admin/users') {
        return new Response(JSON.stringify([]), { status: 200 });
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    try {
      const { container } = render(<Shell />);
      await screen.findByText('Your local-first second brain');

      // Only one Settings button should exist in the workspace chrome
      expect(screen.getAllByRole('button', { name: /settings/i }).length).toBe(1);

      const app = container.querySelector('.nc-app') as HTMLElement;
      const leftAside = container.querySelector('.nc-sidebar') as HTMLElement;

      // Live touchmove tracks translateX interactively before touchend
      fireEvent.touchStart(app, { touches: [{ clientX: 20, clientY: 200 }] });
      fireEvent.touchMove(app, { touches: [{ clientX: 40, clientY: 202 }] });
      fireEvent.touchMove(app, { touches: [{ clientX: 190, clientY: 204 }] });
      expect(leftAside.classList.contains('nc-drawer--dragging')).toBe(true);
      expect(leftAside.style.transform).toContain('translateX(');

      fireEvent.touchEnd(app, { changedTouches: [{ clientX: 190, clientY: 204 }] });
      expect(leftAside.classList.contains('nc-drawer--dragging')).toBe(false);
      expect(leftAside.style.transform).toBe('');
      expect(leftAside.classList.contains('nc-sidebar--open')).toBe(true);

      // Single Settings modal contains General + Android bridge, Plugins, and Admin tabs
      fireEvent.click(screen.getByRole('button', { name: 'Workspace settings' }));
      await screen.findByRole('heading', { name: 'Settings' });

      fireEvent.click(screen.getByRole('tab', { name: /Admin/i }));
      await screen.findByText('Users & storage quotas');

      fireEvent.click(screen.getByRole('tab', { name: /General/i }));
      fireEvent.click(screen.getByRole('button', { name: 'App Lock, Widgets & Server' }));
      expect(openAppSettings).toHaveBeenCalledTimes(1);
    } finally {
      delete window.NoteCraftAndroid;
    }
  });

  it('opens bottom-right quick create & action menu and creates new document types', async () => {
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/items' && init?.method === 'POST') {
        return new Response(
          JSON.stringify({
            id: 'db-created-1',
            type: 'database',
            title: 'Untitled Database',
            parent_id: null,
            owner_id: 'u1',
            owner_username: 'admin',
            access_role: 'owner',
            properties: {},
            content: {},
            search_text: '',
            sort_order: 0,
            is_archived: false,
            created_at: 1,
            updated_at: 1,
          }),
          { status: 201 },
        );
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await screen.findByText('Your local-first second brain');

    const fab = screen.getByRole('button', { name: 'Quick create and actions' });
    fireEvent.click(fab);

    const menu = screen.getByRole('menu', { name: 'Create and quick actions' });
    expect(menu).toBeTruthy();
    expect(screen.getByRole('menuitem', { name: /New Note/i })).toBeTruthy();
    expect(screen.getByRole('menuitem', { name: /New Whiteboard/i })).toBeTruthy();
    expect(screen.getByRole('menuitem', { name: /Today's Daily Note/i })).toBeTruthy();
    expect(screen.getByRole('menuitem', { name: /Export Workspace/i })).toBeTruthy();

    fireEvent.click(screen.getByRole('menuitem', { name: /New Database/i }));
    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith(
        '/api/v1/items',
        expect.objectContaining({
          method: 'POST',
          body: expect.stringContaining('"database"'),
        }),
      ),
    );
    expect(screen.queryByRole('menu', { name: 'Create and quick actions' })).toBeNull();

    // Opening again and pressing Escape closes the menu cleanly
    fireEvent.click(fab);
    expect(screen.getByRole('menu', { name: 'Create and quick actions' })).toBeTruthy();
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByRole('menu', { name: 'Create and quick actions' })).toBeNull();
  });

  it('detects new Web bundle hash changes while ignoring matching or failed fetches', async () => {
    expect(
      extractIndexAssetPath('<!doctype html><script type="module" src="/assets/index-NEW123.js"></script>'),
    ).toBe('/assets/index-NEW123.js');

    const sameFetch = vi.fn().mockResolvedValue(
      new Response('<script type="module" src="/assets/index-OLD111.js"></script>', { status: 200 }),
    );
    expect(
      await checkForWebUpdate({ currentSrc: '/assets/index-OLD111.js', fetchFn: sameFetch }),
    ).toBe(false);

    const newerFetch = vi.fn().mockResolvedValue(
      new Response('<script type="module" src="/assets/index-NEW222.js"></script>', { status: 200 }),
    );
    expect(
      await checkForWebUpdate({ currentSrc: '/assets/index-OLD111.js', fetchFn: newerFetch }),
    ).toBe(true);

    const errFetch = vi.fn().mockResolvedValue(new Response('', { status: 503 }));
    expect(
      await checkForWebUpdate({ currentSrc: '/assets/index-OLD111.js', fetchFn: errFetch }),
    ).toBe(false);
  });

  it('removes left-sidebar Create grid and supports Workspaces, nested Folders, and Tag grouping', async () => {
    const serverItems = [
      {
        id: 'ws-1',
        type: 'workspace',
        title: 'Engineering',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 1,
        updated_at: 10,
      },
      {
        id: 'fld-1',
        type: 'folder',
        title: 'Architecture',
        parent_id: 'ws-1',
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 2,
        updated_at: 20,
      },
      {
        id: 'fld-2',
        type: 'folder',
        title: 'RFCs',
        parent_id: 'fld-1',
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 3,
        updated_at: 30,
      },
      {
        id: 'note-1',
        type: 'note',
        title: 'API Spec',
        parent_id: 'fld-2',
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: { tags: ['backend/rust'], inline_tags: ['security'] },
        content: { type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: '#security' }] }] },
        search_text: 'security',
        sort_order: 0,
        is_archived: false,
        created_at: 4,
        updated_at: 40,
      },
      {
        id: 'note-outside',
        type: 'note',
        title: 'Grocery List',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: { type: 'doc', content: [] },
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 5,
        updated_at: 5,
      },
    ];

    const fetchMock = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/items' && (!init?.method || init.method === 'GET')) {
        return new Response(JSON.stringify(serverItems), { status: 200 });
      }
      if (url.startsWith('/api/v1/items/fld-1') && init?.method === 'PATCH') {
        const body = JSON.parse(String(init.body));
        const updated = { ...serverItems[1]!, ...body };
        return new Response(JSON.stringify(updated), { status: 200 });
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await waitFor(() => expect(screen.getAllByText('API Spec').length).toBeGreaterThan(0));

    // Left sidebar Create box must no longer appear
    expect(screen.queryByText('Create')).toBeNull();

    // Workspace filter scopes tree cleanly to Engineering
    const wsSelect = screen.getByLabelText('Active workspace');
    expect(screen.getByText('Grocery List')).toBeTruthy();
    fireEvent.change(wsSelect, { target: { value: 'ws-1' } });
    expect(screen.queryByText('Grocery List')).toBeNull();
    expect(screen.getAllByText('RFCs').length).toBeGreaterThan(0);

    // Collapsing Architecture hides nested RFCs subfolder
    fireEvent.click(screen.getByRole('button', { name: 'Collapse Architecture' }));
    expect(screen.queryByText('RFCs')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Expand Architecture' }));
    expect(screen.getAllByText('RFCs').length).toBeGreaterThan(0);

    // Clicking Tags tab groups items by nested #tags
    fireEvent.click(screen.getByRole('tab', { name: /Tags/i }));
    await screen.findByText('backend');
    expect(screen.getByText('rust')).toBeTruthy();
    expect(screen.getByText('security')).toBeTruthy();

    // Organizing an item allows renaming/moving/tagging
    fireEvent.click(screen.getByRole('tab', { name: /Folders/i }));
    fireEvent.click(screen.getByRole('button', { name: 'Organize Architecture' }));
    await screen.findByRole('heading', { name: /Organize & Tag/i });
    fireEvent.change(screen.getByLabelText('New tag name'), { target: { value: 'Infra/Core' } });
    fireEvent.click(screen.getByRole('button', { name: 'Add Tag' }));
    fireEvent.click(screen.getByRole('button', { name: 'Save Changes' }));

    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith(
        '/api/v1/items/fld-1',
        expect.objectContaining({
          method: 'PATCH',
          body: expect.stringContaining('infra/core'),
        }),
      ),
    );
  });

  it('shows locked workspace badge, unlocks with recovery fallback, and manages lock in OrganizeModal', async () => {
    let unlocked = false;
    let hasLock = true;
    const lockedWs = {
      id: 'ws-sec',
      type: 'workspace',
      title: 'Secret Vault',
      parent_id: null,
      owner_id: 'u1',
      owner_username: 'admin',
      access_role: 'owner',
      properties: {},
      content: {},
      search_text: '',
      sort_order: 0,
      is_archived: false,
      created_at: 1,
      updated_at: 1,
    };
    const hiddenChild = {
      id: 'n-secret',
      type: 'note',
      title: 'Keys Inventory',
      parent_id: 'ws-sec',
      owner_id: 'u1',
      owner_username: 'admin',
      access_role: 'owner',
      properties: {},
      content: { type: 'doc', content: [] },
      search_text: '',
      sort_order: 1,
      is_archived: false,
      created_at: 2,
      updated_at: 2,
    };

    const fetchMock = vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/items' && (!init?.method || init.method === 'GET')) {
        return new Response(JSON.stringify(unlocked ? [lockedWs, hiddenChild] : [lockedWs]), {
          status: 200,
        });
      }
      if (url === '/api/v1/workspaces/locks') {
        return new Response(
          JSON.stringify([
            {
              workspace_id: 'ws-sec',
              title: 'Secret Vault',
              is_owner: true,
              is_locked: hasLock,
              is_unlocked: hasLock ? unlocked : true,
              unlocked_until: unlocked ? 9999999999 : null,
            },
          ]),
          { status: 200 },
        );
      }
      if (url === '/api/v1/workspaces/ws-sec/unlock' && init?.method === 'POST') {
        unlocked = true;
        return new Response(
          JSON.stringify({
            workspace_id: 'ws-sec',
            title: 'Secret Vault',
            is_owner: true,
            is_locked: true,
            is_unlocked: true,
            unlocked_until: 9999999999,
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/workspaces/ws-sec/relock' && init?.method === 'POST') {
        unlocked = false;
        return new Response(null, { status: 204 });
      }
      if (url === '/api/v1/workspaces/ws-sec/lock' && init?.method === 'PUT') {
        hasLock = true;
        unlocked = true;
        return new Response(
          JSON.stringify({
            workspace_id: 'ws-sec',
            title: 'Secret Vault',
            is_owner: true,
            is_locked: true,
            is_unlocked: true,
            unlocked_until: 9999999999,
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/workspaces/ws-sec/lock' && init?.method === 'DELETE') {
        hasLock = false;
        unlocked = true;
        return new Response(null, { status: 204 });
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await screen.findByLabelText('Secret Vault locked');
    await screen.findByText('Workspace Locked');
    expect(screen.queryByText('Keys Inventory')).toBeNull();

    // Unlock using owner account recovery checkbox
    fireEvent.click(screen.getByLabelText(/Recover access using owner account login password/i));
    fireEvent.change(screen.getByLabelText('Workspace unlock password'), {
      target: { value: 'owner-account-pass' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Unlock Workspace' }));

    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith(
        '/api/v1/workspaces/ws-sec/unlock',
        expect.objectContaining({
          method: 'POST',
          body: JSON.stringify({ password: 'owner-account-pass', recovery: true }),
        }),
      ),
    );
    await waitFor(() => expect(screen.getAllByText('Keys Inventory').length).toBeGreaterThan(0));

    // Open Organize modal on workspace and remove lock via account password
    fireEvent.click(screen.getByRole('button', { name: 'Organize Secret Vault' }));
    await screen.findByRole('heading', { name: /Organize & Tag/i });
    fireEvent.change(screen.getByLabelText('Current workspace lock or account password'), {
      target: { value: 'owner-account-pass' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Remove Lock' }));

    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith(
        '/api/v1/workspaces/ws-sec/lock',
        expect.objectContaining({
          method: 'DELETE',
          body: JSON.stringify({ current_password: 'owner-account-pass' }),
        }),
      ),
    );
    await waitFor(() => expect(screen.getByText('Not locked')).toBeTruthy());

    // Re-enable lock in OrganizeModal, close, then relock from FolderView
    fireEvent.change(screen.getByLabelText('New workspace lock password'), {
      target: { value: 'vault-secret-2' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Enable Workspace Lock' }));
    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith(
        '/api/v1/workspaces/ws-sec/lock',
        expect.objectContaining({
          method: 'PUT',
          body: JSON.stringify({ password: 'vault-secret-2' }),
        }),
      ),
    );

    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Relock' }));
    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith(
        '/api/v1/workspaces/ws-sec/relock',
        expect.objectContaining({ method: 'POST' }),
      ),
    );
    await screen.findByText('Workspace Locked');
  });

  it('associates new notes and deep-linked creations with the selected workspace instead of general root', async () => {
    window.history.replaceState({}, '', '/?workspace=ws-b&action=new-note');
    const serverItems = [
      {
        id: 'ws-a',
        type: 'workspace',
        title: 'Personal',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
      {
        id: 'ws-b',
        type: 'workspace',
        title: 'Work',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 1,
        is_archived: false,
        created_at: 2,
        updated_at: 2,
      },
      {
        id: 'n-gen',
        type: 'note',
        title: 'Legacy General',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: { type: 'doc', content: [] },
        search_text: '',
        sort_order: 2,
        is_archived: false,
        created_at: 3,
        updated_at: 3,
      },
    ];

    const createdPayloads: Array<Record<string, unknown>> = [];
    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/items' && (!init?.method || init.method === 'GET')) {
        return new Response(JSON.stringify(serverItems), { status: 200 });
      }
      if (url === '/api/v1/items' && init?.method === 'POST') {
        const body = JSON.parse(String(init.body ?? '{}')) as Record<string, unknown>;
        createdPayloads.push(body);
        return new Response(
          JSON.stringify({
            id: `created-${createdPayloads.length}`,
            type: body.type,
            title: body.title,
            parent_id: body.parent_id ?? null,
            owner_id: 'u1',
            owner_username: 'admin',
            access_role: 'owner',
            properties: {},
            content: body.content ?? {},
            search_text: '',
            sort_order: 10,
            is_archived: false,
            created_at: 10,
            updated_at: 10,
          }),
          { status: 201 },
        );
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await waitFor(() => expect(createdPayloads.length).toBe(1));
    expect(createdPayloads[0]?.parent_id).toBe('ws-b');
    expect(localStorage.getItem('notecraft-active-workspace')).toBe('ws-b');

    // Switch back to workspace A via dropdown and create a folder via FAB -> created inside ws-a
    fireEvent.change(screen.getByLabelText('Active workspace'), { target: { value: 'ws-a' } });
    expect(localStorage.getItem('notecraft-active-workspace')).toBe('ws-a');

    fireEvent.click(screen.getByRole('button', { name: 'Quick create and actions' }));
    await screen.findByText('Create in Personal');
    fireEvent.click(screen.getByRole('menuitem', { name: 'New Folder' }));

    await waitFor(() => expect(createdPayloads.length).toBe(2));
    expect(createdPayloads[1]?.parent_id).toBe('ws-a');
  });

  it('syncs unlocked opened notes to NoteCraftAndroid.syncBubbleContext and handles window.notecraftOpenItem', async () => {
    const syncSpy = vi.fn();
    const popOutSpy = vi.fn();
    (window as Window).NoteCraftAndroid = {
      openAppSettings: vi.fn(),
      lockApp: vi.fn(),
      syncBubbleContext: syncSpy,
      popOutBubble: popOutSpy,
    };

    const serverItems = [
      {
        id: 'ws-open',
        type: 'workspace',
        title: 'Work',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
      {
        id: 'ws-locked',
        type: 'workspace',
        title: 'Vault',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 1,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
      {
        id: 'note-1',
        type: 'note',
        title: 'Sprint Notes',
        parent_id: 'ws-open',
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: { type: 'doc', content: [] },
        search_text: '',
        sort_order: 2,
        is_archived: false,
        created_at: 2,
        updated_at: 2,
      },
      {
        id: 'note-secret',
        type: 'note',
        title: 'Vault Pin',
        parent_id: 'ws-locked',
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: { type: 'doc', content: [] },
        search_text: '',
        sort_order: 3,
        is_archived: false,
        created_at: 3,
        updated_at: 3,
      },
    ];

    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/items') {
        return new Response(JSON.stringify(serverItems), { status: 200 });
      }
      if (url === '/api/v1/workspaces/locks') {
        return new Response(
          JSON.stringify([
            {
              workspace_id: 'ws-locked',
              title: 'Vault',
              is_locked: true,
              is_unlocked: false,
              is_owner: true,
            },
          ]),
          { status: 200 },
        );
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await waitFor(() => expect(screen.getAllByText('Sprint Notes').length).toBeGreaterThan(0));

    window.notecraftOpenItem?.('note-secret');
    window.notecraftOpenItem?.('note-1');

    await waitFor(() => {
      expect(syncSpy).toHaveBeenCalled();
      const lastArg = syncSpy.mock.calls.at(-1)?.[0] as string;
      const parsed = JSON.parse(lastArg) as {
        activeNoteId: string | null;
        openedIds: string[];
      };
      expect(parsed.activeNoteId).toBe('note-1');
      expect(parsed.openedIds).toContain('note-1');
      expect(parsed.openedIds).not.toContain('note-secret');
    });

    fireEvent.click(screen.getByRole('button', { name: 'Pop out note as bubble' }));
    expect(popOutSpy).toHaveBeenCalledWith('note-1');

    delete (window as Window).NoteCraftAndroid;
  });

  it('lists and toggles unlocked tasks in the sidebar My Tasks tab', async () => {
    const patchBodies: Array<Record<string, unknown>> = [];
    const serverItems = [
      {
        id: 'ws-work',
        type: 'workspace',
        title: 'Work',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 0,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
      {
        id: 'ws-priv',
        type: 'workspace',
        title: 'Private',
        parent_id: null,
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {},
        search_text: '',
        sort_order: 1,
        is_archived: false,
        created_at: 1,
        updated_at: 1,
      },
      {
        id: 'n-open',
        type: 'note',
        title: 'Launch Checklist',
        parent_id: 'ws-work',
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {
          type: 'doc',
          content: [
            {
              type: 'taskList',
              content: [
                {
                  type: 'taskItem',
                  attrs: { checked: false },
                  content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Verify OTA feed' }] }],
                },
              ],
            },
          ],
        },
        search_text: 'Verify OTA feed',
        sort_order: 2,
        is_archived: false,
        created_at: 2,
        updated_at: 2,
      },
      {
        id: 'n-hidden',
        type: 'note',
        title: 'Vault',
        parent_id: 'ws-priv',
        owner_id: 'u1',
        owner_username: 'admin',
        access_role: 'owner',
        properties: {},
        content: {
          type: 'doc',
          content: [
            {
              type: 'taskList',
              content: [
                {
                  type: 'taskItem',
                  attrs: { checked: false },
                  content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Secret todo' }] }],
                },
              ],
            },
          ],
        },
        search_text: 'Secret todo',
        sort_order: 3,
        is_archived: false,
        created_at: 3,
        updated_at: 3,
      },
    ];

    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
      const url = typeof input === 'string' ? input : input.toString();
      if (url === '/api/v1/auth/me') {
        return new Response(
          JSON.stringify({
            authenticated: true,
            needs_setup: false,
            user: {
              id: 'u1',
              username: 'admin',
              role: 'admin',
              is_active: true,
              quota_bytes: 524288000,
              used_bytes: 100,
            },
          }),
          { status: 200 },
        );
      }
      if (url === '/api/v1/items') {
        return new Response(JSON.stringify(serverItems), { status: 200 });
      }
      if (url === '/api/v1/items/n-open' && init?.method === 'PATCH') {
        const body = JSON.parse(String(init.body || '{}')) as Record<string, unknown>;
        patchBodies.push(body);
        return new Response(JSON.stringify({ ...serverItems[2], ...body }), { status: 200 });
      }
      if (url === '/api/v1/workspaces/locks') {
        return new Response(
          JSON.stringify([
            {
              workspace_id: 'ws-priv',
              title: 'Private',
              is_locked: true,
              is_unlocked: false,
              is_owner: true,
            },
          ]),
          { status: 200 },
        );
      }
      return new Response(JSON.stringify([]), { status: 200 });
    });

    render(<Shell />);
    await waitFor(() => expect(screen.getAllByText('Launch Checklist').length).toBeGreaterThan(0));

    fireEvent.click(screen.getByRole('tab', { name: /Tasks/i }));
    await waitFor(() => {
      expect(screen.getByText('My Tasks (1 open)')).toBeTruthy();
      expect(screen.getAllByText('Verify OTA feed').length).toBeGreaterThanOrEqual(2);
    });
    expect(screen.queryByText('Secret todo')).toBeNull();

    fireEvent.click(screen.getByRole('checkbox', { name: 'Toggle task Verify OTA feed' }));
    await waitFor(() => expect(patchBodies).toHaveLength(1));
  });
});
