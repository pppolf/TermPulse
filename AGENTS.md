# TermPulse Agent Guidelines

## Release & Bilingual Changelog Policy

Whenever preparing or publishing a new TermPulse release (`vX.Y.Z`), strictly follow these rules:

1. **Always Maintain Bilingual Changelogs**
   - Update **both** `CHANGELOG.md` (English) and `CHANGELOG_zh.md` (Simplified Chinese) with identical `## [X.Y.Z] - YYYY-MM-DD` version headings.
   - Keep entries focused strictly on **what changed in this version** (features, improvements, bug fixes). Do not add generic installation guides or repetitive boilerplate to release notes.

2. **Bilingual Release Notes Pipeline**
   - `.github/workflows/release-desktop.yml` runs `node scripts/extract-release-notes.mjs --github-output body` to extract the matching version from `CHANGELOG_zh.md` and `CHANGELOG.md` and combine them as `## 简体中文` + `---` + `## English` for GitHub Releases and `latest.json`.
   - `UpdateModal.vue` uses `resolveLocalizedReleaseNotes()` (`src/utils/markdown.ts`) so `zh-CN` clients display only the Chinese notes and `en` clients display only the English notes.
   - Always run `node scripts/extract-release-notes.mjs` before tagging to confirm both Chinese and English sections extract cleanly for the target version.

3. **Version Bump Checklist**
   Update the version string consistently across all files:
   - `package.json`
   - `Cargo.toml`
   - `Cargo.lock` (sync via `cargo check --workspace`)
   - `src-tauri/tauri.conf.json`
   - `site/app.js`
   - `site/index.html`
   - `CHANGELOG.md` & `CHANGELOG_zh.md`

4. **Pre-Release Verification & Publishing**
   - Run full checks before committing the release:
     - `cargo test -p ssh-core --lib`
     - `cargo check --workspace`
     - `pnpm test`
     - `pnpm build`
     - `node scripts/extract-release-notes.mjs`
   - Commit the version bump as `chore(release): release TermPulse vX.Y.Z`.
   - Create an annotated tag `git tag -a vX.Y.Z -m "TermPulse vX.Y.Z"` and push `origin main vX.Y.Z` to trigger `.github/workflows/release-desktop.yml` and `.github/workflows/deploy-site.yml`.
