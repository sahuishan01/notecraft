import type {
  CreateItemInput,
  Item,
  PluginStateRecord,
  UpdateItemInput,
} from '../sdk';
import { getLocalApiUrl, isTauriDesktop } from './desktopBridge';

export interface AuthUser {
  id: string;
  username: string;
  role: 'admin' | 'user';
  is_active: boolean;
  quota_bytes: number;
  used_bytes: number;
}

export interface AuthMeResponse {
  authenticated: boolean;
  needs_setup: boolean;
  user: AuthUser | null;
}

export interface UserLookupItem {
  id: string;
  username: string;
}

export interface UserSummary {
  id: string;
  username: string;
  role: 'admin' | 'user';
  is_active: boolean;
  quota_bytes: number;
  used_bytes: number;
  item_count: number;
  created_at: number;
}

export interface ShareEntry {
  user_id: string;
  username: string;
  permission: 'view' | 'edit';
  created_at: number;
}

export interface PublicShareStatus {
  active: boolean;
  created_at: number | null;
}

export interface CreatedPublicShare {
  token: string;
  path: string;
  created_at: number;
}

export interface PublicSharedRecord {
  id: string;
  type: string;
  title: string;
  properties: Record<string, unknown>;
  content: Record<string, unknown>;
  created_at: number;
  updated_at: number;
}

export interface PublicSharedItemResponse {
  id: string;
  type: string;
  title: string;
  properties: Record<string, unknown>;
  content: Record<string, unknown>;
  created_at: number;
  updated_at: number;
  records: PublicSharedRecord[];
}

export interface AppUpdateConfig {
  mode: 'github_releases' | 'manual' | 'disabled';
  github_repo: string;
  tag_prefix: string;
  manual_version_name: string;
  manual_version_code: number;
  manual_apk_url: string;
  manual_sha256: string;
  manual_notes: string;
  mandatory: boolean;
}

export interface WorkspaceLockStatus {
  workspace_id: string;
  title: string;
  is_owner: boolean;
  is_locked: boolean;
  is_unlocked: boolean;
  unlocked_until: number | null;
}

export class ApiError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

const DESKTOP_TOKEN_KEY = 'notecraft-desktop-session-token';

function getDesktopToken(): string | null {
  if (!isTauriDesktop()) return null;
  try {
    return localStorage.getItem(DESKTOP_TOKEN_KEY);
  } catch {
    return null;
  }
}

export function setDesktopToken(token: string | null): void {
  if (!isTauriDesktop()) return;
  try {
    if (token) {
      localStorage.setItem(DESKTOP_TOKEN_KEY, token);
    } else {
      localStorage.removeItem(DESKTOP_TOKEN_KEY);
    }
  } catch {
    // ignore storage errors
  }
}

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  const isDesktop = isTauriDesktop();
  const base = isDesktop ? ((await getLocalApiUrl()) ?? '') : '';
  const targetUrl = base && url.startsWith('/') ? `${base}${url}` : url;
  const desktopToken = isDesktop ? getDesktopToken() : null;
  const res = await fetch(targetUrl, {
    credentials: base ? 'include' : 'same-origin',
    ...init,
    headers: {
      'Content-Type': 'application/json',
      ...(isDesktop ? { 'X-Client-Mode': 'desktop' } : {}),
      ...(desktopToken ? { Authorization: `Bearer ${desktopToken}` } : {}),
      ...(init?.headers ?? {}),
    },
  });

  if (!res.ok) {
    if (res.status === 401 && !url.startsWith('/api/v1/auth/') && !url.startsWith('/api/v1/public/')) {
      setDesktopToken(null);
      window.dispatchEvent(new CustomEvent('notecraft:unauthorized'));
    }
    let message = `HTTP ${res.status}`;
    try {
      const body = (await res.json()) as { error?: string };
      if (body.error) {
        message = body.error;
      }
    } catch {
      // keep default status error
    }
    throw new ApiError(res.status, message);
  }

  if (res.status === 204) {
    return undefined as T;
  }

  return (await res.json()) as T;
}

export const api = {
  auth: {
    me(): Promise<AuthMeResponse> {
      return request<AuthMeResponse>('/api/v1/auth/me');
    },
    async register(username: string, password: string): Promise<AuthUser> {
      const res = await request<AuthUser & { token?: string }>('/api/v1/auth/register', {
        method: 'POST',
        body: JSON.stringify({ username, password }),
      });
      if (res.token) setDesktopToken(res.token);
      return res;
    },
    async login(username: string, password: string): Promise<AuthUser> {
      const res = await request<AuthUser & { token?: string }>('/api/v1/auth/login', {
        method: 'POST',
        body: JSON.stringify({ username, password }),
      });
      if (res.token) setDesktopToken(res.token);
      return res;
    },
    async logout(): Promise<void> {
      try {
        await request<void>('/api/v1/auth/logout', { method: 'POST' });
      } finally {
        setDesktopToken(null);
      }
    },
    changePassword(current_password: string, new_password: string): Promise<void> {
      return request<void>('/api/v1/auth/password', {
        method: 'POST',
        body: JSON.stringify({ current_password, new_password }),
      });
    },
  },
  users: {
    lookup(q = ''): Promise<UserLookupItem[]> {
      const qs = q ? `?q=${encodeURIComponent(q)}` : '';
      return request<UserLookupItem[]>(`/api/v1/users/lookup${qs}`);
    },
  },
  admin: {
    listUsers(): Promise<UserSummary[]> {
      return request<UserSummary[]>('/api/v1/admin/users');
    },
    createUser(input: {
      username: string;
      password: string;
      role?: 'admin' | 'user';
      quota_bytes?: number;
    }): Promise<UserSummary> {
      return request<UserSummary>('/api/v1/admin/users', {
        method: 'POST',
        body: JSON.stringify(input),
      });
    },
    updateUser(
      id: string,
      patch: { role?: 'admin' | 'user'; is_active?: boolean; quota_bytes?: number; password?: string },
    ): Promise<UserSummary> {
      return request<UserSummary>(`/api/v1/admin/users/${encodeURIComponent(id)}`, {
        method: 'PATCH',
        body: JSON.stringify(patch),
      });
    },
    deleteUser(id: string): Promise<void> {
      return request<void>(`/api/v1/admin/users/${encodeURIComponent(id)}`, {
        method: 'DELETE',
      });
    },
    getUpdateConfig(): Promise<AppUpdateConfig> {
      return request<AppUpdateConfig>('/api/v1/admin/update-config');
    },
    saveUpdateConfig(cfg: Partial<AppUpdateConfig> & { mode: AppUpdateConfig['mode'] }): Promise<AppUpdateConfig> {
      return request<AppUpdateConfig>('/api/v1/admin/update-config', {
        method: 'PUT',
        body: JSON.stringify(cfg),
      });
    },
  },
  items: {
    list(params?: { type?: string; parent_id?: string | null; q?: string }): Promise<Item[]> {
      const sp = new URLSearchParams();
      if (params?.type) sp.set('type', params.type);
      if (params?.parent_id !== undefined) {
        sp.set('parent_id', params.parent_id === null ? 'null' : params.parent_id);
      }
      if (params?.q) sp.set('q', params.q);
      const qs = sp.toString();
      return request<Item[]>(`/api/v1/items${qs ? `?${qs}` : ''}`);
    },
    get(id: string): Promise<Item> {
      return request<Item>(`/api/v1/items/${encodeURIComponent(id)}`);
    },
    create(input: CreateItemInput): Promise<Item> {
      return request<Item>('/api/v1/items', {
        method: 'POST',
        body: JSON.stringify(input),
      });
    },
    update(id: string, patch: UpdateItemInput): Promise<Item> {
      return request<Item>(`/api/v1/items/${encodeURIComponent(id)}`, {
        method: 'PATCH',
        body: JSON.stringify(patch),
      });
    },
    remove(id: string): Promise<void> {
      return request<void>(`/api/v1/items/${encodeURIComponent(id)}`, {
        method: 'DELETE',
      });
    },
    setLinks(sourceId: string, targetIds: string[], relation = 'mentions'): Promise<void> {
      return request<void>(`/api/v1/items/${encodeURIComponent(sourceId)}/links`, {
        method: 'PUT',
        body: JSON.stringify({ target_ids: targetIds, relation }),
      });
    },
    getBacklinks(targetId: string): Promise<Item[]> {
      return request<Item[]>(`/api/v1/items/${encodeURIComponent(targetId)}/backlinks`);
    },
    shares: {
      list(itemId: string): Promise<ShareEntry[]> {
        return request<ShareEntry[]>(`/api/v1/items/${encodeURIComponent(itemId)}/shares`);
      },
      upsert(itemId: string, userId: string, permission: 'view' | 'edit'): Promise<void> {
        return request<void>(`/api/v1/items/${encodeURIComponent(itemId)}/shares`, {
          method: 'PUT',
          body: JSON.stringify({ user_id: userId, permission }),
        });
      },
      remove(itemId: string, userId: string): Promise<void> {
        return request<void>(
          `/api/v1/items/${encodeURIComponent(itemId)}/shares/${encodeURIComponent(userId)}`,
          { method: 'DELETE' },
        );
      },
    },
    publicShare: {
      status(itemId: string): Promise<PublicShareStatus> {
        return request<PublicShareStatus>(
          `/api/v1/items/${encodeURIComponent(itemId)}/public-share`,
        );
      },
      createOrRotate(itemId: string): Promise<CreatedPublicShare> {
        return request<CreatedPublicShare>(
          `/api/v1/items/${encodeURIComponent(itemId)}/public-share`,
          { method: 'POST' },
        );
      },
      revoke(itemId: string): Promise<void> {
        return request<void>(`/api/v1/items/${encodeURIComponent(itemId)}/public-share`, {
          method: 'DELETE',
        });
      },
    },
  },
  publicShare: {
    get(token: string): Promise<PublicSharedItemResponse> {
      return request<PublicSharedItemResponse>(
        `/api/v1/public/items/${encodeURIComponent(token)}`,
      );
    },
  },
  workspaces: {
    locks(): Promise<WorkspaceLockStatus[]> {
      return request<WorkspaceLockStatus[]>('/api/v1/workspaces/locks');
    },
    setLock(id: string, password: string, current_password?: string): Promise<WorkspaceLockStatus> {
      return request<WorkspaceLockStatus>(`/api/v1/workspaces/${encodeURIComponent(id)}/lock`, {
        method: 'PUT',
        body: JSON.stringify({ password, ...(current_password ? { current_password } : {}) }),
      });
    },
    removeLock(id: string, current_password: string): Promise<void> {
      return request<void>(`/api/v1/workspaces/${encodeURIComponent(id)}/lock`, {
        method: 'DELETE',
        body: JSON.stringify({ current_password }),
      });
    },
    unlock(id: string, password: string, recovery = false): Promise<WorkspaceLockStatus> {
      return request<WorkspaceLockStatus>(`/api/v1/workspaces/${encodeURIComponent(id)}/unlock`, {
        method: 'POST',
        body: JSON.stringify({ password, recovery }),
      });
    },
    relock(id: string): Promise<void> {
      return request<void>(`/api/v1/workspaces/${encodeURIComponent(id)}/relock`, {
        method: 'POST',
      });
    },
    relockAll(): Promise<void> {
      return request<void>('/api/v1/workspaces/relock-all', { method: 'POST' });
    },
  },
  plugins: {
    list(): Promise<PluginStateRecord[]> {
      return request<PluginStateRecord[]>('/api/v1/plugins');
    },
    setEnabled(id: string, enabled: boolean, settings: Record<string, unknown> = {}): Promise<PluginStateRecord> {
      return request<PluginStateRecord>(`/api/v1/plugins/${encodeURIComponent(id)}`, {
        method: 'PUT',
        body: JSON.stringify({ enabled, settings }),
      });
    },
    async getKv<T = unknown>(pluginId: string, key: string): Promise<T | null> {
      const data = await request<{ value: T | null }>(
        `/api/v1/plugins/${encodeURIComponent(pluginId)}/kv/${encodeURIComponent(key)}`,
      );
      return data.value;
    },
    setKv(pluginId: string, key: string, value: unknown): Promise<void> {
      return request<void>(
        `/api/v1/plugins/${encodeURIComponent(pluginId)}/kv/${encodeURIComponent(key)}`,
        {
          method: 'PUT',
          body: JSON.stringify({ value }),
        },
      );
    },
  },
  tokens: {
    list(): Promise<ApiTokenSummary[]> {
      return request<ApiTokenSummary[]>('/api/v1/tokens');
    },
    create(name: string, expires_in_days?: number): Promise<CreatedApiToken> {
      return request<CreatedApiToken>('/api/v1/tokens', {
        method: 'POST',
        body: JSON.stringify({ name, ...(expires_in_days ? { expires_in_days } : {}) }),
      });
    },
    revoke(id: string): Promise<void> {
      return request<void>(`/api/v1/tokens/${encodeURIComponent(id)}`, {
        method: 'DELETE',
      });
    },
  },
};

export interface ApiTokenSummary {
  id: string;
  name: string;
  token_prefix: string;
  scopes: string;
  last_used_at: number | null;
  expires_at: number | null;
  created_at: number;
}

export interface CreatedApiToken extends ApiTokenSummary {
  token: string;
}
