-- Per-workspace Argon2id locks, session unlock grants, and desktop OTA cache
CREATE TABLE IF NOT EXISTS workspace_locks (
    workspace_id TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    password_hash TEXT NOT NULL,
    updated_by TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS workspace_unlocks (
    session_token_hash TEXT NOT NULL REFERENCES sessions(token_hash) ON DELETE CASCADE,
    workspace_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    unlocked_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (session_token_hash, workspace_id)
);

CREATE INDEX IF NOT EXISTS idx_workspace_unlocks_expires
    ON workspace_unlocks(expires_at);

CREATE TABLE IF NOT EXISTS desktop_update_cache (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    tag_prefix TEXT NOT NULL DEFAULT 'desktop-v',
    cached_json TEXT NOT NULL DEFAULT '',
    cached_at INTEGER NOT NULL DEFAULT 0
);

INSERT OR IGNORE INTO desktop_update_cache (id, tag_prefix, cached_json, cached_at)
VALUES (1, 'desktop-v', '', 0);
