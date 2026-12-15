CREATE TABLE IF NOT EXISTS app_update_config (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    mode TEXT NOT NULL DEFAULT 'github_releases',
    github_repo TEXT NOT NULL DEFAULT 'sahuishan01/notecraft',
    tag_prefix TEXT NOT NULL DEFAULT 'android-v',
    manual_version_name TEXT NOT NULL DEFAULT '',
    manual_version_code INTEGER NOT NULL DEFAULT 0,
    manual_apk_url TEXT NOT NULL DEFAULT '',
    manual_sha256 TEXT NOT NULL DEFAULT '',
    manual_notes TEXT NOT NULL DEFAULT '',
    mandatory INTEGER NOT NULL DEFAULT 0,
    cached_json TEXT NOT NULL DEFAULT '',
    cached_at INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0
);

INSERT OR IGNORE INTO app_update_config (id, mode, github_repo, tag_prefix, updated_at)
VALUES (1, 'github_releases', 'sahuishan01/notecraft', 'android-v', 0);
