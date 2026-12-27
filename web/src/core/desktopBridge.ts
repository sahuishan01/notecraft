export interface DesktopSyncStatus {
  local_api_url: string;
  db_path: string;
  remote_url: string;
  remote_authenticated: boolean;
  remote_username: string | null;
  state: 'synced' | 'syncing' | 'offline' | 'auth_required' | 'idle';
  last_synced_at: number | null;
  last_error: string | null;
  pending_changes: number;
}

export interface DesktopSettings {
  local_port: number;
  active_local_port: number;
  remote_url: string;
  sync_interval_secs: number;
  auto_sync: boolean;
  auto_update: boolean;
  app_lock_enabled: boolean;
  start_minimized: boolean;
  show_bubble_on_start: boolean;
  db_path: string;
  restart_required: boolean;
}

export interface UpdateDesktopSettingsInput {
  local_port: number;
  remote_url: string;
  sync_interval_secs: number;
  auto_sync: boolean;
  auto_update: boolean;
  app_lock_enabled: boolean;
  start_minimized: boolean;
  show_bubble_on_start: boolean;
}

export interface DesktopUpdateStatus {
  current_version: string;
  latest_version: string | null;
  update_available: boolean;
  release_url: string | null;
  download_url: string | null;
  asset_name: string | null;
  release_notes: string | null;
  state: 'idle' | 'checking' | 'up_to_date' | 'available' | 'downloading' | 'ready' | 'error';
  error: string | null;
}

interface TauriInternals {
  invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

let cachedLocalApiUrlPromise: Promise<string | null> | null = null;

export function isTauriDesktop(): boolean {
  return typeof window !== 'undefined' && typeof window.__TAURI_INTERNALS__?.invoke === 'function';
}

export async function invokeDesktop<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!isTauriDesktop()) return null;
  return window.__TAURI_INTERNALS__!.invoke<T>(cmd, args);
}

export function getLocalApiUrl(): Promise<string | null> {
  if (!isTauriDesktop()) return Promise.resolve(null);
  if (!cachedLocalApiUrlPromise) {
    cachedLocalApiUrlPromise = invokeDesktop<string>('get_local_api_url').catch(() => null);
  }
  return cachedLocalApiUrlPromise;
}

export async function getDesktopSyncStatus(): Promise<DesktopSyncStatus | null> {
  return invokeDesktop<DesktopSyncStatus>('get_sync_status');
}

export async function triggerDesktopSync(): Promise<DesktopSyncStatus | null> {
  return invokeDesktop<DesktopSyncStatus>('sync_now');
}

export async function loginDesktopRemote(
  remoteUrl: string,
  username: string,
  password: string,
): Promise<DesktopSyncStatus | null> {
  return invokeDesktop<DesktopSyncStatus>('remote_login', {
    remoteUrl,
    username,
    password,
  });
}

export async function logoutDesktopRemote(): Promise<DesktopSyncStatus | null> {
  return invokeDesktop<DesktopSyncStatus>('remote_logout');
}

export async function getDesktopSettings(): Promise<DesktopSettings | null> {
  return invokeDesktop<DesktopSettings>('get_desktop_settings');
}

export async function updateDesktopSettings(
  input: UpdateDesktopSettingsInput,
): Promise<DesktopSettings | null> {
  return invokeDesktop<DesktopSettings>('update_desktop_settings', { input });
}

export async function popOutDesktopNote(itemId: string, title?: string): Promise<void> {
  await invokeDesktop<void>('pop_out_note', { itemId, title: title ?? null });
}

export async function toggleDesktopBubble(): Promise<boolean | null> {
  return invokeDesktop<boolean>('toggle_floating_bubble');
}

export async function getDesktopAutoSession(): Promise<string | null> {
  return invokeDesktop<string | null>('get_or_create_desktop_session');
}

export async function getDesktopUpdateStatus(): Promise<DesktopUpdateStatus | null> {
  return invokeDesktop<DesktopUpdateStatus>('get_update_status');
}

export async function checkDesktopUpdates(): Promise<DesktopUpdateStatus | null> {
  return invokeDesktop<DesktopUpdateStatus>('check_desktop_updates');
}

export async function installDesktopUpdate(): Promise<DesktopUpdateStatus | null> {
  return invokeDesktop<DesktopUpdateStatus>('install_desktop_update');
}
