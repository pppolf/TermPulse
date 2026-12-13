# Security Policy

## Supported Versions

Security fixes are released for the latest stable minor release line of **TermPulse**:

| Version | Supported |
| --- | --- |
| `1.3.x` | Yes |
| `< 1.3.0` | Please upgrade to the latest release |

## Reporting a Vulnerability

Please **do not** disclose security vulnerabilities in public GitHub Issues.

Instead, report vulnerabilities privately via [GitHub Security Advisories](https://github.com/pppolf/TermPulse/security/advisories/new).

Please include:
- Affected TermPulse version and operating system (Windows / macOS / Linux / Android)
- Steps to reproduce or a minimal proof of concept
- Potential security impact

We aim to acknowledge reports within 48 hours and coordinate a fix and release promptly.

## Security Architecture & Guarantees

- **Zero Plaintext Secrets**: Passwords, SSH private keys, passphrases, and optional AI API keys are stored exclusively in native OS secure storage (Windows Credential Manager, macOS Keychain, Linux Secret Service) or a local `vault.enc` encrypted with Argon2id + AES-256-GCM (v2 envelopes bind all metadata via AAD).
- **Strict Host Key Verification (TOFU)**: Unknown or changed SSH host key fingerprints require explicit user confirmation before authentication proceeds.
- **Hardened SFTP Transfers**: Remote filenames are validated against path traversal, separators, drive prefixes, reserved device names, and local symlinks across both backend and frontend layers.
- **Verified Updates**: Desktop auto-updates require valid Minisign signatures (`CA902DB7B4B54102`) with `requireSignedVersion: true` and `allowDowngrades: false`. Android APK updates verify SHA-256 checksums and signing certificate lineage before invoking the system installer.
- **Strict WebView Isolation**: No shell or arbitrary HTTP Tauri plugins are enabled; desktop/Android WebViews enforce a tight CSP with no external `connect-src` origins.

## Code Signing & Privacy Policy

See [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md) for our official Windows code signing policy, build provenance guarantees, and zero-telemetry privacy statement.
