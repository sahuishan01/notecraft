# NoteCraft

A lightweight, self-hosted, **plugin-first** note and knowledge workspace built with **Rust (Axum + SQLite FTS5)** and **React + TypeScript + Vite**.

Every major feature is implemented as an isolated plugin on top of a frozen core SDK (`web/src/sdk/types.ts`) and unified item schema:

- **`plugin-notes`**: Rich block & Markdown editor (TipTap) with checklists and `[[wikilinks]]`
- **`plugin-whiteboard`**: Infinite canvas (Excalidraw) with searchable text extraction
- **`plugin-database`**: Structured collections with switchable **Table** and drag-and-drop **Kanban** views
- **`plugin-backlinks`**: Right-sidebar panel showing incoming links
- **`plugin-daily-notes`**: One-click daily note creation & date jump (`Ctrl+Alt+D`)
- **`plugin-search`**: Global SQLite FTS5 full-text search (`Ctrl+K`)
- **`plugin-export`**: Zero-lock-in workspace `.zip` export (`.md`, `.excalidraw`, `.json`) and `.md` import

## Multi-User, Sharing & Quotas

- **Built-in Auth**: Argon2id password hashing + `HttpOnly; SameSite=Lax` session cookies. First-time setup creates the `admin` account; subsequent users are created by an admin in the **Admin Panel**.
- **Per-User Space Quotas**: Default **500 MB** per user (configurable per user by admins), enforced transactionally in SQLite (`413 Payload Too Large` on limit exceeded).
- **Sharing**:
  - **Workspace Users**: Share items with `Can View` or `Can Edit` permissions (databases inherit access to child rows).
  - **Anonymous Read-Only Links (`/share/<token>`)**: SHA-256 hashed tokens exposing only the exact shared item in read-only mode with zero leakage of other workspace data.

## Quick Start

### Local Development
```bash
# 1. Build frontend
cd web && npm install && npm run build

# 2. Run backend (serves built SPA + API)
cd ../backend && cargo run --release
```
By default, `notecraft-server` listens on `http://127.0.0.1:8150` and stores SQLite data in `./data/notecraft.db`.

### Container (Podman / Docker Compose)
```bash
podman compose up -d --build
```

## Environment Variables

| Variable | Default | Description |
| :--- | :--- | :--- |
| `BIND_ADDR` | `127.0.0.1:8150` | Listen address |
| `DATABASE_URL` | `sqlite://./data/notecraft.db?mode=rwc` | SQLite connection string |
| `STATIC_DIR` | `../web/dist` | Path to built frontend bundle |
| `COOKIE_SECURE` | unset | Set to `true` when serving over HTTPS |

## Tests

```bash
cd backend && cargo clippy -- -D warnings && cargo test
cd web && npm run typecheck && npm test -- --run
```

## License

[MIT](LICENSE)
