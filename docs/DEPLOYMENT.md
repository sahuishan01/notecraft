# NoteCraft Deployment, Operations & Requirements Guide

Complete setup, runtime, reverse-proxy, storage, OTA update, and upgrade guide for self-hosting NoteCraft.

---

## 1. Architecture Overview

NoteCraft runs as a single Rust (`axum` + `sqlx` SQLite WAL + FTS5) binary serving:
- The built React/Vite SPA static bundle (`STATIC_DIR`)
- REST API (`/api/v1/*`)
- Binary attachment upload/serving (`/api/v1/attachments/*` and isolated `/api/v1/public/items/{token}/attachments/{id}`)
- Android OTA update check & APK streaming proxy (`/api/v1/app/update`, `/api/v1/app/update/download`)

By design, NoteCraft binds strictly to loopback (`127.0.0.1:8150`) on the host and relies on **Caddy** (with Cloudflare TLS Full/Strict or ACME HTTP-01) for public HTTPS termination. Authentication is handled natively by NoteCraft (Argon2id + `HttpOnly; SameSite=Lax` cookies) rather than Caddy Basic Auth so public share links and authenticated sessions work across Web and Android WebView.

---

## 2. Requirements & Supported Toolchains

### Build-Time Requirements
| Component | Requirement | Notes |
| :--- | :--- | :--- |
| **Backend** | Rust stable toolchain (Edition 2021, e.g. via `rustup` in `~/.cargo/bin`) | Builds `notecraft-server` with bundled SQLite (`sqlx` runtime migrations). |
| **Web UI** | Node.js `>= 20.19` (container build uses `node:24-alpine`) + `npm` | `mermaid` is pinned to `^11.12.0` to stay compatible with Node 20 hosts; KaTeX CSS/fonts bundle locally with zero external CDNs. |
| **Android** | OpenJDK 21, Android SDK `platforms;android-35`, `build-tools;34.0.0`, `platform-tools` | Gradle Wrapper `8.11.1`; IPv4 JVM flag recommended on dual-stack Linux hosts. See [ANDROID.md](ANDROID.md). |
| **Container** | Rootless Podman + `podman compose` (or Docker Engine + Compose v2) | Optional if running via systemd directly. |

### Runtime Requirements (Host / VPS)
- Linux host with at least **512 MiB RAM** headroom (current systemd unit enforces `MemoryMax=512M` and `TasksMax=64`)
- Disk storage for SQLite database + binary attachments (`data/notecraft.db`, `-wal`, `-shm`, `data/attachments/`)
- Reverse proxy: native `caddy.service` (or compatible HTTPS terminator) for public TLS

---

## 3. Environment Variables

All runtime variables are read from process environment (see `backend/src/main.rs`, `routes/auth.rs`, `routes/attachments.rs`, and `routes/updates.rs`):

| Variable | Default | Description |
| :--- | :--- | :--- |
| `BIND_ADDR` | `127.0.0.1:8150` | TCP bind address. Keep on `127.0.0.1` on bare metal; set `0.0.0.0:8150` inside containers with host port mapped to `127.0.0.1:8150`. |
| `DATABASE_URL` | `sqlite://./data/notecraft.db?mode=rwc` | SQLite connection URI (`WAL` mode + foreign keys enabled on startup; migrations `001`–`005` run automatically). |
| `ATTACHMENTS_DIR` | `./data/attachments` | Root directory for uploaded images, PDFs, audio recordings, and arbitrary files (`{owner_id}/{attachment_id}`). Set explicitly to `/data/attachments` inside containers. |
| `STATIC_DIR` | `../web/dist` | Directory containing built Vite assets (`index.html`). |
| `COOKIE_SECURE` | unset | **MUST** be set to `true` when served over HTTPS (`https://...`) so session cookies carry the `Secure` attribute. |
| `UPDATE_MODE` | DB config (`github_releases`) | Optional override for Android OTA mode: `github_releases`, `manual`, or `disabled`. |
| `UPDATE_GITHUB_REPO` | DB config (`sahuishan01/notecraft`) | Optional override for GitHub `<owner>/<repo>` queried for OTA releases. |
| `UPDATE_TAG_PREFIX` | DB config (`android-v`) | Optional override for release tag prefix parsed for semver/APK assets. |

---

## 4. Production Deployment Options

### Option A: Bare-Metal / VPS (`systemd` + Caddy — Current VPS Setup)

#### 4.1 Build Backend & Web Assets
```bash
# 1. Build frontend bundle
cd web
npm ci --no-audit --no-fund
npm run typecheck && npm test -- --run && npm run build

# 2. Build optimized Rust release binary
export PATH="$HOME/.cargo/bin:$PATH"
cd ../backend
cargo clippy -- -D warnings && cargo test && cargo build --release
```

#### 4.2 Systemd Unit (`/etc/systemd/system/notecraft.service`)
```ini
[Unit]
Description=NoteCraft plugin-first workspace server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=/root/projects/notecraft
Environment=BIND_ADDR=127.0.0.1:8150
Environment=DATABASE_URL=sqlite:///root/projects/notecraft/data/notecraft.db?mode=rwc
Environment=ATTACHMENTS_DIR=/root/projects/notecraft/data/attachments
Environment=STATIC_DIR=/root/projects/notecraft/web/dist
Environment=COOKIE_SECURE=true
ExecStart=/root/projects/notecraft/backend/target/release/notecraft-server
Restart=on-failure
RestartSec=5
UMask=0077
NoNewPrivileges=true
MemoryMax=512M
TasksMax=64

[Install]
WantedBy=multi-user.target
```

Enable and verify:
```bash
sudo systemctl daemon-reload
sudo systemctl enable --now notecraft.service
systemctl is-active notecraft.service
curl -fsS http://127.0.0.1:8150/api/v1/health
```

#### 4.3 Caddy Reverse Proxy (`/etc/caddy/sites/notecraft.caddy`)
```caddyfile
notes.algosculptor.com {
	# Cloudflare terminates TLS; disable TLS-ALPN challenge when ACME renewals run via HTTP-01.
	tls {
		issuer acme {
			disable_tlsalpn_challenge
		}
	}
	log {
		output file /var/log/caddy/notecraft-access.log {
			roll_size 10mb
			roll_keep 3
		}
	}
	encode zstd gzip
	header {
		Strict-Transport-Security "max-age=31536000"
		X-Content-Type-Options nosniff
		X-Frame-Options DENY
		Referrer-Policy strict-origin-when-cross-origin
	}
	header /api/* Cache-Control no-store
	@html path / /index.html
	header @html Cache-Control no-store
	# NoteCraft handles Argon2id auth + HttpOnly cookies directly.
	reverse_proxy 127.0.0.1:8150
}
```
Reload Caddy after edits:
```bash
caddy validate --config /etc/caddy/Caddyfile && sudo systemctl reload caddy
```

---

### Option B: Rootless Podman (`compose.yaml` + `Containerfile`)

`Containerfile` runs a 3-stage build (`node:24-alpine` -> `rust:1-bookworm` -> `debian:bookworm-slim` unprivileged `UID 1000`) and persists both SQLite state and binary attachments on `/data`:

```bash
mkdir -p ./data
# Set COOKIE_SECURE=true when fronting with Caddy/HTTPS:
COOKIE_SECURE=true podman compose up -d --build
```
The container binds strictly to `127.0.0.1:8150` on the host. Put Caddy in front on the host using the same `reverse_proxy 127.0.0.1:8150` block above.

---

## 5. Initial Setup, Users, Quotas & Attachments

1. **First-Run Admin Onboarding**: When `users` is empty (`GET /api/v1/auth/me` returns `"needs_setup": true`), the first account registered via `/api/v1/auth/register` becomes the workspace **`admin`**. Subsequent public registrations return `403 Forbidden`; the admin creates additional users in **Settings -> Admin**.
2. **Quota Accounting (`500 MiB` Default)**:
   - Default per-user quota is `524,288,000` bytes (`500 MiB`), configurable per user (`>= 1024` bytes) in Admin Settings.
   - `used_bytes` sums both structured item payloads (`title + properties_json + content_json + search_text`) **and** binary files in `attachments` (`size_bytes`).
   - Uploads exceeding `MAX_ATTACHMENT_BYTES` (`25 MiB` per file) or exceeding remaining user quota return `413 Payload Too Large` without leaving orphaned files on disk.
   - Deleting an item or user removes database records transactionally and deletes the corresponding files under `ATTACHMENTS_DIR`, recalculating `used_bytes`.
3. **Attachment Security & Public Sharing**:
   - Safe media (`png`, `jpeg`, `gif`, `webp`, `avif`, `pdf`, standard `audio/*`, `video/*`) are served with `inline` disposition and `X-Content-Type-Options: nosniff`, supporting HTTP `Range` (`206 Partial Content`) requests for audio/media seeking.
   - Executable/scriptable formats (including `image/svg+xml` and `text/html`) are forced to `Content-Disposition: attachment` with `Content-Security-Policy: default-src 'none'; sandbox`.
   - Anonymous share tokens (`/share/<token>`) only expose the exact shared item and attachments where `attachments.item_id == shared_item.id` (`/api/v1/public/items/{token}/attachments/{id}`).

---

## 6. Android OTA Update Server Configuration

NoteCraft Server exposes:
- `GET /api/v1/app/update?version_code=<N>` — returns update availability, version metadata, SHA-256 checksum, and download path.
- `GET /api/v1/app/update/download` — streams the signed APK directly through NoteCraft's pinned origin so Android clients never connect out to GitHub directly during download.

Configuration can be managed in **Settings -> Admin -> Android App Updates** (persisted in SQLite table `app_update_config`) or overridden via `UPDATE_MODE`, `UPDATE_GITHUB_REPO`, and `UPDATE_TAG_PREFIX`:
- **`github_releases`** (default): Polls GitHub Releases API (5-minute server cache) for tags starting with `android-v`, reads `VersionCode: <N>` and `.apk` checksum/digest, and streams the `.apk` asset via `/api/v1/app/update/download`.
- **`manual`**: Serves a custom `https://` APK URL, version name/code, and SHA-256 configured by the admin.
- **`disabled`**: Always responds `update_available: false`.

---

## 7. Upgrades, Backups & Smoke Verification

### Upgrade Sequence
1. Pull latest changes (`git pull origin main`).
2. Rebuild frontend (`cd web && npm ci && npm run build`) and backend (`export PATH="$HOME/.cargo/bin:$PATH" && cd backend && cargo build --release`).
3. Restart service (`sudo systemctl restart notecraft.service`). Embedded SQLite migrations (`001`–`005+`) apply automatically on startup.
4. Run post-deploy checks:
   ```bash
   curl -fsS https://notes.algosculptor.com/api/v1/health
   # Expected: {"status":"ok"}

   curl -sS -o /dev/null -w '%{http_code}\n' https://notes.algosculptor.com/api/v1/attachments/probe
   # Expected: 401

   curl -fsS 'https://notes.algosculptor.com/api/v1/app/update?version_code=1'
   # Expected: JSON with latest_version_name & update_available
   ```

### Backup & Restore
SQLite runs in **WAL** mode and attachments live on disk under `ATTACHMENTS_DIR`. To capture a consistent point-in-time backup:
```bash
# 1. Online-safe SQLite snapshot (or stop notecraft.service briefly for exact DB+file consistency)
sqlite3 /root/projects/notecraft/data/notecraft.db ".backup '/tmp/notecraft-backup.db'"

# 2. Archive DB snapshot + attachments together
tar -C /root/projects/notecraft -czf "notecraft-backup-$(date +%F).tar.gz" \
  data/attachments \
  -C /tmp notecraft-backup.db
rm -f /tmp/notecraft-backup.db
```
Restore by stopping `notecraft.service`, restoring `data/notecraft.db` (removing any stale `-wal`/`-shm` files) and `data/attachments/`, fixing permissions (`chmod 700 data`), and starting `notecraft.service`.
