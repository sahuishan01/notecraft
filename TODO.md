# NoteCraft Feature Roadmap & TODOs

Plugin-first workspace combining the best of **Obsidian**, **AFFiNE**, and **Notion**, while preserving NoteCraft's core rules (`AGENTS.md`: no cross-plugin imports, frozen SDK/base schema, uniform item storage, strict typecheck/clippy gates).

---

## Already Implemented (Baseline)

- [x] `plugin-notes`: Rich block notes (TipTap StarterKit, nested task checklists, `[[wikilink]]` parsing)
- [x] `plugin-whiteboard`: Infinite Excalidraw whiteboard (`board` items)
- [x] `plugin-database`: Databases with Table & Kanban views (`text`, `number`, `select`, `date`, `checkbox`)
- [x] `plugin-backlinks`: Incoming backlinks sidebar panel
- [x] `plugin-daily-notes`: Daily notes creator & navigation
- [x] `plugin-search`: SQLite FTS5 full-text search + Command Palette (`Ctrl+K`)
- [x] `plugin-export`: Markdown & ZIP workspace export / Markdown import
- [x] Platform: Multi-user auth, admin quota management (500 MB default), user/public read-only sharing, Web/PWA + hardened Android WebView shell

---

## Phase 1: Editor & Rich Blocks (`plugin-notes` + Platform Attachments)

- [x] Platform Attachment Service (`/api/v1/attachments` + quota accounting + isolated public-share attachment routing + safe headers & Range requests)
- [x] Slash Commands (`/`) interactive floating menu with keyboard & touch navigation + fuzzy filter
- [x] Callout blocks (`note`, `tip`, `warning`, `danger` variants supporting rich nested content)
- [x] Toggle / Collapsible sections (editable rich summary + collapsible nested blocks; interactive even in read-only share view)
- [x] LaTeX Math via bundled KaTeX (both Inline Math `$...$` and display Math Block `$$...$$`, offline-safe)
- [x] Mermaid Diagrams block (`mermaid` lazy-loaded, `securityLevel: 'strict'`, Preview/Code/Split modes, theme-synced)
- [x] Image, PDF & File attachment blocks (toolbar pick, paste image, drag-and-drop upload, size/caption controls, inline PDF preview)
- [x] Audio Recorder & Player block (in-note voice recording via MediaRecorder + fallback upload + playback)
- [x] Outline / Table of Contents right sidebar panel (live `H1`–`H6` tree + click-to-scroll + word/character count)
- [x] Markdown export/import support in `plugin-export` for callouts, toggles, math, Mermaid, images, files, and audio
- [x] Android WebView `WebChromeClient` hooks (`onShowFileChooser` & `onPermissionRequest` for microphone/upload)

---

## Phase 2: Knowledge Graph, Navigation & Properties

- [x] Workspaces, Infinite Folder Nesting & Auto-Grouped Daily Notes (`workspace` + nested `folder` hierarchy, cycle guard & safe child promotion on delete, auto-grouping Daily Notes into `Daily Notes / YYYY-MM`, bottom-right Quick Action FAB replacement for sidebar create grid)
- [x] Tags View & `#tag` parser (inline `#nested/tag` extraction, sidebar `[Folders | Tags]` tree, manual tagging modal & `#tag` search)
- [x] Server-Verified Workspace Locks & Windows Desktop Companion (per-workspace Argon2id passwords with owner account password recovery fallback, HTTP `423 Locked` enforcement, Pure Win32 tray + widgets + always-on-top sticky pads + Inno Setup boot autostart + `?platform=windows` OTA)
- [ ] Interactive Graph View (force-directed note/board/database connection map with filters & zoom)
- [ ] Outgoing Links panel (linked items + unlinked mention suggestions in active note)
- [ ] Hover Page Preview / Center Peek (`Shift+Click` / hover preview on `[[wikilink]]` without leaving context)
- [ ] Typed Page Properties panel (frontmatter-style `text`, `number`, `date`, `select`, `tags`, `url`, `checkbox` fields)
- [ ] Bookmarks / Favorites & Saved Split Layouts (pin notes/searches, save/restore split pane & drawer layouts)
- [ ] Note Composer & Quick Switcher (merge notes, extract selection to new note, `Ctrl+O` fast file switcher, Random Note)
- [ ] Multi-Column Layouts & Synced / Transcluded Blocks (`[[note#heading]]` live embeds & side-by-side Split View)
- [ ] Note Version History / File Recovery (automatic snapshot checkpoints & diff/rollback)

---

## Phase 3: Advanced Databases, Views & Scheduling

- [ ] Additional Database Views: Calendar, Timeline (Gantt), List, Gallery, and Feed views
- [ ] Database Relations & Rollups (link databases two-way and aggregate completion/sums across relations)
- [ ] Database Formulas & Interactive Charts (computed columns + clickable Bar, Line, Donut visualizations)
- [ ] Recurring Database Templates (daily, weekly, monthly auto-created entries)
- [ ] Forms with Conditional Logic (shareable intake forms writing directly into a database)
- [ ] Global Tasks Aggregator & Calendar/Periodic Notes (unified "My Tasks" across notes/databases + Weekly/Monthly/Yearly notes)
- [ ] Buttons & Database Automations (one-click actions, property triggers, outbound Webhooks)
- [ ] Inline Block Comments & Sprints / Wiki Page Verification workflows

---

## Phase 4: Capture, Presentations, AI & Ecosystem

- [ ] Presentation / Slides Mode (turn `---`-delimited notes or Whiteboard Frames into live slide decks)
- [ ] Edgeless Mind Map & Bidirectional Whiteboard-to-Note Links (`Excalidraw` frames linked to notes)
- [ ] Reusable Templates Plugin (`{{date}}`, `{{time}}`, `{{title}}`, interactive variable prompts, Unique/Zettelkasten note IDs)
- [ ] Web Clipper Browser Extension & In-App Web Viewer / Read-it-Later
- [ ] Offline-First Sync Cache & Conflict Resolution (IndexedDB cache + background delta sync; Git/WebDAV/S3 backup adapters)
- [ ] Model Context Protocol (MCP) Server & Workspace REST API (scoped revocable tokens for external AI agents)
- [ ] Semantic Search & Local/BYOK AI Copilot (embeddings index, OCR for images/PDFs, chat/summarize with Ollama/OpenAI/Anthropic)
- [ ] Spaced Repetition Flashcards (`#card` active recall reviews) & Academic Citation Importer (BibTeX / Zotero)
