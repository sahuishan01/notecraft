import { useCallback, useEffect, useState } from 'react';
import type { Item } from '../sdk';
import { api, type ShareEntry, type UserLookupItem } from './api';

interface ShareDialogProps {
  item: Item;
  onClose: () => void;
  onNotify: (msg: string, level?: 'info' | 'success' | 'error') => void;
}

export function ShareDialog({ item, onClose, onNotify }: ShareDialogProps) {
  const [shares, setShares] = useState<ShareEntry[]>([]);
  const [query, setQuery] = useState('');
  const [candidates, setCandidates] = useState<UserLookupItem[]>([]);
  const [selectedUserId, setSelectedUserId] = useState('');
  const [permission, setPermission] = useState<'view' | 'edit'>('view');
  const [publicActive, setPublicActive] = useState(false);
  const [generatedUrl, setGeneratedUrl] = useState<string | null>(null);

  const loadState = useCallback(async () => {
    try {
      const [shareRows, pubStatus, users] = await Promise.all([
        api.items.shares.list(item.id),
        api.items.publicShare.status(item.id),
        api.users.lookup(query),
      ]);
      setShares(shareRows);
      setPublicActive(pubStatus.active);
      setCandidates(users);
      if (users.length > 0 && !selectedUserId) {
        setSelectedUserId(users[0]?.id ?? '');
      }
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  }, [item.id, query, selectedUserId, onNotify]);

  useEffect(() => {
    void loadState();
  }, [loadState]);

  const handleShareUser = async () => {
    if (!selectedUserId) return;
    try {
      await api.items.shares.upsert(item.id, selectedUserId, permission);
      onNotify('Access granted', 'success');
      await loadState();
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleRevokeUser = async (userId: string) => {
    try {
      await api.items.shares.remove(item.id, userId);
      onNotify('Access revoked', 'success');
      await loadState();
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleCreateOrRotatePublic = async () => {
    try {
      const created = await api.items.publicShare.createOrRotate(item.id);
      const fullUrl = `${window.location.origin}${created.path}`;
      setGeneratedUrl(fullUrl);
      setPublicActive(true);
      onNotify('Public read-only link ready', 'success');
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleRevokePublic = async () => {
    try {
      await api.items.publicShare.revoke(item.id);
      setPublicActive(false);
      setGeneratedUrl(null);
      onNotify('Public link disabled', 'success');
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  return (
    <div
      style={{
        position: 'fixed',
        inset: 0,
        background: 'rgba(0,0,0,0.65)',
        display: 'flex',
        justifyContent: 'center',
        alignItems: 'center',
        zIndex: 1050,
      }}
      onClick={onClose}
    >
      <div
        style={{
          width: 'min(540px, 94vw)',
          maxHeight: '85vh',
          overflowY: 'auto',
          background: 'var(--nc-surface)',
          border: '1px solid var(--nc-border)',
          borderRadius: '10px',
          padding: '20px',
          display: 'flex',
          flexDirection: 'column',
          gap: '16px',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div>
            <div className="nc-mono-label">Share Item</div>
            <h2 style={{ margin: '4px 0 0 0', fontSize: '18px' }}>{item.title}</h2>
          </div>
          <button className="nc-btn" onClick={onClose}>
            Close
          </button>
        </div>

        {/* Share with Users */}
        <div
          style={{
            padding: '12px',
            background: 'var(--nc-bg)',
            border: '1px solid var(--nc-border)',
            borderRadius: 'var(--nc-radius)',
            display: 'flex',
            flexDirection: 'column',
            gap: '10px',
          }}
        >
          <div className="nc-mono-label">Share with Workspace Users</div>
          <input
            className="nc-input"
            placeholder="Filter username..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
            <select
              className="nc-select"
              style={{ flex: 1 }}
              value={selectedUserId}
              onChange={(e) => setSelectedUserId(e.target.value)}
            >
              {candidates.length === 0 ? (
                <option value="">No other users found</option>
              ) : (
                candidates.map((u) => (
                  <option key={u.id} value={u.id}>
                    {u.username}
                  </option>
                ))
              )}
            </select>
            <select
              className="nc-select"
              value={permission}
              onChange={(e) => setPermission(e.target.value as 'view' | 'edit')}
            >
              <option value="view">Can View</option>
              <option value="edit">Can Edit</option>
            </select>
            <button
              className="nc-btn nc-btn-primary"
              disabled={!selectedUserId}
              onClick={() => void handleShareUser()}
            >
              Share
            </button>
          </div>

          {shares.length > 0 && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '6px', marginTop: '4px' }}>
              {shares.map((s) => (
                <div
                  key={s.user_id}
                  style={{
                    display: 'flex',
                    justifyContent: 'space-between',
                    alignItems: 'center',
                    padding: '6px 8px',
                    background: 'var(--nc-surface)',
                    borderRadius: 'var(--nc-radius)',
                  }}
                >
                  <span>{s.username}</span>
                  <div style={{ display: 'flex', gap: '6px', alignItems: 'center' }}>
                    <select
                      className="nc-select"
                      value={s.permission}
                      onChange={(e) =>
                        void api.items.shares
                          .upsert(item.id, s.user_id, e.target.value as 'view' | 'edit')
                          .then(loadState)
                      }
                    >
                      <option value="view">Can View</option>
                      <option value="edit">Can Edit</option>
                    </select>
                    <button className="nc-btn" onClick={() => void handleRevokeUser(s.user_id)}>
                      Revoke
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Anonymous Read-Only Public Share */}
        <div
          style={{
            padding: '12px',
            background: 'var(--nc-bg)',
            border: '1px solid var(--nc-border)',
            borderRadius: 'var(--nc-radius)',
            display: 'flex',
            flexDirection: 'column',
            gap: '8px',
          }}
        >
          <div className="nc-mono-label">Anonymous Read-Only Link</div>
          <div style={{ fontSize: '13px', color: 'var(--nc-text-muted)' }}>
            Anyone with this secret link can view ONLY this item in read-only mode. No other files,
            users, or backlinks are exposed.
          </div>

          <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
            <button
              className="nc-btn nc-btn-primary"
              onClick={() => void handleCreateOrRotatePublic()}
            >
              {publicActive ? 'Regenerate Link' : 'Create Public Link'}
            </button>
            {publicActive && (
              <button
                className="nc-btn"
                style={{ borderColor: 'var(--nc-danger)', color: 'var(--nc-danger)' }}
                onClick={() => void handleRevokePublic()}
              >
                Disable Link
              </button>
            )}
          </div>

          {generatedUrl && (
            <div style={{ display: 'flex', gap: '6px', marginTop: '4px' }}>
              <input className="nc-input" style={{ flex: 1 }} readOnly value={generatedUrl} />
              <button
                className="nc-btn"
                onClick={() => {
                  void navigator.clipboard.writeText(generatedUrl);
                  onNotify('Copied link to clipboard', 'success');
                }}
              >
                Copy
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
