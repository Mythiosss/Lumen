# Lumen documentation

Start with the [project README](../README.md). To contribute, read [CONTRIBUTING.md](../CONTRIBUTING.md).

## Using Lumen

- [install.md](install.md): installing on Windows, checking the download, updating and uninstalling.
- [workspace.md](workspace.md): attachments, workspace folders, projects and chat folders.
- [experimental.md](experimental.md): the experimental Memory and Sub-agents features (off by default).
- [integrations.md](integrations.md): supported providers, their protocols, endpoints and capability fields.
- [platforms.md](platforms.md): platform status, installers and code signing.

## Security

- [security.md](security.md): threat model, mitigations and review notes.
- [SECURITY.md](../SECURITY.md): how to report a vulnerability.

## Architecture

- [decisions/0001-technology-stack.md](decisions/0001-technology-stack.md): the technology stack decision (ADR).
- [architecture/contract.md](architecture/contract.md): the commands and events between the UI and Rust.
- [architecture/database.md](architecture/database.md): the planned SQLite conversation store (not implemented).
- [architecture/workspace-plan.md](architecture/workspace-plan.md): the 2026-12-05 plan for connections, accounts and the model picker, with its stage reports and a status table (historical).
- [architecture/agent-runtime-feasibility.md](architecture/agent-runtime-feasibility.md): why a Claude subscription runtime is not built.

## Development

- [development/verification.md](development/verification.md): quality gates, how to run every check including the end-to-end tests, manual checks before a release, and benchmarks.
- [development/phase-reports.md](development/phase-reports.md): dated reports of how each development phase was built and checked (historical).

## Planning and releases

- [backlog.md](backlog.md): the single list of work that is not implemented: deferred, planned and under investigation.
- [CHANGELOG.md](../CHANGELOG.md): release history.
- [translations/README.md](translations/README.md): how to contribute a README translation, and which translations exist.
- [releases/v0.1.0.md](releases/v0.1.0.md): the v0.1.0 release notes. Later release notes are on [GitHub Releases](https://github.com/Mythiosss/Lumen/releases).

## Product, design and brand

- [BRAND.md](../BRAND.md): the Lintel symbol, wordmark and icon rules.
- [PRODUCT.md](../PRODUCT.md): what Lumen is and is not, its users, capabilities, limits and principles. Also read by the design tooling.
- [DESIGN.md](../DESIGN.md): the UI design system (colours, type, components), read by the design tooling.
