import { useState, type FormEvent } from 'react';
import { api, formatBytes, type AuthUser } from './api';
import { Icon } from './icons';
import type { EditorFont, FontScale, LineWidth, ThemeMode, WorkspacePreferences } from './theme';

interface SettingsPanelProps {
  user: AuthUser;
  theme: ThemeMode;
  onToggleTheme: () => void;
  prefs: WorkspacePreferences;
  onUpdatePrefs: (patch: Partial<WorkspacePreferences>) => void;
  onOpenPlugins: () => void;
  onOpenAdmin?: () => void;
  onNotify: (msg: string, level?: 'info' | 'success' | 'error') => void;
  onClose: () => void;
}

export function SettingsPanel({
  user,
  theme,
  onToggleTheme,
  prefs,
  onUpdatePrefs,
  onOpenPlugins,
  onOpenAdmin,
  onNotify,
  onClose,
}: SettingsPanelProps) {
  const [currentPw, setCurrentPw] = useState('');
  const [newPw, setNewPw] = useState('');
  const [confirmPw, setConfirmPw] = useState('');
  const [savingPw, setSavingPw] = useState(false);
  const [pwError, setPwError] = useState<string | null>(null);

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
        className="nc-modal"
        role="dialog"
        aria-modal="true"
        aria-label="Workspace settings"
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div>
            <h2 style={{ margin: 0, fontSize: '18px', fontWeight: 700 }}>Settings & Customizations</h2>
            <div style={{ fontSize: '13px', color: 'var(--nc-text-muted)', marginTop: '2px' }}>
              Appearance, editor typography, password security, and workspace tools.
            </div>
          </div>
          <button
            type="button"
            className="nc-icon-btn"
            aria-label="Close workspace settings"
            onClick={onClose}
          >
            <Icon name="close" size={18} />
          </button>
        </div>

        {/* Account overview */}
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
              Storage used: {formatBytes(user.used_bytes)} / {formatBytes(user.quota_bytes)}
            </div>
          </div>
          <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
            <button
              type="button"
              className="nc-btn"
              onClick={() => {
                onClose();
                onOpenPlugins();
              }}
            >
              <Icon name="plugins" size={14} />
              <span>Plugins</span>
            </button>
            {onOpenAdmin && (
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                onClick={() => {
                  onClose();
                  onOpenAdmin();
                }}
              >
                <Icon name="admin" size={14} />
                <span>Admin</span>
              </button>
            )}
          </div>
        </section>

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
            <span>Theme palette</span>
            <button type="button" className="nc-btn" onClick={onToggleTheme}>
              <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={14} />
              <span>{theme === 'dark' ? 'Dark (Forest Slate)' : 'Light (Warm Oatmeal)'}</span>
            </button>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
            <span style={{ fontSize: '13px', color: 'var(--nc-text-muted)' }}>Editor Font Family</span>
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
            <span style={{ fontSize: '13px', color: 'var(--nc-text-muted)' }}>Editor Text Size</span>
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
            <span style={{ fontSize: '13px', color: 'var(--nc-text-muted)' }}>Note Page Width</span>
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

        {/* Password Reset */}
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

        <div
          style={{
            padding: '10px 12px',
            background: 'var(--nc-surface-2)',
            borderRadius: 'var(--nc-radius)',
            fontSize: '12.5px',
            color: 'var(--nc-text-muted)',
          }}
        >
          <strong style={{ color: 'var(--nc-text)' }}>Device Lock, Widgets & TLS Pin:</strong>{' '}
          In the Android app, tap <strong>Settings</strong> in the top bar (or swipe horizontally on the top bar) to configure Biometric auto-lock delays, Phone-lock/Restart rules, Widgets, and Quick Settings tiles.
        </div>
      </div>
    </div>
  );
}
