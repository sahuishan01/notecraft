import { useMemo, useState } from 'react';
import type { Item, UpdateItemInput } from '../sdk';
import { api, type WorkspaceLockStatus } from './api';
import {
  buildItemMap,
  getItemAncestors,
  getItemTags,
  getManualTags,
  getValidParentTargets,
  normalizeTagName,
  withManualTags,
} from './hierarchy';
import { Icon } from './icons';

interface OrganizeModalProps {
  item: Item;
  allItems: Item[];
  lockStatus?: WorkspaceLockStatus | null;
  onSave: (id: string, patch: UpdateItemInput) => Promise<void>;
  onLockChanged?: (workspaceId: string) => Promise<void>;
  onNotify?: (message: string, level?: 'info' | 'success' | 'error') => void;
  onClose: () => void;
}

export function OrganizeModal({
  item,
  allItems,
  lockStatus,
  onSave,
  onLockChanged,
  onNotify,
  onClose,
}: OrganizeModalProps) {
  const [title, setTitle] = useState(item.title);
  const [parentId, setParentId] = useState<string>(item.parent_id ?? '');
  const [manualTags, setManualTags] = useState<string[]>(() => getManualTags(item));
  const [tagDraft, setTagDraft] = useState('');
  const [saving, setSaving] = useState(false);
  const [currentLockPassword, setCurrentLockPassword] = useState('');
  const [newLockPassword, setNewLockPassword] = useState('');
  const [lockBusy, setLockBusy] = useState(false);
  const [lockError, setLockError] = useState<string | null>(null);
  const canManageWorkspaceLock =
    item.type === 'workspace' && (item.access_role ?? 'owner') === 'owner';

  const itemsById = useMemo(() => buildItemMap(allItems), [allItems]);
  const moveTargets = useMemo(() => getValidParentTargets(allItems, item), [allItems, item]);

  const inlineTags = useMemo(() => {
    const raw = item.properties?.inline_tags;
    return Array.isArray(raw) ? raw.map((t) => normalizeTagName(String(t))).filter(Boolean) : [];
  }, [item.properties]);

  const existingWorkspaceTags = useMemo(() => {
    const all = new Set<string>();
    for (const it of allItems) {
      for (const tag of getItemTags(it)) {
        all.add(tag);
      }
    }
    return [...all].filter((t) => !manualTags.includes(t)).sort().slice(0, 12);
  }, [allItems, manualTags]);

  const formatTargetLabel = (target: Item): string => {
    const ancestors = getItemAncestors(itemsById, target);
    const prefix = ancestors.map((a) => a.title || 'Untitled').join(' / ');
    const base = target.title || 'Untitled';
    const typeLabel = target.type === 'workspace' ? '[Workspace]' : '[Folder]';
    return prefix ? `${typeLabel} ${prefix} / ${base}` : `${typeLabel} ${base}`;
  };

  const addTag = (raw: string) => {
    const norm = normalizeTagName(raw);
    if (!norm) return;
    setManualTags((prev) => (prev.includes(norm) ? prev : [...prev, norm]));
    setTagDraft('');
  };

  const removeTag = (tag: string) => {
    setManualTags((prev) => prev.filter((t) => t !== tag));
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      const patch: UpdateItemInput = {
        title: title.trim() || 'Untitled',
        properties: withManualTags(item.properties, manualTags),
      };
      if (item.type !== 'workspace') {
        patch.parent_id = parentId ? parentId : null;
      }
      await onSave(item.id, patch);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  const handleSetOrUpdateLock = async () => {
    setLockError(null);
    if (newLockPassword.length < 4) {
      setLockError('Workspace password must be at least 4 characters.');
      return;
    }
    if (lockStatus?.is_locked && !currentLockPassword) {
      setLockError('Enter your current workspace lock password or account login password.');
      return;
    }
    setLockBusy(true);
    try {
      await api.workspaces.setLock(
        item.id,
        newLockPassword,
        lockStatus?.is_locked ? currentLockPassword : undefined,
      );
      setCurrentLockPassword('');
      setNewLockPassword('');
      await onLockChanged?.(item.id);
      onNotify?.(
        lockStatus?.is_locked ? 'Workspace lock password updated' : 'Workspace locked',
        'success',
      );
    } catch (err) {
      setLockError((err as Error).message);
    } finally {
      setLockBusy(false);
    }
  };

  const handleRemoveLock = async () => {
    setLockError(null);
    if (!currentLockPassword) {
      setLockError('Enter your current workspace lock password or account login password.');
      return;
    }
    setLockBusy(true);
    try {
      await api.workspaces.removeLock(item.id, currentLockPassword);
      setCurrentLockPassword('');
      setNewLockPassword('');
      await onLockChanged?.(item.id);
      onNotify?.('Workspace lock removed', 'success');
    } catch (err) {
      setLockError((err as Error).message);
    } finally {
      setLockBusy(false);
    }
  };

  return (
    <div className="nc-modal-overlay" onClick={onClose}>
      <div
        className="nc-modal"
        role="dialog"
        aria-modal="true"
        aria-label={`Organize ${item.title || 'item'}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <h2 style={{ margin: 0, fontSize: '17px' }}>Organize &amp; Tag</h2>
          <button type="button" className="nc-icon-btn" aria-label="Close" onClick={onClose}>
            <Icon name="close" size={16} />
          </button>
        </div>

        <form onSubmit={(e) => void handleSubmit(e)} style={{ display: 'flex', flexDirection: 'column', gap: '14px' }}>
          <label style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
            <span className="nc-section-label">Name</span>
            <input
              className="nc-input"
              value={title}
              aria-label="Item name"
              onChange={(e) => setTitle(e.target.value)}
            />
          </label>

          {item.type !== 'workspace' && (
            <label style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
              <span className="nc-section-label">Folder / Workspace</span>
              <select
                className="nc-select"
                aria-label="Target folder or workspace"
                value={parentId}
                onChange={(e) => setParentId(e.target.value)}
              >
                <option value="">Workspace Root (No parent folder)</option>
                {moveTargets.map((target) => (
                  <option key={target.id} value={target.id}>
                    {formatTargetLabel(target)}
                  </option>
                ))}
              </select>
            </label>
          )}

          <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
            <span className="nc-section-label">Tags (supports nesting like project/alpha)</span>

            <div style={{ display: 'flex', gap: '6px' }}>
              <input
                className="nc-input"
                placeholder="Add tag (e.g. work or notes/research)"
                aria-label="New tag name"
                value={tagDraft}
                onChange={(e) => setTagDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    addTag(tagDraft);
                  }
                }}
              />
              <button
                type="button"
                className="nc-btn"
                onClick={() => addTag(tagDraft)}
              >
                Add Tag
              </button>
            </div>

            {(manualTags.length > 0 || inlineTags.length > 0) && (
              <div className="nc-tag-list">
                {manualTags.map((tag) => (
                  <span key={tag} className="nc-tag-pill">
                    <span>#{tag}</span>
                    <button
                      type="button"
                      className="nc-tag-remove"
                      aria-label={`Remove tag ${tag}`}
                      onClick={() => removeTag(tag)}
                    >
                      ×
                    </button>
                  </span>
                ))}
                {inlineTags
                  .filter((t) => !manualTags.includes(t))
                  .map((tag) => (
                    <span key={`inline-${tag}`} className="nc-tag-pill nc-tag-pill--inline" title="Detected from #tag in note text">
                      <span>#{tag}</span>
                    </span>
                  ))}
              </div>
            )}

            {existingWorkspaceTags.length > 0 && (
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px', alignItems: 'center' }}>
                <span className="nc-mono-meta">Quick add:</span>
                {existingWorkspaceTags.map((t) => (
                  <button
                    key={t}
                    type="button"
                    className="nc-btn"
                    style={{ fontSize: '11.5px', padding: '2px 8px' }}
                    onClick={() => addTag(t)}
                  >
                    +#{t}
                  </button>
                ))}
              </div>
            )}
          </div>

          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '8px', marginTop: '4px' }}>
            <button type="button" className="nc-btn" onClick={onClose}>
              Cancel
            </button>
            <button type="submit" className="nc-btn nc-btn-primary" disabled={saving}>
              {saving ? 'Saving...' : 'Save Changes'}
            </button>
          </div>
        </form>

        {canManageWorkspaceLock && (
          <section className="nc-lock-panel" aria-label="Workspace lock management">
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px' }}>
              <span className="nc-section-label">Workspace Lock (Server-Verified)</span>
              <span className="nc-pill">
                <Icon
                  name={lockStatus?.is_locked && !lockStatus.is_unlocked ? 'lock' : 'unlock'}
                  size={12}
                />
                <span>
                  {lockStatus?.is_locked
                    ? lockStatus.is_unlocked
                      ? 'Unlocked for session'
                      : 'Locked'
                    : 'Not locked'}
                </span>
              </span>
            </div>

            {lockStatus?.is_locked && (
              <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                <span className="nc-mono-meta">
                  Current workspace lock password (or owner account login password to recover)
                </span>
                <input
                  type="password"
                  className="nc-input"
                  aria-label="Current workspace lock or account password"
                  placeholder="Current lock or account password"
                  value={currentLockPassword}
                  onChange={(e) => setCurrentLockPassword(e.target.value)}
                />
              </label>
            )}

            <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
              <span className="nc-mono-meta">
                {lockStatus?.is_locked ? 'New workspace lock password' : 'Workspace lock password'}
              </span>
              <input
                type="password"
                className="nc-input"
                aria-label="New workspace lock password"
                placeholder="At least 4 characters (distinct per workspace)"
                value={newLockPassword}
                onChange={(e) => setNewLockPassword(e.target.value)}
              />
            </label>

            {lockError && (
              <div style={{ color: 'var(--nc-danger)', fontSize: '12.5px' }} role="alert">
                {lockError}
              </div>
            )}

            <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px', justifyContent: 'flex-end' }}>
              {lockStatus?.is_locked && (
                <button
                  type="button"
                  className="nc-btn nc-btn-danger"
                  disabled={lockBusy}
                  onClick={() => void handleRemoveLock()}
                >
                  Remove Lock
                </button>
              )}
              <button
                type="button"
                className="nc-btn nc-btn-primary"
                disabled={lockBusy}
                onClick={() => void handleSetOrUpdateLock()}
              >
                {lockBusy
                  ? 'Saving...'
                  : lockStatus?.is_locked
                    ? 'Update Lock Password'
                    : 'Enable Workspace Lock'}
              </button>
            </div>
          </section>
        )}
      </div>
    </div>
  );
}
