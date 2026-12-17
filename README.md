# NoteCraft

A lightweight, self-hosted, **plugin-first** note and knowledge workspace built with **Rust (Axum + SQLite FTS5)**, **React + TypeScript + Vite**, a **hardened Android client** (`com.notecraft.app`), and an ultra-minimal **Pure Win32 + WinHTTP Windows desktop companion** (`desktop/`).

Every workspace capability lives inside an isolated plugin on top of the frozen SDK (`web/src/sdk/types.ts`) and unified item storage:

- **`plugin-notes`**: Rich block & Markdown editor (TipTap) with **Slash commands (`/`)**, **Callouts** (`note`/`tip`/`warning`/`danger`), **Toggle sections**, **LaTeX Math** (inline & block via bundled KaTeX), **Mermaid diagrams**, **Image / PDF / File attachments**, **Voice Audio Recorder**, `[[wikilinks]]`, and a live **Outline & Word Count** right sidebar
- **`plugin-whiteboard`**: Infinite canvas (Excalidraw) with searchable text extraction
- **`plugin-database`**: Structured collections with switchable **Table** and drag-and-drop **Kanban** views (`text`, `number`, `select`, `date`, `checkbox`)
- **`plugin-backlinks`**: Right-sidebar panel showing incoming links across items
- **`plugin-daily-notes`**: One-click daily note creation & date jump (`Ctrl+Alt+D`)
- **`plugin-search`**: Global SQLite FTS5 full-text search (`Ctrl+K`)
- **`plugin-export`**: Zero-lock-in workspace `.zip` export (`.md` incl. callouts/toggles/math/Mermaid/attachments, `.excalidraw`, `.json`) and `.md` import

## Multi-User, Sharing, Quotas & Attachments

- **Built-in Auth**: Argon2id password hashing + `HttpOnly; SameSite=Lax` session cookies. First-time setup creates the `admin` account; subsequent users are managed in **Settings -> Admin**.
- **Per-User Space Quotas**: Default **500 MiB** per user (configurable by admins), enforced transactionally across both structured items and uploaded binary attachments (`413 Payload Too Large` on limit exceeded; physical files removed automatically on delete).
- **Isolated Binary Attachments (`/api/v1/attachments`)**: Supports up to 25 MiB per file via picker, paste, drag-and-drop, or voice recorder with HTTP `Range` media seeking and forced sandboxed downloads for unsafe MIME types (e.g. SVG/HTML).
- **Sharing**:
  - **Workspace Users**: Share items with `Can View` or `Can Edit` permissions (databases inherit access to child rows).
  - **Anonymous Read-Only Links (`/share/<token>`)**: SHA-256 hashed tokens exposing only the shared item and its own attachments in read-only mode with zero leakage of other workspace data.

## Windows Desktop Client & Workspace Locks

The repository includes an ultra-lightweight **Pure Win32 + WinHTTP** desktop application (`desktop/`) with zero webview or async-runtime overhead:

- **System Tray & Balloon Notifications**: Quick access to new notes, Daily Notes, Sticky Pads, Browser jump, Workspace Unlock/Relock, and update alerts with automatic working-set memory trimming.
- **Desktop Quick Widget**: Draggable rounded dark-slate Grounded Warmth widget (`#1D211F` / `#242926` / `#84AC97`) with owner-drawn modern buttons & inputs (`theme.rs`), customizable quick actions, an **Always on Top** toggle, and a `●` compact button onto the right-side bubble dock.
- **Right-Edge Floating Note Bubbles (`bubble_win.rs`)**: Always-on-top ARGB circular bubble dock pinned to the right edge of the work area, featuring a Master `N` Hub Bubble (opens/collapses the Desktop Widget), stacked 2-letter monogram Note Bubbles for compacted stickies and recently opened notes, hover tooltip pills with an explicit `×` close button, bottom-center drag-and-drop `Drop to Close` overlay target + vertical edge dragging, instant expand/collapse beside the bubble dock, and automatic removal when a workspace is locked/relocked.
- **Always-on-Top Sandboxed Markdown Sticky Pads (`md_view.rs`, `markdown.rs`)**: Resizable sticky note windows supporting dual `[View | Edit]` mode: pure-Rust/pure-GDI Markdown rendering (headings, bold/italic/strike, inline code pills, passive read-only dark fenced code blocks, quotes/callouts, tables, and clickable checkboxes) with zero HTML/JavaScript/RTF/shell execution, two-way `EditablePlain` TipTap sync, safe `ReadOnlyRichPreview` for rich workspace blocks, hardened URL validation in `open_url_in_browser`, and immediate memory wipe on workspace lock/relock.
- **Server-Verified Workspace Locks**: Per-workspace Argon2id passwords enforced across Web, Android, and Windows Desktop (`423 Locked`), with **owner account login password recovery fallback** (`PUT`/`DELETE .../lock`, `POST .../unlock` with `recovery`). Session credentials are protected at rest via Windows DPAPI (`%LOCALAPPDATA%\NoteCraft\vault.dpapi`).
- **Installer, Autostart & OTA Updates**: Per-user Inno Setup installer (`desktop/installer/notecraft-setup.iss`) with `"Start on Windows boot"` (`HKCU\...\Run`) synced to the tray menu, plus SHA-256 verified Windows OTA via `/api/v1/app/update?platform=windows`.

## Android Client & OTA Updates

The repository includes a native Kotlin/Compose Android shell (`android/`) featuring SPKI TLS certificate pinning (encrypted via Tink), optional Biometric/Device lock policies, `FLAG_SECURE` screenshot blocking, persistent right-edge **Floating Note & Sticky Bubbles** (both in-app quick switcher bubble and default-on system-wide `BubbleOverlayService` Chat Head that persists across app minimization over other apps, featuring top-left `×` close pills, bottom-center drag-to-close drop targets, inline sticky editing, and lock-shield protection), home widgets, Quick Settings tile, WebView file picker + microphone support, and SHA-256 verified in-app OTA updates via NoteCraft's `/api/v1/app/update*` endpoints.

See [docs/ANDROID.md](docs/ANDROID.md) for signing, verification, and release details.

## Quick Start

### Local Development
```bash
# 1. Build frontend (Node >= 20.19)
cd web && npm ci && npm run build

# 2. Run backend (serves built SPA + API; ensure Rust toolchain is on PATH)
export PATH="$HOME/.cargo/bin:$PATH"
cd ../backend && cargo run --release
```
By default, `notecraft-server` listens on `http://127.0.0.1:8150` and stores SQLite data in `./data/notecraft.db` and binary uploads in `./data/attachments`.

### Container (Podman / Docker Compose)
```bash
mkdir -p ./data
COOKIE_SECURE=true podman compose up -d --build
```
Maps `127.0.0.1:8150` on the host and mounts `./data` to `/data` (`DATABASE_URL` + `ATTACHMENTS_DIR`). Place Caddy or your HTTPS reverse proxy in front.

## Environment Variables

| Variable | Default | Description |
| :--- | :--- | :--- |
| `BIND_ADDR` | `127.0.0.1:8150` | TCP listen address |
| `DATABASE_URL` | `sqlite://./data/notecraft.db?mode=rwc` | SQLite connection URI (WAL + FTS5 + auto-migrations) |
| `ATTACHMENTS_DIR` | `./data/attachments` | Persistent directory for uploaded media/files |
| `STATIC_DIR` | `../web/dist` | Path to built Vite frontend bundle |
| `COOKIE_SECURE` | unset | Set to `true` when serving over HTTPS |
| `UPDATE_MODE` | DB config (`github_releases`) | Optional override: `github_releases`, `manual`, or `disabled` |
| `UPDATE_GITHUB_REPO` | DB config (`sahuishan01/notecraft`) | GitHub `<owner>/<repo>` for OTA release checks |
| `UPDATE_TAG_PREFIX` | DB config (`android-v`) | Git tag prefix parsed for Android OTA releases |
| `DESKTOP_UPDATE_TAG_PREFIX` | DB config (`desktop-v`) | Git tag prefix parsed for Windows Desktop OTA releases |

## Documentation

- [Deployment & Operations Runbook](docs/DEPLOYMENT.md) — systemd, Caddy TLS proxy, backups, upgrades, and OTA configuration
- [Android Build & Release Guide](docs/ANDROID.md) — WebView security, Gradle strict verification, CI/CD, and signing secrets setup
- [Roadmap & TODOs](TODO.md) — Planned Phases 2–4 (Graph View, Relations/Formulas, Offline Sync, MCP & AI)
- [AI Agent Guardrails](AGENTS.md) & [Session Handoff](HANDOFF.md) — Plugin architecture constraints and operational state

## Verification Gates

```bash
# Backend
export PATH="$HOME/.cargo/bin:$PATH"
cd backend && cargo clippy -- -D warnings && cargo test

# Frontend
cd ../web && npm run typecheck && npm test -- --run && npm run build

# Desktop Companion (core unit tests on Linux; full Win32 target check & Windows CI release)
cd ../desktop && cargo clippy -- -D warnings && cargo test

# Android
cd ../android && JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true" \
  ./gradlew --no-daemon --dependency-verification strict testReleaseUnitTest lintRelease assembleDebug
```

## License

[MIT](LICENSE)
