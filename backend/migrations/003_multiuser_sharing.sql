-- 1. Extend users with role, active status, and byte quota tracking
ALTER TABLE users ADD COLUMN role TEXT NOT NULL DEFAULT 'user';
ALTER TABLE users ADD COLUMN is_active INTEGER NOT NULL DEFAULT 1;
ALTER TABLE users ADD COLUMN quota_bytes INTEGER NOT NULL DEFAULT 524288000;
ALTER TABLE users ADD COLUMN used_bytes INTEGER NOT NULL DEFAULT 0;

-- Promote the earliest existing user (owner) to admin
UPDATE users
SET role = 'admin'
WHERE id = (SELECT id FROM users ORDER BY created_at ASC LIMIT 1);

-- 2. Add owner_id to items and backfill to earliest user
ALTER TABLE items ADD COLUMN owner_id TEXT REFERENCES users(id) ON DELETE CASCADE;
CREATE INDEX IF NOT EXISTS idx_items_owner ON items(owner_id);

UPDATE items
SET owner_id = (SELECT id FROM users ORDER BY created_at ASC LIMIT 1)
WHERE owner_id IS NULL;

-- Recalculate initial used_bytes for all users from existing items
UPDATE users
SET used_bytes = COALESCE((
    SELECT SUM(LENGTH(title) + LENGTH(properties_json) + LENGTH(content_json) + LENGTH(search_text))
    FROM items
    WHERE items.owner_id = users.id
), 0);

-- 3. Item sharing table (user-to-user permissions)
CREATE TABLE IF NOT EXISTS item_shares (
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    shared_with_user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (permission IN ('view', 'edit')),
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (item_id, shared_with_user_id)
);

CREATE INDEX IF NOT EXISTS idx_item_shares_user ON item_shares(shared_with_user_id);

-- 3b. Anonymous public read-only share links (token stored SHA-256 hashed)
CREATE TABLE IF NOT EXISTS public_shares (
    token_hash TEXT PRIMARY KEY,
    item_id TEXT NOT NULL UNIQUE REFERENCES items(id) ON DELETE CASCADE,
    created_by TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL
);

-- 4. Per-user plugin state & KV
CREATE TABLE IF NOT EXISTS user_plugin_state (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    plugin_id TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    settings_json TEXT NOT NULL DEFAULT '{}',
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, plugin_id)
);

INSERT OR IGNORE INTO user_plugin_state (user_id, plugin_id, enabled, settings_json, updated_at)
SELECT u.id, p.plugin_id, p.enabled, p.settings_json, p.updated_at
FROM plugin_state p
CROSS JOIN (SELECT id FROM users ORDER BY created_at ASC LIMIT 1) u;

CREATE TABLE IF NOT EXISTS user_plugin_kv (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    plugin_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value_json TEXT NOT NULL DEFAULT '{}',
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, plugin_id, key)
);

INSERT OR IGNORE INTO user_plugin_kv (user_id, plugin_id, key, value_json, updated_at)
SELECT u.id, k.plugin_id, k.key, k.value_json, k.updated_at
FROM plugin_kv k
CROSS JOIN (SELECT id FROM users ORDER BY created_at ASC LIMIT 1) u;
