import { useState, type FormEvent } from 'react';
import {
  loginDesktopRemote,
  logoutDesktopRemote,
  triggerDesktopSync,
  type DesktopSyncStatus,
} from './desktopBridge';
import { Icon } from './icons';

interface DesktopSyncModalProps {
  status: DesktopSyncStatus;
  onStatusChange: (next: DesktopSyncStatus) => void;
  onSynced?: () => void;
  onClose: () => void;
}

export function DesktopSyncModal({
  status,
  onStatusChange,
  onSynced,
  onClose,
}: DesktopSyncModalProps) {
  const [remoteUrl, setRemoteUrl] = useState(status.remote_url);
  const [username, setUsername] = useState(status.remote_username ?? '');
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleSyncNow = async () => {
    setBusy(true);
    setError(null);
    try {
      const next = await triggerDesktopSync();
      if (next) {
        onStatusChange(next);
        onSynced?.();
      }
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const handleRemoteLogin = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const next = await loginDesktopRemote(remoteUrl.trim(), username.trim(), password);
      if (next) {
        onStatusChange(next);
        setPassword('');
        onSynced?.();
      }
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const handleRemoteLogout = async () => {
    setBusy(true);
    setError(null);
    try {
      const next = await logoutDesktopRemote();
      if (next) onStatusChange(next);
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const handleCopyLocalUrl = async () => {
    try {
      await navigator.clipboard.writeText(status.local_api_url);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  const lastSyncedLabel = status.last_synced_at
    ? new Intl.DateTimeFormat(undefined, {
        dateStyle: 'medium',
        timeStyle: 'short',
      }).format(new Date(status.last_synced_at * 1000))
    : 'Not yet synced';

  return (
    <div className="nc-modal-overlay" onClick={onClose}>
      <div
        className="nc-modal"
        role="dialog"
        aria-modal="true"
        aria-label="Local node and remote sync"
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px' }}>
          <div>
            <h2 style={{ margin: 0, fontSize: '16px', fontWeight: 600 }}>
              Local Node &amp; Remote Sync
            </h2>
            <p style={{ margin: '2px 0 0', fontSize: '12.5px', color: 'var(--nc-text-muted)' }}>
              Stored in local SQLite, exposed on loopback, and synced with your NoteCraft server.
            </p>
          </div>
          <button type="button" className="nc-icon-btn" aria-label="Close" onClick={onClose}>
            <Icon name="close" size={16} />
          </button>
        </div>

        <div className="nc-sync-card">
          <div className="nc-sync-row">
            <span className="nc-section-label">Local API</span>
            <div style={{ display: 'flex', alignItems: 'center', gap: '6px', minWidth: 0 }}>
              <code className="nc-mono-meta" style={{ overflow: 'hidden', textOverflow: 'ellipsis' }}>
                {status.local_api_url}
              </code>
              <button
                type="button"
                className="nc-btn"
                style={{ padding: '3px 8px', fontSize: '11.5px' }}
                onClick={() => void handleCopyLocalUrl()}
              >
                {copied ? 'Copied' : 'Copy'}
              </button>
            </div>
          </div>

          <div className="nc-sync-row">
            <span className="nc-section-label">SQLite DB</span>
            <code
              className="nc-mono-meta"
              style={{ maxWidth: '340px', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}
              title={status.db_path}
            >
              {status.db_path}
            </code>
          </div>

          <div className="nc-sync-row">
            <span className="nc-section-label">Sync state</span>
            <span className="nc-mono-meta">
              {status.state} · {lastSyncedLabel}
              {status.pending_changes > 0 ? ` · ${status.pending_changes} pending` : ''}
            </span>
          </div>
        </div>

        {(error || status.last_error) && (
          <div className="nc-alert nc-alert-danger" role="alert">
            {error || status.last_error}
          </div>
        )}

        {status.remote_authenticated ? (
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '10px', flexWrap: 'wrap' }}>
            <div style={{ fontSize: '13px' }}>
              Connected to <strong>{status.remote_url}</strong> as{' '}
              <span className="nc-mono-meta">{status.remote_username ?? 'user'}</span>
            </div>
            <div style={{ display: 'flex', gap: '8px' }}>
              <button
                type="button"
                className="nc-btn"
                disabled={busy}
                onClick={() => void handleRemoteLogout()}
              >
                Disconnect
              </button>
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                disabled={busy}
                onClick={() => void handleSyncNow()}
              >
                {busy ? 'Syncing…' : 'Sync now'}
              </button>
            </div>
          </div>
        ) : (
          <form onSubmit={(e) => void handleRemoteLogin(e)} style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
            <div className="nc-section-label">Connect to remote NoteCraft server (required for sync)</div>
            <input
              className="nc-input"
              type="url"
              required
              placeholder="https://notes.algosculptor.com"
              aria-label="Remote server URL"
              value={remoteUrl}
              onChange={(e) => setRemoteUrl(e.target.value)}
            />
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: '8px' }}>
              <input
                className="nc-input"
                type="text"
                required
                placeholder="Username"
                aria-label="Remote username"
                autoComplete="username"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
              />
              <input
                className="nc-input"
                type="password"
                required
                placeholder="Password"
                aria-label="Remote password"
                autoComplete="current-password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
              />
            </div>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '8px' }}>
              <button type="submit" className="nc-btn nc-btn-primary" disabled={busy}>
                {busy ? 'Connecting…' : 'Connect & Sync'}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
