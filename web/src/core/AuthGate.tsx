import { useEffect, useRef, useState, type FormEvent, type TouchEvent } from 'react';
import { getAndroidBridge } from './androidBridge';
import { api, type AuthUser } from './api';
import {
  getDesktopSettings,
  isTauriDesktop,
  loginDesktopRemote,
} from './desktopBridge';
import { DesktopSettingsTab } from './DesktopSettingsTab';
import { Icon } from './icons';
import { DrawerDragTracker } from './swipe';
import { useTheme } from './theme';

interface AuthGateProps {
  needsSetup: boolean;
  onAuthenticated: (user: AuthUser) => void;
}

export function AuthGate({ needsSetup, onAuthenticated }: AuthGateProps) {
  const { theme, toggleTheme } = useTheme();
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [desktopModalOpen, setDesktopModalOpen] = useState(false);
  const [remoteUrl, setRemoteUrl] = useState('https://notes.algosculptor.com');
  const [syncWithRemote, setSyncWithRemote] = useState(true);
  const [desktopNotice, setDesktopNotice] = useState<string | null>(null);
  const dragTrackerRef = useRef<DrawerDragTracker | null>(null);
  const rightDrawerRef = useRef<HTMLElement | null>(null);
  const backdropRef = useRef<HTMLDivElement | null>(null);

  if (!dragTrackerRef.current) {
    dragTrackerRef.current = new DrawerDragTracker();
  }

  const androidBridge = getAndroidBridge();
  const desktopMode = isTauriDesktop();

  useEffect(() => {
    if (!desktopMode) return;
    let cancelled = false;
    void getDesktopSettings()
      .then((s) => {
        if (!cancelled && s?.remote_url) {
          setRemoteUrl(s.remote_url);
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [desktopMode, desktopModalOpen]);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);

    if (needsSetup && password !== confirmPassword) {
      setError('Passwords do not match.');
      return;
    }

    setSubmitting(true);
    try {
      const cleanUser = username.trim();
      const user = needsSetup
        ? await api.auth.register(cleanUser, password)
        : await api.auth.login(cleanUser, password);
      if (desktopMode && syncWithRemote && remoteUrl.trim()) {
        void loginDesktopRemote(remoteUrl.trim(), cleanUser, password).catch(() => {});
      }
      onAuthenticated(user);
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setSubmitting(false);
    }
  };

  const swipeConfig = {
    disabled: false,
    isMobile: window.innerWidth < 1024,
    leftOpen: false,
    rightOpen: drawerOpen,
    allowLeft: false,
    allowRight: true,
    rightRef: rightDrawerRef,
    backdropRef,
    onRightChange: setDrawerOpen,
    onDesktopSwipe: () => setDrawerOpen((open) => !open),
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
      onTouchStart={handleTouchStart}
      onTouchMove={handleTouchMove}
      onTouchEnd={handleTouchEnd}
      onTouchCancel={handleTouchCancel}
      style={{
        minHeight: '100dvh',
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        padding: '20px',
        background: 'var(--nc-bg)',
        position: 'relative',
      }}
    >
      <div
        ref={backdropRef}
        className={`nc-drawer-backdrop ${drawerOpen ? 'nc-drawer-backdrop--open' : ''}`}
        aria-hidden="true"
        onClick={() => setDrawerOpen(false)}
      />
      <aside
        ref={rightDrawerRef}
        className={`nc-right-drawer ${drawerOpen ? 'nc-right-drawer--open' : ''}`}
        aria-label="Workspace settings"
        aria-hidden={!drawerOpen}
        style={
          window.innerWidth >= 1024
            ? {
                position: 'fixed',
                top: 0,
                right: 0,
                bottom: 0,
                transform: drawerOpen ? 'translateX(0)' : 'translateX(100%)',
                transition: 'transform 240ms cubic-bezier(0.22, 1, 0.36, 1)',
              }
            : undefined
        }
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <span className="nc-section-label">Settings</span>
          <button
            type="button"
            className="nc-icon-btn"
            aria-label="Close settings"
            tabIndex={drawerOpen ? 0 : -1}
            onClick={() => setDrawerOpen(false)}
          >
            <Icon name="close" size={16} />
          </button>
        </div>
        {androidBridge && (
          <button
            type="button"
            className="nc-btn nc-btn-primary"
            style={{ justifyContent: 'flex-start' }}
            tabIndex={drawerOpen ? 0 : -1}
            onClick={() => {
              setDrawerOpen(false);
              androidBridge.openAppSettings();
            }}
          >
            <Icon name="settings" size={15} />
            <span>App Lock & Server Settings</span>
          </button>
        )}
        <div style={{ color: 'var(--nc-text-muted)', fontSize: '12.5px', lineHeight: 1.5 }}>
          Sign in to open Notes, Whiteboard, Database, Search, Plugins, and Admin settings.
        </div>
      </aside>

      <button
        type="button"
        className="nc-icon-btn"
        aria-label={`Switch to ${theme === 'dark' ? 'light' : 'dark'} theme`}
        style={{ position: 'absolute', top: '14px', right: '14px' }}
        onClick={toggleTheme}
      >
        <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={18} />
      </button>

      <form
        onSubmit={handleSubmit}
        style={{
          width: 'min(400px, 100%)',
          background: 'var(--nc-surface)',
          border: '1px solid var(--nc-border)',
          borderRadius: 'var(--nc-radius-lg)',
          padding: '26px',
          boxShadow: 'var(--nc-shadow-lg)',
          display: 'flex',
          flexDirection: 'column',
          gap: '16px',
        }}
      >
        <div>
          <div className="nc-brand" style={{ marginBottom: '12px' }}>
            <Icon name="brand" size={22} />
            <span>NoteCraft</span>
          </div>
          <h1 style={{ margin: 0, fontSize: '21px', fontWeight: 700, letterSpacing: '-0.02em' }}>
            {needsSetup ? 'Create administrator account' : 'Sign in to workspace'}
          </h1>
          <p style={{ margin: '6px 0 0 0', color: 'var(--nc-text-muted)', fontSize: '13.5px' }}>
            {needsSetup
              ? 'First-time setup: create the workspace owner account.'
              : 'Enter your NoteCraft credentials to continue.'}
          </p>
        </div>

        <label style={{ display: 'flex', flexDirection: 'column', gap: '5px' }}>
          <span className="nc-section-label">Username</span>
          <input
            className="nc-input"
            name="username"
            autoComplete="username"
            autoFocus
            required
            minLength={3}
            value={username}
            onChange={(e) => setUsername(e.target.value)}
            placeholder="username"
          />
        </label>

        <label style={{ display: 'flex', flexDirection: 'column', gap: '5px' }}>
          <span className="nc-section-label">Password</span>
          <input
            className="nc-input"
            name="password"
            type="password"
            autoComplete={needsSetup ? 'new-password' : 'current-password'}
            required
            minLength={8}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder="At least 8 characters"
          />
        </label>

        {needsSetup && (
          <label style={{ display: 'flex', flexDirection: 'column', gap: '5px' }}>
            <span className="nc-section-label">Confirm password</span>
            <input
              className="nc-input"
              name="confirm-password"
              type="password"
              autoComplete="new-password"
              required
              minLength={8}
              value={confirmPassword}
              onChange={(e) => setConfirmPassword(e.target.value)}
              placeholder="Repeat password"
            />
          </label>
        )}

        {error && (
          <div
            role="alert"
            style={{
              padding: '9px 11px',
              borderRadius: 'var(--nc-radius)',
              background: 'var(--nc-danger-soft)',
              border: '1px solid var(--nc-danger)',
              color: 'var(--nc-danger)',
              fontSize: '13px',
            }}
          >
            {error}
          </div>
        )}

        <button
          type="submit"
          className="nc-btn nc-btn-primary"
          style={{ width: '100%', padding: '10px 14px', fontSize: '14px' }}
          disabled={submitting}
        >
          {submitting
            ? 'Signing in...'
            : needsSetup
              ? 'Create account'
              : 'Sign in'}
        </button>

        {androidBridge && (
          <button
            type="button"
            className="nc-btn"
            style={{ width: '100%' }}
            onClick={() => androidBridge.openAppSettings()}
          >
            <Icon name="settings" size={14} />
            <span>App Lock & Server Settings</span>
          </button>
        )}

        {desktopMode && (
          <>
            <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer', fontSize: '12.5px', color: 'var(--nc-text-muted)' }}>
              <input
                type="checkbox"
                checked={syncWithRemote}
                onChange={(e) => setSyncWithRemote(e.target.checked)}
              />
              <span>Also sync with remote server ({remoteUrl})</span>
            </label>
            <button
              type="button"
              className="nc-btn"
              style={{ width: '100%' }}
              onClick={() => setDesktopModalOpen(true)}
            >
              <Icon name="settings" size={14} />
              <span>Server &amp; Desktop Settings</span>
            </button>
          </>
        )}
      </form>

      {desktopMode && desktopModalOpen && (
        <div className="nc-modal-overlay" onClick={() => setDesktopModalOpen(false)}>
          <div
            className="nc-modal"
            role="dialog"
            aria-modal="true"
            aria-label="Server and desktop settings"
            onClick={(e) => e.stopPropagation()}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px' }}>
              <h2 style={{ margin: 0, fontSize: '16px', fontWeight: 600 }}>
                Server &amp; Desktop Settings
              </h2>
              <button
                type="button"
                className="nc-icon-btn"
                aria-label="Close settings"
                onClick={() => setDesktopModalOpen(false)}
              >
                <Icon name="close" size={16} />
              </button>
            </div>
            {desktopNotice && (
              <div className="nc-alert" role="status">
                {desktopNotice}
              </div>
            )}
            <DesktopSettingsTab
              onNotify={(msg) => setDesktopNotice(msg)}
            />
          </div>
        </div>
      )}
    </div>
  );
}
