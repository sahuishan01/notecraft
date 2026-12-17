# NoteCraft — Execution & Architecture Guardrails

## The 6 Non-Negotiable Rules
1. **NO CROSS-PLUGIN IMPORTS**: A file in `web/src/plugins/<A>/` may NEVER import anything from `web/src/plugins/<B>/` (or from `web/src/core/`). Plugins may ONLY import from `../../sdk` (or `@notecraft/sdk`) and external npm packages.
2. **ONE PHASE AT A TIME**: Do not advance until all gate checks for the current phase exit `0`.
3. **FROZEN SDK & BASE SCHEMA**: `web/src/sdk/types.ts` and `backend/migrations/001_init.sql` are frozen. Core platform capabilities use additive migrations (`002_auth.sql` through `005_attachments.sql`); plugin features belong in `web/src/plugins/<plugin-name>/`.
4. **UNIFORM ITEM STORAGE**: Plugins do NOT create new SQL tables. Store structured records via `host.items.*` and plugin config/cache via `host.kv.*`. Binary files use the platform attachment endpoints (`/api/v1/attachments*`), which account against `users.used_bytes`.
5. **STRICT TYPES & ZERO WARNINGS**:
   - Backend: `export PATH="$HOME/.cargo/bin:$PATH" && cd backend && cargo clippy -- -D warnings && cargo test`
   - Frontend: `cd web && npm run typecheck && npm test -- --run && npm run build`
   - Android: `cd android && JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true" ./gradlew --no-daemon --dependency-verification strict testReleaseUnitTest lintRelease assembleDebug`
6. **AUTO-RELEASE ANDROID AFTER CODE CHANGES**: Whenever you complete and push code changes (any edits under `android/`, `web/`, or `backend/` — skip only for strictly docs-only `*.md` edits to prevent release loops, or when the user explicitly opts out), automatically cut, monitor, and verify a new signed `android-v<X.Y.Z>` GitHub Release using the workflow below.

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

## Automatic Android Release Workflow
Follow this sequence automatically after code changes (`android/`, `web/`, or `backend/`) pass all Rule 5 checks:

1. **Determine the next version tag**: Check the latest tag with `git tag -l 'android-v*' --sort=-v:refname | head -n 1` and bump the patch version (`android-v0.3.1` -> `android-v0.3.2`, or minor for major milestones).
2. **Run all local verification gates**: Including Rule 5 Android checks (`testReleaseUnitTest lintRelease assembleDebug` with `--dependency-verification strict`) before creating any release tag, so CI `precheck` does not fail.
3. **Commit, push `main`, and push the annotated tag**:
   ```bash
   git push origin main
   git tag -a android-v<X.Y.Z> -m "Release summary"
   git push origin android-v<X.Y.Z>
   ```
   Pushing `android-v*` triggers `.github/workflows/android-release.yml` on `[self-hosted, linux, x64, heaven]`.
4. **Watch CI until `success`**:
   ```bash
   gh run list --repo sahuishan01/notecraft --limit 4
   gh run watch <run-id> --repo sahuishan01/notecraft --exit-status
   ```
5. **Verify GitHub Release assets & live OTA endpoint**:
   ```bash
   gh release view android-v<X.Y.Z> --repo sahuishan01/notecraft
   curl -fsS 'https://notes.algosculptor.com/api/v1/app/update?version_code=1'
   curl -fsSI 'https://notes.algosculptor.com/api/v1/app/update/download' | head -n 10
   ```
   Confirm `.apk`, `.aab`, and `SHA256SUMS.txt` are attached. If the OTA endpoint still returns a cached previous release, wait up to 5 minutes or restart `notecraft.service` to clear the cache, then re-verify. Update [HANDOFF.md](HANDOFF.md) with the new release tag and `VersionCode` (docs-only `*.md` edits do not trigger another release). See [docs/ANDROID.md](docs/ANDROID.md) for full CI/CD details.
