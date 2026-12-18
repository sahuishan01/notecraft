# NoteCraft — Project Handoff & Operational Status

Last updated: 2026-12-18

## Current Deployment State
- **Production URL**: `https://notes.algosculptor.com` (Caddy `/etc/caddy/sites/notecraft.caddy` -> `127.0.0.1:8150`)
- **Systemd Services**:
  - `notecraft.service`: serves `backend/target/release/notecraft-server` and `web/dist` on `127.0.0.1:8150`
  - `caddy.service`: reverse proxy + TLS termination
  - `github-runner@notecraft.service`: self-hosted Actions runner (`heaven` label) for Android CI & signed releases
- **Latest Releases**:
  - **Android**: Tag `android-v0.3.12` (`VersionCode: 21`), signed `notecraft-0.3.12-release.apk` (2,698,235 bytes / 2.57 MiB) + `notecraft-0.3.12-release.aab` (5,276,016 bytes / 5.03 MiB) + `SHA256SUMS.txt` + SLSA provenance published on GitHub Releases and served via `/api/v1/app/update`.
  - **Windows Desktop**: Tag `desktop-v0.2.4` (`VersionCode: 204`), Pure Win32 portable binary `notecraft-desktop-0.2.4-x86_64-pc-windows-msvc.exe` (517,632 bytes / 505.50 KiB) + per-user Inno Setup installer `notecraft-desktop-setup-0.2.4.exe` (2,307,740 bytes / 2.20 MiB) + `SHA256SUMS.txt` + SLSA provenance published on GitHub Releases and served via `/api/v1/app/update?platform=windows`.

## Implemented Scope
- **Baseline Platform & Plugins**: Auth (`Argon2id` + `HttpOnly` sessions), multi-user quotas (500 MiB default), user/anonymous read-only sharing, Admin Panel, `plugin-whiteboard`, `plugin-database`, `plugin-backlinks`, `plugin-daily-notes`, `plugin-search`, `plugin-export`.
- **Phase 1 — Editor & Rich Blocks (Complete)**:
  - Quota-accounted `/api/v1/attachments` service (`005_attachments.sql`, HTTP `Range` support, SVG/HTML attachment sandboxing, disk cleanup on item/user deletion, isolated `/api/v1/public/items/{token}/attachments/{id}`).
  - TipTap extensions in `web/src/plugins/plugin-notes/`: Slash command `/` menu, Callouts (`note`/`tip`/`warning`/`danger`), Toggle collapsible sections, KaTeX Inline & Block Math, lazy-loaded Mermaid diagrams, Image/PDF/File/Audio attachment blocks + `MediaRecorder` voice capture, live Outline & Word Count right-sidebar panel, and Markdown export/import round-tripping in `plugin-export`.
  - Android WebView support in `LockedWebView.kt` + `AndroidManifest.xml` (`onShowFileChooser` + same-origin `RECORD_AUDIO` / `onPermissionRequest`), customizable 2x2+ widgets + transparent icon-only 1x1 Single Quick Action widget (`WidgetConfigActivity`, `WidgetCustomization`, per-widget layout/theme/actions), and warm/cold shortcut routing (`ShortcutActions`).
- **Workspace Locks & Pure Win32 Windows Desktop Companion (Complete)**:
  - Server-side per-workspace Argon2id password locks (`backend/migrations/006_workspace_locks.sql`, `backend/src/routes/workspaces.rs`), HTTP `423 Locked` enforcement & child hiding across `/items*`, `/attachments*`, and `/public/items/*`, session-scoped `X-Client-Mode: desktop` bearer token handoff, owner account login password recovery fallback on `PUT`/`DELETE .../lock` and `POST .../unlock` (`recovery: true`), and `?platform=windows` OTA routing in `backend/src/routes/updates.rs`.
  - Web UI workspace lock management (`OrganizeModal.tsx`), unlock/recovery & relock flow (`FolderView.tsx`), and locked workspace badges / Relock All bar (`Shell.tsx`).
  - Ultra-minimal Pure Win32 + WinHTTP Windows desktop companion (`desktop/`): owner-drawn Grounded Warmth UI (`theme.rs`: `#1D211F`/`#242926`/`#2D3330`/`#84AC97`, dark scrollbars & rounded inputs/dialogs), always-on-top ARGB **Single Stacked Edge Bubble** (`bubble_win.rs`), dual `[View | Edit]` **Sandboxed GDI Markdown Sticky Pads** (`markdown.rs` + `md_view.rs` + `sticky_win.rs`: headings, inline code pills, passive read-only code blocks, clickable checkboxes, `<script>`/HTML/BiDi neutralization, strict `https://`/loopback URL sanitization in `open_url_in_browser`, plus immediate memory wipe on lock/relock), system tray & balloon notifications, customizable floating Desktop Widget, per-workspace `Daily Notes / YYYY-MM` auto-grouping, DPAPI credential vault, synced `HKCU\...\Run` boot autostart, per-user Inno Setup installer, and SHA-256 verified Windows OTA (`desktop-v*`).
- **Android UI Cohesion & Floating Note Bubbles (`android/` + `web/`)**:
  - Unified Grounded Warmth theming (`SetupScreen.kt` dark `#191D1B` inputs, sage `#84AC97` switches/cards; `LockedWebView.kt` rounded `#242926` error states).
  - Persistent minimize-ready floating bubbles (`floatingBubblesEnabled = true` default, foreground-safe `BubbleOverlayService.kt` startup in `MainActivity.onResume`, in-app bubble deduplication while overlay runs, bottom-center drag-to-close drop zones without bubble close `×` buttons, draggable/resizable cards persisting width/height/left-right dock edge in Tink-encrypted `SecureVault.kt`, debounced ~1.5s auto-save + inline editable title, safe formatted Markdown `[View | Edit]` preview, `★ Sticky` pin toggle, closable tabs + `Open` note picker + global `Tasks` tab, pinned-TLS `BubbleApiClient.kt` + Tink AEAD `BubbleOfflineQueue.kt`, and biometric lock shield).
  - Wired `NoteCraftAndroid.syncBubbleContext`, `NoteCraftAndroid.popOutBubble`, and `window.notecraftOpenItem` in `web/src/core/Shell.tsx` + `androidBridge.ts` (plus the Web sidebar `[Folders | Tags | Tasks]` global task view in `tasks.ts`) alongside CryptoObject-bound AES-256-GCM biometric authentication (`SecurityGuard.kt`, keeping open CodeQL alerts at `0`) and clean Web production dependencies (`0` `npm audit --omit=dev` vulnerabilities).
- **Windows Bubble Productivity, Single Stack & Search (`desktop-v0.2.3`–`desktop-v0.2.4`)**:
  - Replaced separate side circles (`+`, `N`, and per-note list) with **one single stacked edge bubble** (`bubble_win.rs`) showing only active/compacted unlocked notes (`select_opened_bubble_item_ids` in `sync.rs`), with peeking stacked layers and count badge (`2`–`8`), hiding automatically when zero notes remain active; fixed `WM_LBUTTONUP` / `ReleaseCapture()` ordering so drag-to-move/snap/close never opens the note; clicking the bubble always toggles the `BubbleNotesPanel` (`Notes | Tasks`, auto-focused Search matching titles, folders, and body `search_text`, inline note snippets, `[Open]`/`[Show]` + `[×]` actions so compacted bubble notes open directly into Sticky Pads, `+ Sticky`, `WS` switcher, `★`/`☆` sticky pin toggle, and `Close All`).
  - Added `Browse` button inside every Sticky Window (`sticky_win.rs`) alongside `★`/`☆`, `100%`/`85%`/`70%` opacity, and compact chrome mode; updated Desktop Widget (`widget_win.rs`) `"Browse Notes & Stickies"` & `"Search Notes & Tasks"` actions to open & focus `BubbleNotesPanel` directly in desktop mode; kept configurable Win32 global hotkeys (`Ctrl+Shift+N` new sticky, `Ctrl+Shift+B` toggle Bubble Notes Panel, `Ctrl+Shift+L` lock all workspaces).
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
