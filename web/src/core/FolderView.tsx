import { useState } from 'react';
import type { Item, ItemTypeRegistration } from '../sdk';
import type { WorkspaceLockStatus } from './api';
import { getItemTags } from './hierarchy';
import { Icon } from './icons';

interface FolderViewProps {
  container: Item;
  ancestors: Item[];
  childrenItems: Item[];
  itemTypes: ItemTypeRegistration[];
  readOnly: boolean;
  lockStatus?: WorkspaceLockStatus | null;
  getIcon: (type: string) => string;
  onOpenItem: (id: string) => void;
  onCreateChild: (type: string, parentId: string) => void;
  onOrganize: (item: Item) => void;
  onUnlockWorkspace?: (workspaceId: string, password: string, recovery: boolean) => Promise<void>;
  onRelockWorkspace?: (workspaceId: string) => Promise<void>;
}

export function FolderView({
  container,
  ancestors,
  childrenItems,
  itemTypes,
  readOnly,
  lockStatus,
  getIcon,
  onOpenItem,
  onCreateChild,
  onOrganize,
  onUnlockWorkspace,
  onRelockWorkspace,
}: FolderViewProps) {
  const [unlockPassword, setUnlockPassword] = useState('');
  const [useRecovery, setUseRecovery] = useState(false);
  const [unlockBusy, setUnlockBusy] = useState(false);
  const [unlockError, setUnlockError] = useState<string | null>(null);
  const tags = getItemTags(container);
  const folders = childrenItems.filter((c) => c.type === 'folder');
  const docs = childrenItems.filter((c) => c.type !== 'folder' && c.type !== 'record');
  const isLockedWorkspace =
    container.type === 'workspace' && Boolean(lockStatus?.is_locked && !lockStatus.is_unlocked);
  const isUnlockedProtectedWorkspace =
    container.type === 'workspace' && Boolean(lockStatus?.is_locked && lockStatus.is_unlocked);

  const handleUnlockSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!onUnlockWorkspace || !unlockPassword) {
      setUnlockError('Enter a password to unlock this workspace.');
      return;
    }
    setUnlockError(null);
    setUnlockBusy(true);
    try {
      await onUnlockWorkspace(container.id, unlockPassword, useRecovery);
      setUnlockPassword('');
      setUseRecovery(false);
    } catch (err) {
      setUnlockError((err as Error).message);
    } finally {
      setUnlockBusy(false);
    }
  };

  return (
    <div className="nc-note-container">
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px', flexWrap: 'wrap', marginBottom: '10px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap' }}>
          <span className="nc-pill">{container.type === 'workspace' ? 'Workspace' : 'Folder'}</span>
          {container.type === 'workspace' && lockStatus?.is_locked && (
            <span className="nc-pill">
              <Icon name={isLockedWorkspace ? 'lock' : 'unlock'} size={12} />
              <span>{isLockedWorkspace ? 'Locked' : 'Unlocked'}</span>
            </span>
          )}
          {ancestors.map((a) => (
            <button
              key={a.id}
              type="button"
              className="nc-btn nc-btn-ghost"
              style={{ padding: '2px 6px', fontSize: '12px' }}
              onClick={() => onOpenItem(a.id)}
            >
              {a.title || 'Untitled'} /
            </button>
          ))}
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap' }}>
          {isUnlockedProtectedWorkspace && onRelockWorkspace && (
            <button
              type="button"
              className="nc-btn"
              onClick={() => void onRelockWorkspace(container.id)}
            >
              <Icon name="lock" size={14} />
              <span>Relock</span>
            </button>
          )}
          {!readOnly && (
            <button type="button" className="nc-btn" onClick={() => onOrganize(container)}>
              <Icon name="organize" size={14} />
              <span>Rename &amp; Tag</span>
            </button>
          )}
        </div>
      </div>

      <h1 style={{ margin: '0 0 8px 0', fontSize: 'clamp(22px, 3vw, 28px)', letterSpacing: '-0.02em' }}>
        {container.title || 'Untitled'}
      </h1>

      {tags.length > 0 && (
        <div className="nc-tag-list" style={{ marginBottom: '14px' }}>
          {tags.map((tag) => (
            <span key={tag} className="nc-tag-pill">
              #{tag}
            </span>
          ))}
        </div>
      )}

      {isLockedWorkspace ? (
        <section className="nc-rich-card nc-workspace-unlock-card" aria-label="Workspace locked">
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '8px' }}>
            <Icon name="lock" size={18} />
            <h2 style={{ margin: 0, fontSize: '17px' }}>Workspace Locked</h2>
          </div>
          <p style={{ margin: '0 0 14px 0', color: 'var(--nc-text-muted)', fontSize: '13.5px' }}>
            Notes and folders inside this workspace are hidden by the server until unlocked with its
            workspace password.
          </p>
          <form
            aria-label="Unlock workspace form"
            onSubmit={(e) => void handleUnlockSubmit(e)}
            style={{ display: 'flex', flexDirection: 'column', gap: '10px', maxWidth: '400px' }}
          >
            <input
              type="password"
              className="nc-input"
              aria-label="Workspace unlock password"
              placeholder={useRecovery ? 'Owner account login password' : 'Workspace password'}
              value={unlockPassword}
              onChange={(e) => setUnlockPassword(e.target.value)}
            />
            {lockStatus?.is_owner && (
              <label style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '12.5px', color: 'var(--nc-text-muted)', cursor: 'pointer' }}>
                <input
                  type="checkbox"
                  checked={useRecovery}
                  onChange={(e) => setUseRecovery(e.target.checked)}
                />
                <span>Recover access using owner account login password</span>
              </label>
            )}
            {unlockError && (
              <div style={{ color: 'var(--nc-danger)', fontSize: '12.5px' }} role="alert">
                {unlockError}
              </div>
            )}
            <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
              <button type="submit" className="nc-btn nc-btn-primary" disabled={unlockBusy}>
                <Icon name="unlock" size={14} />
                <span>{unlockBusy ? 'Unlocking...' : 'Unlock Workspace'}</span>
              </button>
              {!readOnly && (
                <button type="button" className="nc-btn" onClick={() => onOrganize(container)}>
                  Manage Lock
                </button>
              )}
            </div>
          </form>
        </section>
      ) : (
        <>
          {!readOnly && (
            <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap', marginBottom: '20px' }}>
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                onClick={() => onCreateChild('folder', container.id)}
              >
                <Icon name="folder" size={14} />
                <span>New Subfolder</span>
              </button>
              {itemTypes.map((t) => (
                <button
                  key={t.type}
                  type="button"
                  className="nc-btn"
                  onClick={() => onCreateChild(t.type, container.id)}
                >
                  <Icon name={t.icon} size={14} />
                  <span>New {t.label}</span>
                </button>
              ))}
            </div>
          )}

          {folders.length === 0 && docs.length === 0 ? (
            <div className="nc-rich-card" style={{ color: 'var(--nc-text-muted)', padding: '20px' }}>
              Empty {container.type}. Use the buttons above or drag items here in the sidebar.
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>
              {folders.length > 0 && (
                <section>
                  <div className="nc-section-label" style={{ marginBottom: '8px' }}>
                    Folders ({folders.length})
                  </div>
                  <div className="nc-folder-grid">
                    {folders.map((f) => (
                      <button
                        key={f.id}
                        type="button"
                        className="nc-folder-card"
                        onClick={() => onOpenItem(f.id)}
                      >
                        <Icon name="folder" size={17} />
                        <span className="nc-folder-card-title">{f.title || 'Untitled Folder'}</span>
                      </button>
                    ))}
                  </div>
                </section>
              )}

              {docs.length > 0 && (
                <section>
                  <div className="nc-section-label" style={{ marginBottom: '8px' }}>
                    Documents ({docs.length})
                  </div>
                  <div className="nc-folder-grid">
                    {docs.map((d) => (
                      <button
                        key={d.id}
                        type="button"
                        className="nc-folder-card"
                        onClick={() => onOpenItem(d.id)}
                      >
                        <Icon name={getIcon(d.type)} size={16} />
                        <span className="nc-folder-card-title">{d.title || 'Untitled'}</span>
                        {getItemTags(d).slice(0, 2).map((t) => (
                          <span key={t} className="nc-pill">
                            #{t}
                          </span>
                        ))}
                      </button>
                    ))}
                  </div>
                </section>
              )}
            </div>
          )}
        </>
      )}
    </div>
  );
}
