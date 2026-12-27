# UULink repository guidelines

## Release discipline
- Follow semantic versioning: MAJOR for incompatible public protocol/API changes, MINOR for backward-compatible features, PATCH for security fixes, bug fixes, performance and UX improvements preserving compatibility.
- Never increment a version for every commit or build. Batch related changes into a release. Synchronize the server Cargo.toml, client Cargo.toml, client/tauri.conf.json, web-ui/package.json and android-controller/app/build.gradle only when preparing a version.
- Run `node scripts/check-version.mjs` before packaging; tags must match source versions. Use topic branches and pull requests; keep main releasable and require applicable CI checks. Do not publish or merge without authorization.
- Follow docs/commercial-readiness.md. Security-sensitive features must fail closed, respect visible local authorization and explicit opt-in, least privilege, revocable sessions, signed updates and audited actions.
- Never commit credentials, keys, tokens or customer data. Never claim production readiness or performance without verification.
