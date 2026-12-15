# NoteCraft — Execution & Architecture Guardrails

## The 5 Non-Negotiable Rules
1. **NO CROSS-PLUGIN IMPORTS**: A file in `web/src/plugins/<A>/` may NEVER import anything from `web/src/plugins/<B>/`. Plugins may ONLY import from `../../sdk` (or `@notecraft/sdk`) and external npm packages.
2. **ONE PHASE AT A TIME**: Do not advance until all gate checks for the current phase exit `0`.
3. **FROZEN SDK & SCHEMA**: `web/src/sdk/types.ts` and `backend/migrations/001_init.sql` are frozen. All new features belong in `web/src/plugins/<plugin-name>/`.
4. **UNIFORM ITEM STORAGE**: Plugins do NOT create new SQL tables. Store records via `host.items.*` and plugin config/cache via `host.kv.*`.
5. **STRICT TYPES & ZERO WARNINGS**:
   - Backend: `cd backend && cargo clippy -- -D warnings && cargo test`
   - Frontend: `cd web && npm run typecheck && npm test -- --run && npm run build`

## Runtime & Ports
- Backend binds exclusively to `127.0.0.1:8150` (override via `BIND_ADDR`).
- SQLite database defaults to `sqlite://./data/notecraft.db?mode=rwc` (override via `DATABASE_URL`).
- Static frontend bundle served from `../web/dist` (override via `STATIC_DIR`).
