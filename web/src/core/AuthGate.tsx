import { useRef, useState, type FormEvent, type TouchEvent } from 'react';
import { api, type AuthUser } from './api';
import { Icon } from './icons';
import { createSwipeStart, resolveSwipeDirection, type SwipeStart } from './swipe';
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
  const swipeStartRef = useRef<SwipeStart | null>(null);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);

    if (needsSetup && password !== confirmPassword) {
      setError('Passwords do not match.');
      return;
    }

    setSubmitting(true);
    try {
      const user = needsSetup
        ? await api.auth.register(username.trim(), password)
        : await api.auth.login(username.trim(), password);
      onAuthenticated(user);
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setSubmitting(false);
    }
  };

  const handleTouchStart = (e: TouchEvent<HTMLDivElement>) => {
    if (e.touches.length !== 1) {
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
    setDrawerOpen((open) => (dir === 'left' || dir === 'right' ? !open : open));
  };

  return (
    <div
      onTouchStart={handleTouchStart}
      onTouchEnd={handleTouchEnd}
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
      {drawerOpen && (
        <div className="nc-drawer-backdrop" aria-hidden="true" onClick={() => setDrawerOpen(false)} />
      )}
      <aside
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
                transition: 'transform 200ms ease',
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
        <button
          type="button"
          className="nc-btn"
          style={{ justifyContent: 'flex-start' }}
          tabIndex={drawerOpen ? 0 : -1}
          onClick={toggleTheme}
        >
          <Icon name={theme === 'dark' ? 'sun' : 'moon'} size={15} />
          <span>Switch to {theme === 'dark' ? 'Light' : 'Dark'} theme</span>
        </button>
        <div style={{ color: 'var(--nc-text-muted)', fontSize: '12.5px', lineHeight: 1.5 }}>
          Sign in to access Notes, Whiteboard, Database, Search, Backlinks, Plugins, and Admin settings. On Android, tap <strong>Server</strong> at the top to configure TLS pin, Biometric lock, and Screenshot protection.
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
      </form>
    </div>
  );
}
