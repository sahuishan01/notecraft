import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api, formatBytes, type AuthUser, type UserSummary } from './api';

interface AdminPanelProps {
  currentUser: AuthUser;
  onClose: () => void;
  onNotify: (msg: string, level?: 'info' | 'success' | 'error') => void;
  onQuotaChanged: () => void;
}

const MB = 1024 * 1024;

export function AdminPanel({
  currentUser,
  onClose,
  onNotify,
  onQuotaChanged,
}: AdminPanelProps) {
  const [users, setUsers] = useState<UserSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [role, setRole] = useState<'user' | 'admin'>('user');
  const [quotaMb, setQuotaMb] = useState(500);
  const [quotaDrafts, setQuotaDrafts] = useState<Record<string, number>>({});

  const loadUsers = useCallback(async () => {
    setLoading(true);
    try {
      const rows = await api.admin.listUsers();
      setUsers(rows);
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
          width: 'min(920px, 95vw)',
          maxHeight: '86vh',
          overflowY: 'auto',
          background: 'var(--nc-surface)',
          border: '1px solid var(--nc-border)',
          borderRadius: '10px',
          padding: '20px',
          display: 'flex',
          flexDirection: 'column',
          gap: '18px',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div>
            <div className="nc-mono-label">Administration</div>
            <h2 style={{ margin: '4px 0 0 0', fontSize: '18px' }}>User Management & Space Quotas</h2>
          </div>
          <button className="nc-btn" onClick={onClose}>
            Close
          </button>
        </div>

        <form
          onSubmit={handleCreateUser}
          style={{
            display: 'flex',
            flexWrap: 'wrap',
            gap: '8px',
            alignItems: 'flex-end',
            padding: '12px',
            background: 'var(--nc-bg)',
            border: '1px solid var(--nc-border)',
            borderRadius: 'var(--nc-radius)',
          }}
        >
          <label style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
            <span className="nc-mono-label">Username</span>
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
            <span className="nc-mono-label">Password</span>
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
            <span className="nc-mono-label">Role</span>
            <select
              className="nc-select"
              value={role}
              onChange={(e) => setRole(e.target.value as 'admin' | 'user')}
            >
              <option value="user">User</option>
              <option value="admin">Admin</option>
            </select>
          </label>
          <label style={{ display: 'flex', flexDirection: 'column', gap: '4px', width: '110px' }}>
            <span className="nc-mono-label">Quota (MB)</span>
            <input
              className="nc-input"
              type="number"
              min={1}
              value={quotaMb}
              onChange={(e) => setQuotaMb(Number(e.target.value) || 500)}
            />
          </label>
          <button type="submit" className="nc-btn nc-btn-primary">
            + Create User
          </button>
        </form>

        {loading ? (
          <div style={{ color: 'var(--nc-text-muted)' }}>Loading users...</div>
        ) : (
          <div style={{ overflowX: 'auto' }}>
            <table style={{ width: '100%', borderCollapse: 'collapse' }}>
              <thead>
                <tr style={{ borderBottom: '1px solid var(--nc-border)' }}>
                  <th style={{ textAlign: 'left', padding: '8px' }}>
                    <span className="nc-mono-label">User</span>
                  </th>
                  <th style={{ textAlign: 'left', padding: '8px' }}>
                    <span className="nc-mono-label">Role</span>
                  </th>
                  <th style={{ textAlign: 'left', padding: '8px' }}>
                    <span className="nc-mono-label">Space Usage</span>
                  </th>
                  <th style={{ textAlign: 'left', padding: '8px' }}>
                    <span className="nc-mono-label">Quota (MB)</span>
                  </th>
                  <th style={{ textAlign: 'left', padding: '8px' }}>
                    <span className="nc-mono-label">Actions</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {users.map((u) => {
                  const pct = Math.min(100, Math.round((u.used_bytes / Math.max(1, u.quota_bytes)) * 100));
                  return (
                    <tr key={u.id} style={{ borderBottom: '1px solid var(--nc-border)' }}>
                      <td style={{ padding: '8px' }}>
                        <strong>{u.username}</strong>
                        <div className="nc-mono-label">
                          {u.item_count} items · {u.is_active ? 'active' : 'suspended'}
                        </div>
                      </td>
                      <td style={{ padding: '8px' }}>
                        <button
                          className={`nc-btn ${u.role === 'admin' ? 'nc-btn-primary' : ''}`}
                          style={{ padding: '4px 8px', fontSize: '12px' }}
                          onClick={() => void handleToggleRole(u)}
                        >
                          {u.role}
                        </button>
                      </td>
                      <td style={{ padding: '8px', minWidth: '170px' }}>
                        <div style={{ fontSize: '12px', marginBottom: '4px' }}>
                          {formatBytes(u.used_bytes)} / {formatBytes(u.quota_bytes)} ({pct}%)
                        </div>
                        <div
                          style={{
                            height: '6px',
                            background: 'var(--nc-bg)',
                            borderRadius: '4px',
                            overflow: 'hidden',
                          }}
                        >
                          <div
                            style={{
                              width: `${pct}%`,
                              height: '100%',
                              background: pct > 90 ? 'var(--nc-danger)' : 'var(--nc-accent)',
                            }}
                          />
                        </div>
                      </td>
                      <td style={{ padding: '8px' }}>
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
                            className="nc-btn"
                            style={{ padding: '4px 8px', fontSize: '12px' }}
                            onClick={() => void handleUpdateQuota(u)}
                          >
                            Save
                          </button>
                        </div>
                      </td>
                      <td style={{ padding: '8px' }}>
                        <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap' }}>
                          <button
                            className="nc-btn"
                            style={{ padding: '4px 8px', fontSize: '12px' }}
                            onClick={() => void handleResetPassword(u)}
                          >
                            Reset PW
                          </button>
                          {u.id !== currentUser.id && (
                            <>
                              <button
                                className="nc-btn"
                                style={{ padding: '4px 8px', fontSize: '12px' }}
                                onClick={() => void handleToggleActive(u)}
                              >
                                {u.is_active ? 'Suspend' : 'Activate'}
                              </button>
                              <button
                                className="nc-btn"
                                style={{
                                  padding: '4px 8px',
                                  fontSize: '12px',
                                  borderColor: 'var(--nc-danger)',
                                  color: 'var(--nc-danger)',
                                }}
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
        )}
      </div>
    </div>
  );
}
