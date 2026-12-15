import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, formatBytes, type AppUpdateConfig, type AuthUser, type UserSummary } from './api';
import { Icon } from './icons';

interface AdminSettingsContentProps {
  currentUser: AuthUser;
  onNotify: (msg: string, level?: 'info' | 'success' | 'error') => void;
  onQuotaChanged: () => void;
}

interface AdminPanelProps extends AdminSettingsContentProps {
  onClose: () => void;
}

const MB = 1024 * 1024;

export function AdminSettingsContent({
  currentUser,
  onNotify,
  onQuotaChanged,
}: AdminSettingsContentProps) {
  const [users, setUsers] = useState<UserSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [role, setRole] = useState<'user' | 'admin'>('user');
  const [quotaMb, setQuotaMb] = useState(500);
  const [quotaDrafts, setQuotaDrafts] = useState<Record<string, number>>({});
  const [updateCfg, setUpdateCfg] = useState<AppUpdateConfig | null>(null);
  const [savingUpdateCfg, setSavingUpdateCfg] = useState(false);

  const loadUsers = useCallback(async () => {
    setLoading(true);
    try {
      const [rows, cfg] = await Promise.all([
        api.admin.listUsers(),
        api.admin.getUpdateConfig().catch(() => null),
      ]);
      setUsers(rows);
      if (cfg) setUpdateCfg(cfg);
      const drafts: Record<string, number> = {};
      for (const u of rows) {
        drafts[u.id] = Math.max(1, Math.round(u.quota_bytes / MB));
      }
      setQuotaDrafts(drafts);
    } catch (err) {
      onNotify((err as Error).message, 'error');
    } finally {
      setLoading(false);
    }
  }, [onNotify]);

  useEffect(() => {
    void loadUsers();
  }, [loadUsers]);

  const handleCreateUser = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await api.admin.createUser({
        username: username.trim(),
        password,
        role,
        quota_bytes: Math.max(1, quotaMb) * MB,
      });
      setUsername('');
      setPassword('');
      setRole('user');
      setQuotaMb(500);
      onNotify('User created', 'success');
      await loadUsers();
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleUpdateQuota = async (u: UserSummary) => {
    const mb = quotaDrafts[u.id] ?? 500;
    try {
      await api.admin.updateUser(u.id, { quota_bytes: Math.max(1, mb) * MB });
      onNotify(`Updated ${u.username} quota to ${mb} MB`, 'success');
      await loadUsers();
      onQuotaChanged();
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleToggleActive = async (u: UserSummary) => {
    try {
      await api.admin.updateUser(u.id, { is_active: !u.is_active });
      onNotify(`${u.username} ${u.is_active ? 'suspended' : 'activated'}`, 'success');
      await loadUsers();
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleToggleRole = async (u: UserSummary) => {
    const nextRole = u.role === 'admin' ? 'user' : 'admin';
    try {
      await api.admin.updateUser(u.id, { role: nextRole });
      onNotify(`${u.username} is now ${nextRole}`, 'success');
      await loadUsers();
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleResetPassword = async (u: UserSummary) => {
    const nextPw = window.prompt(`Enter new password (min 8 chars) for ${u.username}:`);
    if (!nextPw) return;
    try {
      await api.admin.updateUser(u.id, { password: nextPw });
      onNotify(`Password updated for ${u.username}`, 'success');
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleDeleteUser = async (u: UserSummary) => {
    if (!window.confirm(`Delete user "${u.username}" and all their owned items?`)) return;
    try {
      await api.admin.deleteUser(u.id);
      onNotify(`Deleted ${u.username}`, 'success');
      await loadUsers();
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleSaveUpdateConfig = async (e: FormEvent) => {
    e.preventDefault();
    if (!updateCfg) return;
    setSavingUpdateCfg(true);
    try {
      const saved = await api.admin.saveUpdateConfig(updateCfg);
      setUpdateCfg(saved);
      onNotify('Android auto-update configuration saved', 'success');
    } catch (err) {
      onNotify((err as Error).message, 'error');
    } finally {
      setSavingUpdateCfg(false);
    }
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '14px' }}>
      <div>
        <div className="nc-section-label">Users & storage quotas</div>
        <div style={{ fontSize: '12.5px', color: 'var(--nc-text-muted)', marginTop: '2px' }}>
          Create accounts, assign roles, and control per-user space allocation.
        </div>
      </div>

      <form
          onSubmit={handleCreateUser}
          style={{
            display: 'grid',
            gridTemplateColumns: 'repeat(auto-fit, minmax(140px, 1fr))',
            gap: '10px',
            alignItems: 'end',
            padding: '14px',
            background: 'var(--nc-bg)',
            border: '1px solid var(--nc-border)',
            borderRadius: 'var(--nc-radius)',
          }}
        >
          <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
            <span className="nc-section-label">Username</span>
            <input
              className="nc-input"
              required
              minLength={3}
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              placeholder="alice"
            />
          </label>
          <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
            <span className="nc-section-label">Password</span>
            <input
              className="nc-input"
              type="password"
              required
              minLength={8}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="min 8 chars"
            />
          </label>
          <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
            <span className="nc-section-label">Role</span>
            <select
              className="nc-select"
              value={role}
              onChange={(e) => setRole(e.target.value as 'admin' | 'user')}
            >
              <option value="user">User</option>
              <option value="admin">Admin</option>
            </select>
          </label>
          <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
            <span className="nc-section-label">Quota (MB)</span>
            <input
              className="nc-input"
              type="number"
              min={1}
              value={quotaMb}
              onChange={(e) => setQuotaMb(Number(e.target.value) || 500)}
            />
          </label>
          <button type="submit" className="nc-btn nc-btn-primary">
            <Icon name="plus" size={14} />
            <span>Create user</span>
          </button>
        </form>

        {loading ? (
          <div style={{ color: 'var(--nc-text-muted)' }}>Loading users...</div>
        ) : (
          <>
            {/* Desktop Table */}
            <div className="nc-admin-table-wrap" style={{ overflowX: 'auto' }}>
              <table style={{ width: '100%', borderCollapse: 'collapse' }}>
                <thead>
                  <tr style={{ borderBottom: '1px solid var(--nc-border)' }}>
                    <th style={{ textAlign: 'left', padding: '8px' }}>
                      <span className="nc-section-label">User</span>
                    </th>
                    <th style={{ textAlign: 'left', padding: '8px' }}>
                      <span className="nc-section-label">Role</span>
                    </th>
                    <th style={{ textAlign: 'left', padding: '8px' }}>
                      <span className="nc-section-label">Storage used</span>
                    </th>
                    <th style={{ textAlign: 'left', padding: '8px' }}>
                      <span className="nc-section-label">Quota (MB)</span>
                    </th>
                    <th style={{ textAlign: 'left', padding: '8px' }}>
                      <span className="nc-section-label">Actions</span>
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {users.map((u) => {
                    const pct = Math.min(
                      100,
                      Math.round((u.used_bytes / Math.max(1, u.quota_bytes)) * 100),
                    );
                    return (
                      <tr key={u.id} style={{ borderBottom: '1px solid var(--nc-border)' }}>
                        <td style={{ padding: '10px 8px' }}>
                          <strong>{u.username}</strong>
                          <div className="nc-mono-meta">
                            {u.item_count} items · {u.is_active ? 'active' : 'suspended'}
                          </div>
                        </td>
                        <td style={{ padding: '10px 8px' }}>
                          <button
                            type="button"
                            className={`nc-btn ${u.role === 'admin' ? 'nc-btn-primary' : ''}`}
                            style={{ padding: '4px 9px', fontSize: '12px' }}
                            onClick={() => void handleToggleRole(u)}
                          >
                            {u.role}
                          </button>
                        </td>
                        <td style={{ padding: '10px 8px', minWidth: '170px' }}>
                          <div className="nc-mono-meta" style={{ marginBottom: '4px' }}>
                            {formatBytes(u.used_bytes)} / {formatBytes(u.quota_bytes)} ({pct}%)
                          </div>
                          <div className="nc-quota-track">
                            <div
                              className={`nc-quota-fill ${pct > 90 ? 'nc-quota-fill--warn' : ''}`}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        </td>
                        <td style={{ padding: '10px 8px' }}>
                          <div style={{ display: 'flex', gap: '4px', alignItems: 'center' }}>
                            <input
                              className="nc-input"
                              type="number"
                              min={1}
                              style={{ width: '76px', padding: '4px 6px' }}
                              value={quotaDrafts[u.id] ?? 500}
                              onChange={(e) =>
                                setQuotaDrafts((prev) => ({
                                  ...prev,
                                  [u.id]: Number(e.target.value) || 1,
                                }))
                              }
                            />
                            <button
                              type="button"
                              className="nc-btn"
                              onClick={() => void handleUpdateQuota(u)}
                            >
                              Save
                            </button>
                          </div>
                        </td>
                        <td style={{ padding: '10px 8px' }}>
                          <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
                            <button
                              type="button"
                              className="nc-btn"
                              onClick={() => void handleResetPassword(u)}
                            >
                              Reset password
                            </button>
                            {u.id !== currentUser.id && (
                              <>
                                <button
                                  type="button"
                                  className="nc-btn"
                                  onClick={() => void handleToggleActive(u)}
                                >
                                  {u.is_active ? 'Suspend' : 'Activate'}
                                </button>
                                <button
                                  type="button"
                                  className="nc-btn nc-btn-danger"
                                  onClick={() => void handleDeleteUser(u)}
                                >
                                  Delete
                                </button>
                              </>
                            )}
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>

            {/* Mobile User Cards */}
            <div className="nc-admin-cards">
              {users.map((u) => {
                const pct = Math.min(
                  100,
                  Math.round((u.used_bytes / Math.max(1, u.quota_bytes)) * 100),
                );
                return (
                  <div
                    key={u.id}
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
                    <div
                      style={{
                        display: 'flex',
                        justifyContent: 'space-between',
                        alignItems: 'center',
                      }}
                    >
                      <div>
                        <strong>{u.username}</strong>
                        <div className="nc-mono-meta">
                          {u.item_count} items · {u.is_active ? 'active' : 'suspended'}
                        </div>
                      </div>
                      <button
                        type="button"
                        className={`nc-btn ${u.role === 'admin' ? 'nc-btn-primary' : ''}`}
                        onClick={() => void handleToggleRole(u)}
                      >
                        {u.role}
                      </button>
                    </div>

                    <div>
                      <div className="nc-mono-meta" style={{ marginBottom: '4px' }}>
                        {formatBytes(u.used_bytes)} / {formatBytes(u.quota_bytes)} ({pct}%)
                      </div>
                      <div className="nc-quota-track">
                        <div
                          className={`nc-quota-fill ${pct > 90 ? 'nc-quota-fill--warn' : ''}`}
                          style={{ width: `${pct}%` }}
                        />
                      </div>
                    </div>

                    <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
                      <input
                        className="nc-input"
                        type="number"
                        min={1}
                        style={{ flex: 1 }}
                        value={quotaDrafts[u.id] ?? 500}
                        onChange={(e) =>
                          setQuotaDrafts((prev) => ({
                            ...prev,
                            [u.id]: Number(e.target.value) || 1,
                          }))
                        }
                      />
                      <button
                        type="button"
                        className="nc-btn"
                        onClick={() => void handleUpdateQuota(u)}
                      >
                        Save MB
                      </button>
                    </div>

                    <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
                      <button
                        type="button"
                        className="nc-btn"
                        onClick={() => void handleResetPassword(u)}
                      >
                        Reset password
                      </button>
                      {u.id !== currentUser.id && (
                        <>
                          <button
                            type="button"
                            className="nc-btn"
                            onClick={() => void handleToggleActive(u)}
                          >
                            {u.is_active ? 'Suspend' : 'Activate'}
                          </button>
                          <button
                            type="button"
                            className="nc-btn nc-btn-danger"
                            onClick={() => void handleDeleteUser(u)}
                          >
                            Delete
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </>
        )}

        {updateCfg && (
          <form
            onSubmit={handleSaveUpdateConfig}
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
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: '8px' }}>
              <div>
                <h3 style={{ margin: 0, fontSize: '15px', fontWeight: 600 }}>Android App Auto-Update Source</h3>
                <div style={{ fontSize: '12.5px', color: 'var(--nc-text-muted)' }}>
                  Controls where Android clients check and download signed APK updates.
                </div>
              </div>
              <select
                className="nc-select"
                value={updateCfg.mode}
                onChange={(e) =>
                  setUpdateCfg({
                    ...updateCfg,
                    mode: e.target.value as AppUpdateConfig['mode'],
                  })
                }
              >
                <option value="github_releases">GitHub Releases</option>
                <option value="manual">Manual HTTPS URL</option>
                <option value="disabled">Disabled</option>
              </select>
            </div>

            {updateCfg.mode === 'github_releases' && (
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: '10px' }}>
                <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                  <span className="nc-section-label">GitHub repo (owner/name)</span>
                  <input
                    className="nc-input"
                    value={updateCfg.github_repo}
                    onChange={(e) => setUpdateCfg({ ...updateCfg, github_repo: e.target.value })}
                  />
                </label>
                <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                  <span className="nc-section-label">Release tag prefix</span>
                  <input
                    className="nc-input"
                    value={updateCfg.tag_prefix}
                    onChange={(e) => setUpdateCfg({ ...updateCfg, tag_prefix: e.target.value })}
                  />
                </label>
              </div>
            )}

            {updateCfg.mode === 'manual' && (
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', gap: '10px' }}>
                <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                  <span className="nc-section-label">Version name</span>
                  <input
                    className="nc-input"
                    value={updateCfg.manual_version_name}
                    placeholder="0.2.0"
                    onChange={(e) => setUpdateCfg({ ...updateCfg, manual_version_name: e.target.value })}
                  />
                </label>
                <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                  <span className="nc-section-label">Version code</span>
                  <input
                    className="nc-input"
                    type="number"
                    min={1}
                    value={updateCfg.manual_version_code}
                    onChange={(e) =>
                      setUpdateCfg({ ...updateCfg, manual_version_code: Number(e.target.value) || 0 })
                    }
                  />
                </label>
                <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                  <span className="nc-section-label">APK HTTPS URL</span>
                  <input
                    className="nc-input"
                    value={updateCfg.manual_apk_url}
                    placeholder="https://..."
                    onChange={(e) => setUpdateCfg({ ...updateCfg, manual_apk_url: e.target.value })}
                  />
                </label>
                <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                  <span className="nc-section-label">Expected SHA-256 (64 hex)</span>
                  <input
                    className="nc-input"
                    value={updateCfg.manual_sha256}
                    placeholder="64 hex chars"
                    onChange={(e) => setUpdateCfg({ ...updateCfg, manual_sha256: e.target.value })}
                  />
                </label>
              </div>
            )}

            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: '10px' }}>
              <label style={{ display: 'inline-flex', alignItems: 'center', gap: '8px', fontSize: '13px' }}>
                <input
                  type="checkbox"
                  checked={updateCfg.mandatory}
                  onChange={(e) => setUpdateCfg({ ...updateCfg, mandatory: e.target.checked })}
                />
                <span>Mark update as mandatory</span>
              </label>
              <button type="submit" className="nc-btn nc-btn-primary" disabled={savingUpdateCfg}>
                {savingUpdateCfg ? 'Saving...' : 'Save update settings'}
              </button>
            </div>
          </form>
        )}
    </div>
  );
}

export function AdminPanel({ onClose, ...rest }: AdminPanelProps) {
  return (
    <div className="nc-modal-overlay" onClick={onClose}>
      <div
        className="nc-modal nc-modal--wide"
        role="dialog"
        aria-modal="true"
        aria-label="User management and space quotas"
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <h2 style={{ margin: 0, fontSize: '18px', fontWeight: 700 }}>Admin</h2>
          <button
            type="button"
            className="nc-icon-btn"
            aria-label="Close admin panel"
            onClick={onClose}
          >
            <Icon name="close" size={18} />
          </button>
        </div>
        <AdminSettingsContent {...rest} />
      </div>
    </div>
  );
}
