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
  start_minimized: boolean;
  db_path: string;
  restart_required: boolean;
}

export interface UpdateDesktopSettingsInput {
  local_port: number;
  remote_url: string;
  sync_interval_secs: number;
  auto_sync: boolean;
  start_minimized: boolean;
}

interface TauriInternals {
  invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

export function isTauriDesktop(): boolean {
  return typeof window !== 'undefined' && typeof window.__TAURI_INTERNALS__?.invoke === 'function';
}

export async function invokeDesktop<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!isTauriDesktop()) return null;
  return window.__TAURI_INTERNALS__!.invoke<T>(cmd, args);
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
