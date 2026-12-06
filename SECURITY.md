# Security policy

## Supported versions

Security fixes go into the latest release only. Lumen does not update itself, so update by installing the newest release from [GitHub Releases](https://github.com/Mythiosss/Lumen/releases).

| Version | Supported |
|---|---|
| Latest release | Yes |
| Older releases | No |

## Reporting a vulnerability

Please don't put details of a vulnerability in a public issue, pull request, discussion or commit.

Report it privately through GitHub: open the repository's [Security tab](https://github.com/Mythiosss/Lumen/security) and choose **Report a vulnerability**, or go straight to the [private report form](https://github.com/Mythiosss/Lumen/security/advisories/new). You must be signed in to a GitHub account. Only you and the repository maintainer can see the report, and the conversation about the fix stays private until an advisory is published.

If you can't use GitHub's private reporting, open a [GitHub issue](https://github.com/Mythiosss/Lumen/issues/new) titled "Security contact request", with no details of the problem, and the maintainer will reply with another private way to send it.

Include the Lumen version, your operating system, the steps to reproduce, and what an attacker could do. Never send real API keys, tokens or private conversations; use test keys.

Lumen is maintained independently, so there is no guaranteed response time and no bug bounty. Please give the maintainer a reasonable time to release a fix before you publish details, and coordinate the publication date with them. Fixes are released as a new version.

## Scope

In scope: anything that exposes API keys or secret headers, sends a credential to a destination it wasn't saved for, leaks conversation content off the machine, gets past the confirmation window for destructive actions, lets a model reply or a workspace file run code or read files Lumen shouldn't, or gets around the Content Security Policy.

Out of scope: the AI providers' own services, a computer that is already compromised, and SmartScreen or Gatekeeper warnings caused by the installers not being code-signed (documented in [docs/platforms.md](docs/platforms.md)).

## How Lumen protects data

[docs/security.md](docs/security.md) describes the threat model, the mitigations and their known limits. No independent third-party security audit has been done.
