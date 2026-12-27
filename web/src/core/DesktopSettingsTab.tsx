import { useEffect, useState, type FormEvent } from 'react';
import {
  getDesktopSettings,
  toggleDesktopBubble,
  updateDesktopSettings,
  type DesktopSettings,
} from './desktopBridge';

interface DesktopSettingsTabProps {
  onNotify: (msg: string, level?: 'info' | 'success' | 'error') => void;
}

export function DesktopSettingsTab({ onNotify }: DesktopSettingsTabProps) {
  const [settings, setSettings] = useState<DesktopSettings | null>(null);
  const [localPort, setLocalPort] = useState('18150');
  const [remoteUrl, setRemoteUrl] = useState('https://notes.algosculptor.com');
  const [syncInterval, setSyncInterval] = useState('30');
  const [autoSync, setAutoSync] = useState(true);
  const [startMinimized, setStartMinimized] = useState(false);
  const [showBubbleOnStart, setShowBubbleOnStart] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const s = await getDesktopSettings();
        if (!cancelled && s) {
          setSettings(s);
          setLocalPort(String(s.local_port));
          setRemoteUrl(s.remote_url);
          setSyncInterval(String(s.sync_interval_secs));
          setAutoSync(s.auto_sync);
          setStartMinimized(s.start_minimized);
          setShowBubbleOnStart(s.show_bubble_on_start);
        }
      } catch (err) {
        if (!cancelled) setError((err as Error).message);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const handleSave = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);

    const parsedPort = Number(localPort);
    if (!Number.isInteger(parsedPort) || (parsedPort !== 0 && (parsedPort < 1024 || parsedPort > 65535))) {
      setError('Local port must be 0 (auto) or between 1024 and 65535.');
      return;
    }

    const parsedInterval = Number(syncInterval);
    if (!Number.isInteger(parsedInterval) || parsedInterval < 5 || parsedInterval > 3600) {
      setError('Sync interval must be between 5 and 3600 seconds.');
      return;
    }

    setSaving(true);
    try {
      const next = await updateDesktopSettings({
        local_port: parsedPort,
        remote_url: remoteUrl.trim(),
        sync_interval_secs: parsedInterval,
        auto_sync: autoSync,
        start_minimized: startMinimized,
        show_bubble_on_start: showBubbleOnStart,
      });
      if (next) {
        setSettings(next);
        onNotify(
          next.restart_required
            ? `Desktop settings saved. Restart NoteCraft to bind port ${next.local_port}.`
            : 'Desktop settings saved.',
          'success',
        );
      }
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setSaving(false);
    }
  };

  if (!settings && !error) {
    return <div className="nc-mono-meta">Loading desktop settings…</div>;
  }

  return (
    <form onSubmit={(e) => void handleSave(e)} style={{ display: 'flex', flexDirection: 'column', gap: '14px' }}>
      {settings && (
        <div className="nc-sync-card">
          <div className="nc-sync-row">
            <span className="nc-section-label">Active Local API</span>
            <code className="nc-mono-meta">http://127.0.0.1:{settings.active_local_port}</code>
          </div>
          <div className="nc-sync-row">
            <span className="nc-section-label">SQLite DB</span>
            <code
              className="nc-mono-meta"
              style={{ maxWidth: '320px', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}
              title={settings.db_path}
            >
              {settings.db_path}
            </code>
          </div>
        </div>
      )}

      <div className="nc-sync-card">
        <div className="nc-sync-row">
          <div>
            <div style={{ fontWeight: 600, fontSize: '13px' }}>Floating &amp; Bubble Popups</div>
            <div style={{ fontSize: '12px', color: 'var(--nc-text-muted)' }}>
              Open an always-on-top floating bubble or pop out any note from the topbar.
            </div>
          </div>
          <button
            type="button"
            className="nc-btn"
            onClick={() => void toggleDesktopBubble()}
          >
            Toggle Bubble
          </button>
        </div>
      </div>

      <label style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
        <span className="nc-section-label">Local API Port (1024–65535, or 0 for auto)</span>
        <input
          className="nc-input"
          type="number"
          min={0}
          max={65535}
          required
          value={localPort}
          onChange={(e) => setLocalPort(e.target.value)}
        />
      </label>

      <label style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
        <span className="nc-section-label">Remote Sync Server URL</span>
        <input
          className="nc-input"
          type="url"
          required
          placeholder="https://notes.algosculptor.com"
          value={remoteUrl}
          onChange={(e) => setRemoteUrl(e.target.value)}
        />
      </label>

      <label style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
        <span className="nc-section-label">Background Sync Interval (seconds)</span>
        <input
          className="nc-input"
          type="number"
          min={5}
          max={3600}
          required
          value={syncInterval}
          onChange={(e) => setSyncInterval(e.target.value)}
        />
      </label>

      <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer' }}>
        <input
          type="checkbox"
          checked={autoSync}
          onChange={(e) => setAutoSync(e.target.checked)}
        />
        <span style={{ fontSize: '13.5px' }}>Enable automatic background sync</span>
      </label>

      <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer' }}>
        <input
          type="checkbox"
          checked={startMinimized}
          onChange={(e) => setStartMinimized(e.target.checked)}
        />
        <span style={{ fontSize: '13.5px' }}>Start minimized to system tray</span>
      </label>

      <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer' }}>
        <input
          type="checkbox"
          checked={showBubbleOnStart}
          onChange={(e) => setShowBubbleOnStart(e.target.checked)}
        />
        <span style={{ fontSize: '13.5px' }}>Show floating bubble on startup</span>
      </label>

      {settings?.restart_required && (
        <div className="nc-alert" role="status">
          Port changed to {settings.local_port}. Restart NoteCraft for the new port to take effect.
        </div>
      )}

      {error && (
        <div className="nc-alert nc-alert-danger" role="alert">
          {error}
        </div>
      )}

      <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
        <button type="submit" className="nc-btn nc-btn-primary" disabled={saving}>
          {saving ? 'Saving…' : 'Save Desktop Settings'}
        </button>
      </div>
    </form>
  );
}
