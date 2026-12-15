import { useCallback, useEffect, useState } from 'react';
import type { Item } from '../sdk';
import { api, type ShareEntry, type UserLookupItem } from './api';
import { Icon } from './icons';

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
    <div className="nc-modal-overlay" onClick={onClose}>
      <div
        className="nc-modal"
        role="dialog"
        aria-modal="true"
        aria-label={`Share ${item.title}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div style={{ minWidth: 0 }}>
            <div className="nc-section-label">Share item</div>
            <h2
              style={{
                margin: '2px 0 0 0',
                fontSize: '18px',
                fontWeight: 700,
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                whiteSpace: 'nowrap',
              }}
            >
              {item.title}
            </h2>
          </div>
          <button
            type="button"
            className="nc-icon-btn"
            aria-label="Close share dialog"
            onClick={onClose}
          >
            <Icon name="close" size={18} />
          </button>
        </div>

        <div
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
          <div className="nc-section-label">Workspace users</div>
          <input
            className="nc-input"
            placeholder="Filter by username..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
            <select
              className="nc-select"
              style={{ flex: 1, minWidth: '140px' }}
              value={selectedUserId}
              onChange={(e) => setSelectedUserId(e.target.value)}
            >
              {candidates.length === 0 ? (
                <option value="">No matching users</option>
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
              <option value="view">Can view</option>
              <option value="edit">Can edit</option>
            </select>
            <button
              type="button"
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
                    flexWrap: 'wrap',
                    gap: '8px',
                    padding: '8px 10px',
                    background: 'var(--nc-surface)',
                    borderRadius: 'var(--nc-radius)',
                  }}
                >
                  <span style={{ fontWeight: 500 }}>{s.username}</span>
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
                      <option value="view">Can view</option>
                      <option value="edit">Can edit</option>
                    </select>
                    <button
                      type="button"
                      className="nc-btn"
                      onClick={() => void handleRevokeUser(s.user_id)}
                    >
                      Remove
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>

        <div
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
          <div className="nc-section-label">Anonymous read-only link</div>
          <p style={{ margin: 0, fontSize: '13px', color: 'var(--nc-text-muted)' }}>
            Anyone with this link can view only this item in read-only mode. No other items, users,
            or backlinks are accessible.
          </p>

          <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
            <button
              type="button"
              className="nc-btn nc-btn-primary"
              onClick={() => void handleCreateOrRotatePublic()}
            >
              {publicActive ? 'Regenerate link' : 'Create public link'}
            </button>
            {publicActive && (
              <button
                type="button"
                className="nc-btn nc-btn-danger"
                onClick={() => void handleRevokePublic()}
              >
                Disable link
              </button>
            )}
          </div>

          {generatedUrl && (
            <div style={{ display: 'flex', gap: '6px' }}>
              <input className="nc-input" style={{ flex: 1 }} readOnly value={generatedUrl} />
              <button
                type="button"
                className="nc-btn"
                onClick={() => {
                  void navigator.clipboard.writeText(generatedUrl);
                  onNotify('Copied link to clipboard', 'success');
                }}
              >
                <Icon name="copy" size={14} />
                <span>Copy</span>
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
