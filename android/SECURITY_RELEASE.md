# Offline Keystore Generation & GitHub Secrets Setup

1. Generate a 4096-bit PKCS12 signing keystore offline (keep an encrypted backup):
   ```bash
   keytool -genkeypair -v \
     -keystore notecraft-release.p12 \
     -storetype PKCS12 \
     -keyalg RSA -keysize 4096 \
     -validity 10000 \
     -alias notecraft-release
   ```

2. Create a GitHub Environment named **`release`** with **Required Reviewers** enabled and deployment branch/tag policy restricted to `android-v*`.

3. Upload secrets strictly to the `release` environment (never commit keystore files):
   ```bash
   base64 -w0 notecraft-release.p12 | gh secret set ANDROID_KEYSTORE_B64 --env release
   gh secret set ANDROID_KEYSTORE_PASSWORD --env release
   gh secret set ANDROID_KEY_ALIAS --env release --body "notecraft-release"
   gh secret set ANDROID_KEY_PASSWORD --env release
   ```

4. Trigger a signed release:
   ```bash
   git tag android-v0.1.0 && git push origin android-v0.1.0
   ```
