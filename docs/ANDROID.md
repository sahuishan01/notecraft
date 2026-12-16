# NoteCraft Android Client & Secure CI/CD Guide

Documentation for developing, testing, signing, and releasing the NoteCraft Android wrapper (`com.notecraft.app`).

---

## 1. Security & Native Architecture

The Android app (`android/`) is a hardened Jetpack Compose + WebView container for your self-hosted NoteCraft instance:

- **Hardware-Backed TLS SPKI Pinning**: SetupScreen verifies `/api/v1/health`, inspects the server certificate's SPKI SHA-256 pin (`TlsPinVerifier`), stores configuration encrypted via Google Tink `EncryptedSharedPreferences`, and rejects mismatched pins cleanly (`Certificate Pin Mismatch`).
- **Same-Origin WebView Isolation**: Blocks non-matching origins in `shouldOverrideUrlLoading`, keeps `allowUniversalAccessFromFileURLs = false`, `mixedContentMode = MIXED_CONTENT_NEVER_ALLOW`, and `usesCleartextTraffic = false`.
- **Biometric / Device Lock**: Supports immediate/timed/lock-triggered re-authentication prompts (`AppLockPolicy`) and `FLAG_SECURE` screenshot blocking.
- **Widgets, Quick Settings Tile & Back Handling**: Quick-bar & new-note home screen widgets, Quick Settings tile (`QuickNoteTileService`), swipe gestures, interactive JavaScript bridge (`NoteCraftAndroid`, preserved across R8 via `proguard-rules.pro`), and overlay Back navigation from Settings.
- **Native File Picker & Voice Capture**:
  - `AndroidManifest.xml` declares `RECORD_AUDIO` alongside `USE_BIOMETRIC` and `REQUEST_INSTALL_PACKAGES`.
  - `LockedWebView.kt` implements `WebChromeClient.onShowFileChooser` (single and multi-file selection via `ClipData` / `FileChooserParams`) and same-origin `onPermissionRequest` (`RESOURCE_AUDIO_CAPTURE`) with runtime `RECORD_AUDIO` checks so image/PDF/file uploads and inline voice memos work inside the WebView.
- **Verified In-App OTA Updater**: Polls NoteCraft's `/api/v1/app/update`, downloads via pinned TLS (`/api/v1/app/update/download`) with a live progress dialog, verifies APK SHA-256 before handing off to Android's package installer.
- **Strict Build Guardrails**:
  - `build.gradle.kts` refuses unsigned `assembleRelease` / `bundleRelease` builds if signing config is absent.
  - Strict dependency verification (`gradle/verification-metadata.xml`) prevents supply-chain tampering.
  - Manifest hardening enforces `allowBackup="false"`, `isMinifyEnabled=true`, `isShrinkResources=true` in release builds.

---

## 2. Local Build & Verification Requirements

### Prerequisites
- **JDK**: OpenJDK 21
- **Android SDK**: `platforms;android-35`, `build-tools;34.0.0`, `platform-tools`
- **Gradle**: Wrapper `8.11.1` (AGP `8.7.3`, Kotlin `2.1.0`, `minSdk 26`, `targetSdk 35`)
- **Network JVM Flag**: On dual-stack hosts, pass `JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true"` so Gradle/SDK downloads do not stall on IPv6.

### Verification Commands
```bash
cd android
JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true" \
  ./gradlew --no-daemon --dependency-verification strict \
  testReleaseUnitTest lintRelease assembleDebug
```

### Updating Gradle Dependencies
Because `--dependency-verification strict` is enforced in CI and verification gates, whenever you add or bump a dependency in `android/gradle/libs.versions.toml` or `android/build.gradle.kts`, regenerate and commit `gradle/verification-metadata.xml`:
```bash
cd android
JAVA_TOOL_OPTIONS="-Djava.net.preferIPv4Stack=true" \
  ./gradlew --write-verification-metadata sha256 help --no-daemon
```
Review the diff in `gradle/verification-metadata.xml` carefully before committing.

---

## 3. GitHub CI/CD Workflows & Self-Hosted Runner

Two GitHub Actions workflows live in `.github/workflows/`:

1. **`android-security.yml`** (`Android Security & Verification` — triggers on `push` / `pull_request` to `main` touching `android/**` or `.github/workflows/android-*.yml`):
   - `secrets-scan`: Gitleaks scan on git history (`ubuntu-latest`).
   - `trivy-scan`: Trivy filesystem vulnerability scan (`HIGH,CRITICAL`, uploads SARIF, fails build on findings).
   - `android-verify-and-codeql`: Runs on `[self-hosted, linux, x64, heaven]` with CodeQL (`java-kotlin`) and `./gradlew --dependency-verification strict --no-daemon testDebugUnitTest lintDebug assembleDebug`.

2. **`android-release.yml`** (`Build & Sign Android Release` — triggers on tag push `android-v*` or `workflow_dispatch`):
   - `precheck`: Runs `testReleaseUnitTest lintRelease` with strict dependency verification before accessing signing secrets.
   - `build-and-sign` (`environment: release`):
     - Reads signing secrets strictly from environment secrets (never committed or logged):
       - `ANDROID_KEYSTORE_B64`
       - `ANDROID_KEYSTORE_PASSWORD`
       - `ANDROID_KEY_ALIAS`
       - `ANDROID_KEY_PASSWORD`
     - Materializes keystore + `keystore.properties` in an ephemeral `077` temp directory (`$RUNNER_RUNTIME_DIR` / `$RUNNER_TEMP`).
     - Builds release APK & AAB (`CI_VERSION` from tag suffix, `versionCode` from `GITHUB_RUN_NUMBER`).
     - Verifies APK signature (`apksigner verify`) and rejects APKs if `debuggable=true` or `allowBackup=true` (`aapt2 dump xmltree`).
     - Shreds (`shred -u`) ephemeral keystore files in an `if: always()` step.
     - Archives R8 mapping as a private workflow artifact (90-day retention).
     - Attests SLSA build provenance (`actions/attest-build-provenance`).
     - Creates the GitHub Release attaching `.apk`, `.aab`, and `SHA256SUMS.txt`.

### Runner Host Setup Notes
On this host, the self-hosted runner operates under `github-runner@notecraft.service` (`heaven` label, encrypted credentials managed outside the repo). Keep JDK 21 and Android SDK tools present on the runner. See [SECURITY_RELEASE.md](../android/SECURITY_RELEASE.md) for offline keystore generation instructions.

---

## 4. Releasing a New Android Version

1. Ensure `main` tests/lint pass and all changes are committed and pushed:
   ```bash
   git push origin main
   ```
2. Create and push the next semantic version tag matching `android-v*`:
   ```bash
   git tag -a android-v0.3.1 -m "Release description"
   git push origin android-v0.3.1
   ```
3. Monitor workflows until both complete with `success`:
   ```bash
   gh run list --repo sahuishan01/notecraft --limit 4
   gh run watch <run-id> --repo sahuishan01/notecraft --exit-status
   ```
4. Verify GitHub release assets, `SHA256SUMS.txt`, and live OTA endpoint:
   ```bash
   gh release view android-v0.3.1 --repo sahuishan01/notecraft
   curl -fsS 'https://notes.algosculptor.com/api/v1/app/update?version_code=1'
   curl -fsSI 'https://notes.algosculptor.com/api/v1/app/update/download' | head -n 10
   ```
   *(If server cache still holds the previous release for up to 5 minutes, either wait 5 minutes or update via Admin OTA config / service restart).*
