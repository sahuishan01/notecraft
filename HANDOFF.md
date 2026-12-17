# NoteCraft — Project Handoff & Operational Status

Last updated: 2026-12-17

## Current Deployment State
- **Production URL**: `https://notes.algosculptor.com` (Caddy `/etc/caddy/sites/notecraft.caddy` -> `127.0.0.1:8150`)
- **Systemd Services**:
  - `notecraft.service`: serves `backend/target/release/notecraft-server` and `web/dist` on `127.0.0.1:8150`
  - `caddy.service`: reverse proxy + TLS termination
  - `github-runner@notecraft.service`: self-hosted Actions runner (`heaven` label) for Android CI & signed releases
- **Latest Releases**:
  - **Android**: Tag `android-v0.3.9` (`VersionCode: 18`), signed `notecraft-0.3.9-release.apk` (2.52 MiB) + `notecraft-0.3.9-release.aab` (4.93 MiB) + `SHA256SUMS.txt` + SLSA provenance published on GitHub Releases and served via `/api/v1/app/update`.
  - **Windows Desktop**: Tag `desktop-v0.2.0` (`VersionCode: 200`), Pure Win32 portable binary `notecraft-desktop-0.2.0-x86_64-pc-windows-msvc.exe` (416.50 KiB) + per-user Inno Setup installer `notecraft-desktop-setup-0.2.0.exe` (2.16 MiB) + `SHA256SUMS.txt` + SLSA provenance published on GitHub Releases and served via `/api/v1/app/update?platform=windows`.

## Implemented Scope
- **Baseline Platform & Plugins**: Auth (`Argon2id` + `HttpOnly` sessions), multi-user quotas (500 MiB default), user/anonymous read-only sharing, Admin Panel, `plugin-whiteboard`, `plugin-database`, `plugin-backlinks`, `plugin-daily-notes`, `plugin-search`, `plugin-export`.
- **Phase 1 — Editor & Rich Blocks (Complete)**:
  - Quota-accounted `/api/v1/attachments` service (`005_attachments.sql`, HTTP `Range` support, SVG/HTML attachment sandboxing, disk cleanup on item/user deletion, isolated `/api/v1/public/items/{token}/attachments/{id}`).
  - TipTap extensions in `web/src/plugins/plugin-notes/`: Slash command `/` menu, Callouts (`note`/`tip`/`warning`/`danger`), Toggle collapsible sections, KaTeX Inline & Block Math, lazy-loaded Mermaid diagrams, Image/PDF/File/Audio attachment blocks + `MediaRecorder` voice capture, live Outline & Word Count right-sidebar panel, and Markdown export/import round-tripping in `plugin-export`.
  - Android WebView support in `LockedWebView.kt` + `AndroidManifest.xml` (`onShowFileChooser` + same-origin `RECORD_AUDIO` / `onPermissionRequest`), customizable 2x2+ widgets + transparent icon-only 1x1 Single Quick Action widget (`WidgetConfigActivity`, `WidgetCustomization`, per-widget layout/theme/actions), and warm/cold shortcut routing (`ShortcutActions`).
- **Workspace Locks & Pure Win32 Windows Desktop Companion (Complete)**:
  - Server-side per-workspace Argon2id password locks (`backend/migrations/006_workspace_locks.sql`, `backend/src/routes/workspaces.rs`), HTTP `423 Locked` enforcement & child hiding across `/items*`, `/attachments*`, and `/public/items/*`, session-scoped `X-Client-Mode: desktop` bearer token handoff, owner account login password recovery fallback on `PUT`/`DELETE .../lock` and `POST .../unlock` (`recovery: true`), and `?platform=windows` OTA routing in `backend/src/routes/updates.rs`.
  - Web UI workspace lock management (`OrganizeModal.tsx`), unlock/recovery & relock flow (`FolderView.tsx`), and locked workspace badges / Relock All bar (`Shell.tsx`).
  - Ultra-minimal Pure Win32 + WinHTTP Windows desktop companion (`desktop/`): owner-drawn Grounded Warmth UI (`theme.rs`: `#1D211F`/`#242926`/`#2D3330`/`#84AC97`, dark scrollbars & rounded inputs/dialogs), always-on-top ARGB **Right-Edge Floating Bubbles** (`bubble_win.rs`: `N` Hub Bubble + compacted sticky & opened-note monogram bubbles with vertical dragging, tooltips, 1-click dock expand/collapse, and instant lock cleanup), system tray & balloon notifications, customizable floating Desktop Widget with active workspace selector & `[Switch]` modal, Always-on-Top Sticky Pads (`EditablePlain` two-way TipTap sync + safe `ReadOnlyRichPreview` with `"Open in Browser"` for rich blocks + workspace indicator + immediate memory wipe on lock/relock), per-workspace `Daily Notes / YYYY-MM` auto-grouping, DPAPI credential vault (`%LOCALAPPDATA%\NoteCraft\vault.dpapi`), synced `HKCU\...\Run` boot autostart, per-user Inno Setup installer (`desktop/installer/notecraft-setup.iss`), and SHA-256 verified Windows OTA (`desktop-v*` via `.github/workflows/windows-desktop-release.yml`).
- **Android UI Cohesion & Floating Note Bubbles (`android/` + `web/`)**:
  - Unified Grounded Warmth theming (`SetupScreen.kt` dark `#191D1B` inputs, sage `#84AC97` switches/cards; `LockedWebView.kt` rounded `#242926` error states).
  - Added both an **In-App Right-Edge Quick Note Bubble** (`LockedWebView.kt`) and system-wide **Always-On Chat-Head Overlay** (`BubbleOverlayService.kt` with `SYSTEM_ALERT_WINDOW` + `FOREGROUND_SERVICE_SPECIAL_USE`, draggable right-edge snapping, horizontal opened/sticky note switcher, pinned-TLS `BubbleApiClient.kt` + live WebView `CookieManager` read/create/save, and biometric lock shield).
  - Wired `NoteCraftAndroid.syncBubbleContext` and `window.notecraftOpenItem` in `web/src/core/Shell.tsx` + `androidBridge.ts` to stream unlocked workspace & opened note state safely to native Android bubbles.
- **Organization — Workspaces, Infinite Folders, Daily Auto-Grouping & Tagging (Complete)**:
  - Removed the left-sidebar create grid in favor of the bottom-right `QuickActionFab`, empty-state actions, and per-folder/workspace actions.
  - Added top-level `workspace` containers, persistent workspace selection (`notecraft-active-workspace` / `?workspace=`) scoping newly created notes/boards/databases/folders/daily-notes into the selected workspace via `Shell.tsx` and `PluginHost.ts`, infinite nested `folder` trees, drag-and-drop reparenting, `Organize & Tag` modal (`OrganizeModal.tsx`), `FolderView.tsx` main-pane overview, `[Folders | Tags]` sidebar grouping, live `#nested/tag` extraction in `plugin-notes`, `#tag` search in `plugin-search`, and automatic `Daily Notes / YYYY-MM` folder + `#daily` grouping in `plugin-daily-notes`.
  - Hardened backend `PATCH /api/v1/items/{id}` (`parent_id: null` unparenting, target write authorization, cycle guard) and safe non-`record` child promotion on `DELETE /api/v1/items/{id}`.

## Docs Map
- [README.md](README.md) — overview, plugin list, env vars, and quick start
- [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) — server setup, container & systemd config, Caddy, OTA config, backups, upgrades
- [docs/ANDROID.md](docs/ANDROID.md) — Android security model, WebView hooks, Gradle strict verification, CI/CD release runbook
- [TODO.md](TODO.md) — full feature backlog across Phases 1–4
- [AGENTS.md](AGENTS.md) — non-negotiable architecture rules & toolchain gotchas

## Next Up
- Continue remaining **Phase 2: Knowledge Graph, Navigation & Properties** items in [TODO.md](TODO.md) (Graph View, Outgoing Links, Hover/Peek preview, Typed Properties, Bookmarks/Saved Layouts, Quick Switcher, Transcluded Blocks, Version History).
