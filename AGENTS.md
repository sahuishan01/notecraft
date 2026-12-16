# NoteCraft — Execution & Architecture Guardrails

## The 5 Non-Negotiable Rules
1. **NO CROSS-PLUGIN IMPORTS**: A file in `web/src/plugins/<A>/` may NEVER import anything from `web/src/plugins/<B>/` (or from `web/src/core/`). Plugins may ONLY import from `../../sdk` (or `@notecraft/sdk`) and external npm packages.
2. **ONE PHASE AT A TIME**: Do not advance until all gate checks for the current phase exit `0`.
3. **FROZEN SDK & BASE SCHEMA**: `web/src/sdk/types.ts` and `backend/migrations/001_init.sql` are frozen. Core platform capabilities use additive migrations (`002_auth.sql` through `005_attachments.sql`); plugin features belong in `web/src/plugins/<plugin-name>/`.
4. **UNIFORM ITEM STORAGE**: Plugins do NOT create new SQL tables. Store structured records via `host.items.*` and plugin config/cache via `host.kv.*`. Binary files use the platform attachment endpoints (`/api/v1/attachments*`), which account against `users.used_bytes`.
5. **STRICT TYPES & ZERO WARNINGS**:
   - Backend: `export PATH="$HOME/.cargo/bin:$PATH" && cd backend && cargo clippy -- -D warnings && cargo test`
   - Frontend: `cd web && npm run typecheck && npm test -- --run && npm run build`
   - Android: `cd android && JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true" ./gradlew --no-daemon --dependency-verification strict testReleaseUnitTest lintRelease assembleDebug`

## Runtime, Ports & Containers
- Host backend binds exclusively to `127.0.0.1:8150` (override via `BIND_ADDR`) behind native Caddy HTTPS termination.
- SQLite database defaults to `sqlite://./data/notecraft.db?mode=rwc` (`DATABASE_URL`); binary attachments default to `./data/attachments` (`ATTACHMENTS_DIR`). Inside `Containerfile` / `compose.yaml`, set `DATABASE_URL=sqlite:///data/notecraft.db?mode=rwc` and `ATTACHMENTS_DIR=/data/attachments` so uploads persist on the `/data` volume.
- Static frontend bundle serves from `../web/dist` (`STATIC_DIR`).
- Set `COOKIE_SECURE=true` in HTTPS production environments (`notecraft.service` / TLS deployments).

## Toolchain & Gotchas
- **Node.js v20 compatibility**: Host builds run Node `v20.x`; keep `mermaid` on `^11.x` (`12.x` requires Node `>=22.12`) and load Mermaid dynamically via `import('mermaid')`.
- **KaTeX in Vitest/jsdom**: Keep `import 'katex/dist/katex.min.css'` in `web/src/main.tsx` (not component files) and render KaTeX with `output: 'html'` so `jsdom@26` does not crash in `getComputedStyle` on `<math>` elements.
- **Android Gradle**: Dual-stack hosts require `JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true"`. Whenever Android dependencies change, regenerate `android/gradle/verification-metadata.xml` (`./gradlew --write-verification-metadata sha256 help --no-daemon`) because CI runs `--dependency-verification strict`.
- **Secrets**: Never store signing keystores, passwords, API tokens, or `.db` files in git; GitHub Release signing uses environment secrets (`ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`) in the protected `release` environment only.
