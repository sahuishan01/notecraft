import { useEffect, useState, type FormEvent } from 'react';
import { api, type ApiTokenSummary, type CreatedApiToken } from './api';

interface McpTokensSettingsProps {
  onNotify: (msg: string, level?: 'info' | 'success' | 'error') => void;
}

export function McpTokensSettings({ onNotify }: McpTokensSettingsProps) {
  const [tokens, setTokens] = useState<ApiTokenSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [name, setName] = useState('');
  const [creating, setCreating] = useState(false);
  const [revealed, setRevealed] = useState<CreatedApiToken | null>(null);
  const [copied, setCopied] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      setTokens(await api.tokens.list());
    } catch (err) {
      onNotify((err as Error).message, 'error');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const handleCreate = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) return;
    setCreating(true);
    try {
      const created = await api.tokens.create(trimmed);
      setRevealed(created);
      setName('');
      await load();
      onNotify('MCP token created.', 'success');
    } catch (err) {
      onNotify((err as Error).message, 'error');
    } finally {
      setCreating(false);
    }
  };

  const handleRevoke = async (id: string) => {
    try {
      await api.tokens.revoke(id);
      setTokens((prev) => prev.filter((t) => t.id !== id));
      onNotify('Token revoked.', 'info');
    } catch (err) {
      onNotify((err as Error).message, 'error');
    }
  };

  const handleCopy = async (value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  const mcpEndpoint =
    typeof window !== 'undefined' ? `${window.location.origin}/api/v1/mcp` : '/api/v1/mcp';

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '14px' }}>
      <div className="nc-sync-card">
        <div className="nc-sync-row">
          <span className="nc-section-label">MCP Endpoint</span>
          <code className="nc-mono-meta">{mcpEndpoint}</code>
        </div>
        <div style={{ fontSize: '12.5px', color: 'var(--nc-text-muted)' }}>
          Streamable HTTP JSON-RPC 2.0 endpoint authenticated via{' '}
          <code className="nc-mono-meta">Authorization: Bearer &lt;token&gt;</code> for all items,
          search, links, backlinks, attachments, workspace locks, and plugin KV.
        </div>
      </div>

      <form onSubmit={(e) => void handleCreate(e)} style={{ display: 'flex', gap: '8px' }}>
        <input
          className="nc-input"
          type="text"
          required
          maxLength={80}
          placeholder="Token name (e.g. Claude Desktop, Cursor)"
          aria-label="MCP token name"
          style={{ flex: 1 }}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button type="submit" className="nc-btn nc-btn-primary" disabled={creating}>
          {creating ? 'Creating…' : 'Create token'}
        </button>
      </form>

      {revealed && (
        <div className="nc-sync-card" style={{ borderColor: 'var(--nc-accent)' }}>
          <div style={{ fontSize: '12.5px', fontWeight: 600 }}>
            Copy your token now — it will not be shown again:
          </div>
          <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
            <code
              className="nc-mono-meta"
              style={{ flex: 1, wordBreak: 'break-all', color: 'var(--nc-text)' }}
            >
              {revealed.token}
            </code>
            <button
              type="button"
              className="nc-btn"
              onClick={() => void handleCopy(revealed.token)}
            >
              {copied ? 'Copied' : 'Copy'}
            </button>
          </div>
        </div>
      )}

      {loading ? (
        <div className="nc-mono-meta">Loading tokens…</div>
      ) : tokens.length === 0 ? (
        <div style={{ fontSize: '13px', color: 'var(--nc-text-muted)' }}>
          No MCP tokens created yet.
        </div>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
          {tokens.map((tok) => (
            <div key={tok.id} className="nc-sync-card" style={{ padding: '10px 12px' }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px' }}>
                <div>
                  <div style={{ fontWeight: 600, fontSize: '13px' }}>{tok.name}</div>
                  <div className="nc-mono-meta">
                    {tok.token_prefix}… · {tok.scopes}
                    {tok.last_used_at
                      ? ` · last used ${new Intl.DateTimeFormat(undefined, {
                          dateStyle: 'short',
                          timeStyle: 'short',
                        }).format(new Date(tok.last_used_at))}`
                      : ' · never used'}
                  </div>
                </div>
                <button
                  type="button"
                  className="nc-btn nc-btn-danger"
                  style={{ padding: '4px 9px', fontSize: '12px' }}
                  onClick={() => void handleRevoke(tok.id)}
                >
                  Revoke
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
