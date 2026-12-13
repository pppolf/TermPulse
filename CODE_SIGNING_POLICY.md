# Code Signing Policy

This document defines the code signing policy and privacy statement for **TermPulse** (`pppolf/TermPulse`).

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## 1. Scope

Code signing applies exclusively to official Windows release binaries of **TermPulse** built from versioned release tags (`v*`) in the public repository `https://github.com/pppolf/TermPulse`:

- Main desktop executable (`termpulse.exe`)
- Windows NSIS installer (`TermPulse_*_x64-setup.exe`)
- Windows MSI installer (`TermPulse_*_x64_en-US.msi`)

Pull request builds, branch builds, fork builds, and local developer builds are **never** code-signed.

## 2. Build & Release Provenance

- **Automated CI Only**: Official Windows binaries are built exclusively on ephemeral GitHub-hosted runners via [`.github/workflows/release-desktop.yml`](.github/workflows/release-desktop.yml). No maintainer ever submits locally compiled artifacts for signing.
- **Public Source Traceability**: Every signed artifact maps directly to an immutable, annotated Git tag (`vX.Y.Z`) on the `main` branch of `https://github.com/pppolf/TermPulse`.
- **Update Integrity**: In addition to Windows Authenticode signatures, desktop updater packages are signed offline with Minisign (public key ID `CA902DB7B4B54102`) and verified with `requireSignedVersion: true` and `allowDowngrades: false` before installation.

## 3. Team Roles & Access Control

| Role | Members | Responsibilities |
| --- | --- | --- |
| **Committers & Authors** | [@pppolf](https://github.com/pppolf) | Develop, test, and maintain source code in the public repository. |
| **Reviewers** | [@pppolf](https://github.com/pppolf) | Audit changes, dependencies, and CI/CD workflow modifications before release. |
| **Approvers** | [@pppolf](https://github.com/pppolf) | Authorize official tagged release signing requests in SignPath. |

- **MFA Enforcement**: Multi-factor authentication (2FA/MFA) is strictly enforced on all maintainer GitHub and SignPath accounts.
- **HSM Key Custody**: Authenticode private signing keys remain exclusively within SignPath's Hardware Security Module (HSM). No project maintainer has direct access to private signing keys.

## 4. Privacy Policy

**This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.**

Specifically:

- **Zero Telemetry & No Tracking**: TermPulse collects no analytics, crash reports, usage metrics, or personal data, and operates no backend account server.
- **User-Initiated Connections Only**:
  - **SSH / SFTP / Port Forwarding / Server Monitor**: Connects exclusively to servers explicitly configured by the user. Server metrics collected in the sidebar stay strictly on the user's local device.
  - **Optional AI Command Drafts**: Disabled by default. Only sends the user's explicit prompt plus remote OS/CWD hints to an OpenAI-compatible endpoint manually configured by the user; terminal history and credentials are never sent.
  - **Update Checks**: Checks static release manifests from `https://yanghyy.com/termpulse/releases/` and GitHub Releases to notify users of new versions.

## 5. Contact & Security Reporting

For security vulnerabilities or signing concerns, please refer to [SECURITY.md](SECURITY.md) or submit a private report via [GitHub Security Advisories](https://github.com/pppolf/TermPulse/security/advisories/new).
