# NoteCraft — Project Handoff & Operational Status

Last updated: 2026-12-17

## Current Deployment State
- **Production URL**: `https://notes.algosculptor.com` (Caddy `/etc/caddy/sites/notecraft.caddy` -> `127.0.0.1:8150`)
- **Systemd Services**:
  - `notecraft.service`: serves `backend/target/release/notecraft-server` and `web/dist` on `127.0.0.1:8150`
  - `caddy.service`: reverse proxy + TLS termination
  - `github-runner@notecraft.service`: self-hosted Actions runner (`heaven` label) for Android CI & signed releases
- **Latest Android Release**: Tag `android-v0.3.6` (`VersionCode: 15`), signed APK + AAB + `SHA256SUMS.txt` + SLSA provenance published on GitHub Releases and served via live OTA (`/api/v1/app/update`).

## Implemented Scope
- **Baseline Platform & Plugins**: Auth (`Argon2id` + `HttpOnly` sessions), multi-user quotas (500 MiB default), user/anonymous read-only sharing, Admin Panel, `plugin-whiteboard`, `plugin-database`, `plugin-backlinks`, `plugin-daily-notes`, `plugin-search`, `plugin-export`.
- **Phase 1 — Editor & Rich Blocks (Complete)**:
  - Quota-accounted `/api/v1/attachments` service (`005_attachments.sql`, HTTP `Range` support, SVG/HTML attachment sandboxing, disk cleanup on item/user deletion, isolated `/api/v1/public/items/{token}/attachments/{id}`).
  - TipTap extensions in `web/src/plugins/plugin-notes/`: Slash command `/` menu, Callouts (`note`/`tip`/`warning`/`danger`), Toggle collapsible sections, KaTeX Inline & Block Math, lazy-loaded Mermaid diagrams, Image/PDF/File/Audio attachment blocks + `MediaRecorder` voice capture, live Outline & Word Count right-sidebar panel, and Markdown export/import round-tripping in `plugin-export`.
  - Android WebView support in `LockedWebView.kt` + `AndroidManifest.xml` (`onShowFileChooser` + same-origin `RECORD_AUDIO` / `onPermissionRequest`), customizable 2x2+ widgets + transparent icon-only 1x1 Single Quick Action widget (`WidgetConfigActivity`, `WidgetCustomization`, per-widget layout/theme/actions), and warm/cold shortcut routing (`ShortcutActions`).
- **Organization — Workspaces, Infinite Folders, Daily Auto-Grouping & Tagging (Complete)**:
  - Removed the left-sidebar create grid in favor of the bottom-right `QuickActionFab`, empty-state actions, and per-folder/workspace actions.
  - Added top-level `workspace` containers, infinite nested `folder` trees, drag-and-drop reparenting, `Organize & Tag` modal (`OrganizeModal.tsx`), `FolderView.tsx` main-pane overview, `[Folders | Tags]` sidebar grouping, live `#nested/tag` extraction in `plugin-notes`, `#tag` search in `plugin-search`, and automatic `Daily Notes / YYYY-MM` folder + `#daily` grouping in `plugin-daily-notes`.
  - Hardened backend `PATCH /api/v1/items/{id}` (`parent_id: null` unparenting, target write authorization, cycle guard) and safe non-`record` child promotion on `DELETE /api/v1/items/{id}`.

## Docs Map
- [README.md](README.md) — overview, plugin list, env vars, and quick start
- [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) — server setup, container & systemd config, Caddy, OTA config, backups, upgrades
- [docs/ANDROID.md](docs/ANDROID.md) — Android security model, WebView hooks, Gradle strict verification, CI/CD release runbook
- [TODO.md](TODO.md) — full feature backlog across Phases 1–4
- [AGENTS.md](AGENTS.md) — non-negotiable architecture rules & toolchain gotchas

## Next Up
- Continue remaining **Phase 2: Knowledge Graph, Navigation & Properties** items in [TODO.md](TODO.md) (Graph View, Outgoing Links, Hover/Peek preview, Typed Properties, Bookmarks/Saved Layouts, Quick Switcher, Transcluded Blocks, Version History).
