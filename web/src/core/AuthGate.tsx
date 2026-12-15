import { useState, type FormEvent } from 'react';
import { api, type AuthUser } from './api';

interface AuthGateProps {
  needsSetup: boolean;
  onAuthenticated: (user: AuthUser) => void;
}

export function AuthGate({ needsSetup, onAuthenticated }: AuthGateProps) {
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);

    if (needsSetup && password !== confirmPassword) {
      setError('Passwords do not match');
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

  return (
    <div
      style={{
        minHeight: '100vh',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        padding: '24px',
        background: 'var(--nc-bg)',
      }}
    >
      <form
        onSubmit={handleSubmit}
        style={{
          width: 'min(400px, 100%)',
          background: 'var(--nc-surface)',
          border: '1px solid var(--nc-border)',
          borderRadius: '10px',
          padding: '24px',
          display: 'flex',
          flexDirection: 'column',
          gap: '14px',
        }}
      >
        <div>
          <div className="nc-mono-label">NoteCraft Authentication</div>
          <h1 style={{ margin: '6px 0 0 0', fontSize: '20px' }}>
            {needsSetup ? 'Create Owner Account' : 'Sign In'}
          </h1>
          <p style={{ margin: '6px 0 0 0', color: 'var(--nc-text-muted)', fontSize: '13px' }}>
            {needsSetup
              ? 'First-time setup: create your local workspace credentials.'
              : 'Enter your NoteCraft credentials to access the workspace.'}
          </p>
        </div>

        <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
          <span className="nc-mono-label">Username</span>
          <input
            className="nc-input"
            autoFocus
            required
            minLength={3}
            value={username}
            onChange={(e) => setUsername(e.target.value)}
            placeholder="username"
          />
        </label>

        <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
          <span className="nc-mono-label">Password</span>
          <input
            className="nc-input"
            type="password"
            required
            minLength={8}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder="min 8 characters"
          />
        </label>

        {needsSetup && (
          <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
            <span className="nc-mono-label">Confirm Password</span>
            <input
              className="nc-input"
              type="password"
              required
              minLength={8}
              value={confirmPassword}
              onChange={(e) => setConfirmPassword(e.target.value)}
              placeholder="repeat password"
            />
          </label>
        )}

        {error && (
          <div style={{ color: 'var(--nc-danger)', fontSize: '13px' }}>{error}</div>
        )}

        <button
          type="submit"
          className="nc-btn nc-btn-primary"
          style={{ justifyContent: 'center', padding: '9px 12px', marginTop: '4px' }}
          disabled={submitting}
        >
          {submitting ? 'Please wait...' : needsSetup ? 'Create Account' : 'Sign In'}
        </button>
      </form>
    </div>
  );
}
