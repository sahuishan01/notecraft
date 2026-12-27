import { useState, type FormEvent } from 'react';
import { AdminSettingsContent } from './AdminPanel';
import { getAndroidBridge } from './androidBridge';
import { api, formatBytes, type AuthUser } from './api';
import { isTauriDesktop } from './desktopBridge';
import { DesktopSettingsTab } from './DesktopSettingsTab';
import { Icon } from './icons';
import { McpTokensSettings } from './McpTokensSettings';
import { PluginSettingsContent } from './PluginSettings';
import type { PluginHost } from './pluginHost';
import type { EditorFont, FontScale, LineWidth, ThemeMode, WorkspacePreferences } from './theme';

export type SettingsTab = 'general' | 'plugins' | 'mcp' | 'desktop' | 'admin';

interface SettingsPanelProps {
  user: AuthUser;
  host: PluginHost;
  initialTab?: SettingsTab;
  theme: ThemeMode;
  onToggleTheme: () => void;
  prefs: WorkspacePreferences;
  onUpdatePrefs: (patch: Partial<WorkspacePreferences>) => void;
  onNotify: (msg: string, level?: 'info' | 'success' | 'error') => void;
  onQuotaChanged: () => void;
  onLogout: () => void;
  onClose: () => void;
}

export function SettingsPanel({
  user,
  host,
  initialTab = 'general',
  theme,
  onToggleTheme,
  prefs,
  onUpdatePrefs,
  onNotify,
  onQuotaChanged,
  onLogout,
  onClose,
}: SettingsPanelProps) {
  const [tab, setTab] = useState<SettingsTab>(
    initialTab === 'admin' && user.role !== 'admin' ? 'general' : initialTab,
  );
  const [currentPw, setCurrentPw] = useState('');
  const [newPw, setNewPw] = useState('');
  const [confirmPw, setConfirmPw] = useState('');
  const [savingPw, setSavingPw] = useState(false);
  const [pwError, setPwError] = useState<string | null>(null);

  const androidBridge = getAndroidBridge();
  const enabledCount = host.getPluginList().filter((p) => p.enabled).length;

  const handlePasswordSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setPwError(null);
    if (newPw.length < 8) {
      setPwError('New password must be at least 8 characters.');
      return;
    }
    if (newPw !== confirmPw) {
      setPwError('New passwords do not match.');
      return;
    }
    setSavingPw(true);
    try {
      await api.auth.changePassword(currentPw, newPw);
      setCurrentPw('');
      setNewPw('');
      setConfirmPw('');
      onNotify('Password updated successfully.', 'success');
    } catch (err) {
      setPwError((err as Error).message);
    } finally {
      setSavingPw(false);
    }
  };

  return (
    <div className="nc-modal-overlay" onClick={onClose}>
      <div
        className={`nc-modal ${tab === 'admin' ? 'nc-modal--wide' : ''}`}
        role="dialog"
        aria-modal="true"
        aria-label="Settings"
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px' }}>
          <h2 style={{ margin: 0, fontSize: '18px', fontWeight: 700 }}>Settings</h2>
          <button
            type="button"
            className="nc-icon-btn"
            aria-label="Close settings"
            onClick={onClose}
          >
            <Icon name="close" size={18} />
          </button>
        </div>

        {/* Single unified tab strip: General, Plugins, Admin */}
        <div
          role="tablist"
          aria-label="Settings sections"
          style={{
            display: 'flex',
            gap: '6px',
            flexWrap: 'wrap',
            borderBottom: '1px solid var(--nc-border)',
            paddingBottom: '10px',
          }}
        >
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'general'}
            className={`nc-btn ${tab === 'general' ? 'nc-btn-primary' : ''}`}
            onClick={() => setTab('general')}
          >
            <Icon name="settings" size={14} />
            <span>General</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'plugins'}
            className={`nc-btn ${tab === 'plugins' ? 'nc-btn-primary' : ''}`}
            onClick={() => setTab('plugins')}
          >
            <Icon name="plugins" size={14} />
            <span>Plugins ({enabledCount})</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'mcp'}
            className={`nc-btn ${tab === 'mcp' ? 'nc-btn-primary' : ''}`}
            onClick={() => setTab('mcp')}
          >
            <Icon name="lock" size={14} />
            <span>MCP &amp; API</span>
          </button>
          {isTauriDesktop() && (
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'desktop'}
              className={`nc-btn ${tab === 'desktop' ? 'nc-btn-primary' : ''}`}
              onClick={() => setTab('desktop')}
            >
              <Icon name="settings" size={14} />
              <span>Desktop</span>
            </button>
          )}
          {user.role === 'admin' && (
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'admin'}
              className={`nc-btn ${tab === 'admin' ? 'nc-btn-primary' : ''}`}
              onClick={() => setTab('admin')}
            >
              <Icon name="admin" size={14} />
              <span>Admin</span>
            </button>
          )}
        </div>

        {tab === 'general' && (
          <>
            {/* Account & Session */}
            <section
              style={{
                padding: '12px',
                background: 'var(--nc-bg)',
                border: '1px solid var(--nc-border)',
                borderRadius: 'var(--nc-radius)',
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
                gap: '10px',
                flexWrap: 'wrap',
              }}
            >
              <div>
                <div style={{ fontWeight: 600 }}>
                  {user.username} <span className="nc-pill">{user.role}</span>
                </div>
                <div className="nc-mono-meta" style={{ marginTop: '4px' }}>
                  {formatBytes(user.used_bytes)} / {formatBytes(user.quota_bytes)}
                </div>
              </div>
              <button
                type="button"
                className="nc-btn"
                onClick={() => {
                  onClose();
                  onLogout();
                }}
              >
                <Icon name="signout" size={14} />
                <span>Sign out</span>
              </button>
            </section>

            {/* Unified Android App Lock, Widgets & TLS Server entry */}
            {androidBridge && (
              <section
                style={{
                  padding: '14px',
                  background: 'var(--nc-bg)',
                  border: '1px solid var(--nc-border)',
                  borderRadius: 'var(--nc-radius)',
                  display: 'flex',
                  flexDirection: 'column',
                  gap: '10px',
                }}
              >
                <div className="nc-section-label">Android App & Device Security</div>
                <div style={{ fontSize: '12.5px', color: 'var(--nc-text-muted)' }}>
                  Manage biometric lock policies, screenshot protection, widgets, Quick Tiles, OTA updates, and pinned TLS server.
                </div>
                <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
                  <button
                    type="button"
                    className="nc-btn nc-btn-primary"
                    onClick={() => {
                      onClose();
                      androidBridge.openAppSettings();
                    }}
                  >
                    <Icon name="settings" size={14} />
                    <span>App Lock, Widgets & Server</span>
                  </button>
                  {androidBridge.canLock?.() && (
                    <button
                      type="button"
                      className="nc-btn"
                      onClick={() => {
                        onClose();
                        androidBridge.lockApp();
                      }}
                    >
                      <span>Lock Now</span>
                    </button>
                  )}
                  {androidBridge.reloadPage && (
                    <button
                      type="button"
                      className="nc-btn"
                      onClick={() => {
                        onClose();
                        androidBridge.reloadPage?.();
                      }}
                    >
                      <span>Reload App</span>
                    </button>
                  )}
                </div>
              </section>
            )}

            {/* Appearance & Editor Customizations */}
            <section
              style={{
                padding: '14px',
                background: 'var(--nc-bg)',
                border: '1px solid var(--nc-border)',
                borderRadius: 'var(--nc-radius)',
                display: 'flex',
                flexDirection: 'column',
                gap: '12px',
              }}
            >
              <div className="nc-section-label">Appearance & Editor</div>

              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '10px' }}>
                <span>Theme</span>
                <button type="button" className="nc-btn" onClick={onToggleTheme}>
                  <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={14} />
                  <span>{theme === 'dark' ? 'Dark (Forest Slate)' : 'Light (Warm Oatmeal)'}</span>
                </button>
              </div>

              <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
                <span style={{ fontSize: '13px', color: 'var(--nc-text-muted)' }}>Editor Font</span>
                <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
                  {(
                    [
                      ['sans', 'Sans (Inter)'],
                      ['serif', 'Serif (Editorial)'],
                      ['mono', 'Mono (Space Mono)'],
                    ] as Array<[EditorFont, string]>
                  ).map(([val, label]) => (
                    <button
                      key={val}
                      type="button"
                      className={`nc-btn ${prefs.editorFont === val ? 'nc-btn-primary' : ''}`}
                      onClick={() => onUpdatePrefs({ editorFont: val })}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
                <span style={{ fontSize: '13px', color: 'var(--nc-text-muted)' }}>Text Size</span>
                <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
                  {(
                    [
                      ['compact', 'Compact (14px)'],
                      ['standard', 'Standard (15.5px)'],
                      ['comfortable', 'Large (17.5px)'],
                    ] as Array<[FontScale, string]>
                  ).map(([val, label]) => (
                    <button
                      key={val}
                      type="button"
                      className={`nc-btn ${prefs.fontScale === val ? 'nc-btn-primary' : ''}`}
                      onClick={() => onUpdatePrefs({ fontScale: val })}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
                <span style={{ fontSize: '13px', color: 'var(--nc-text-muted)' }}>Page Width</span>
                <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
                  {(
                    [
                      ['narrow', 'Focused (60ch)'],
                      ['balanced', 'Balanced (72ch)'],
                      ['wide', 'Wide (92ch)'],
                    ] as Array<[LineWidth, string]>
                  ).map(([val, label]) => (
                    <button
                      key={val}
                      type="button"
                      className={`nc-btn ${prefs.lineWidth === val ? 'nc-btn-primary' : ''}`}
                      onClick={() => onUpdatePrefs({ lineWidth: val })}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>
            </section>

            {/* Change Password */}
            <form
              onSubmit={handlePasswordSubmit}
              style={{
                padding: '14px',
                background: 'var(--nc-bg)',
                border: '1px solid var(--nc-border)',
                borderRadius: 'var(--nc-radius)',
                display: 'flex',
                flexDirection: 'column',
                gap: '10px',
              }}
            >
              <div className="nc-section-label">Change Password</div>
              <input
                className="nc-input"
                type="password"
                required
                placeholder="Current password"
                autoComplete="current-password"
                value={currentPw}
                onChange={(e) => setCurrentPw(e.target.value)}
              />
              <input
                className="nc-input"
                type="password"
                required
                minLength={8}
                placeholder="New password (min 8 chars)"
                autoComplete="new-password"
                value={newPw}
                onChange={(e) => setNewPw(e.target.value)}
              />
              <input
                className="nc-input"
                type="password"
                required
                minLength={8}
                placeholder="Confirm new password"
                autoComplete="new-password"
                value={confirmPw}
                onChange={(e) => setConfirmPw(e.target.value)}
              />
              {pwError && (
                <div style={{ color: 'var(--nc-danger)', fontSize: '13px' }}>{pwError}</div>
              )}
              <button
                type="submit"
                className="nc-btn nc-btn-primary"
                disabled={savingPw}
                style={{ alignSelf: 'flex-start' }}
              >
                {savingPw ? 'Updating password...' : 'Update Password'}
              </button>
            </form>
          </>
        )}

        {tab === 'plugins' && <PluginSettingsContent host={host} />}

        {tab === 'mcp' && <McpTokensSettings onNotify={onNotify} />}

        {tab === 'desktop' && isTauriDesktop() && <DesktopSettingsTab onNotify={onNotify} />}

        {tab === 'admin' && user.role === 'admin' && (
          <AdminSettingsContent
            currentUser={user}
            onNotify={onNotify}
            onQuotaChanged={onQuotaChanged}
          />
        )}
      </div>
    </div>
  );
}
