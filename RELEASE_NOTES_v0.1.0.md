# Lumen v0.1.0 — Initial Public Release

Lumen is a Windows desktop chat app for the AI accounts you already have. Connect your own API keys or a local server,
keep several accounts of the same service apart, and pick the account and model for each chat from one menu.

Lumen does not include AI credits. You use your own provider keys, and usage is billed by your provider.

## Download

| File | For |
|---|---|
| `Lumen_0.1.0_x64-setup.exe` | **Recommended.** Installs for your user, no administrator rights needed. |
| `Lumen_0.1.0_x64_en-US.msi` | Installs for all users; needs administrator rights. |
| `SHA256SUMS.txt` | SHA-256 checksums of both installers. |

Check a download in PowerShell with `Get-FileHash .\Lumen_0.1.0_x64-setup.exe -Algorithm SHA256` and compare it with `SHA256SUMS.txt`.

The installers are **not code-signed**. Windows SmartScreen may show "Windows protected your PC". Choose **More info → Run anyway**
only for a file from this page whose checksum matches.

## What's in 0.1.0

- 17 provider presets: OpenAI (Chat Completions and Responses), Anthropic, Google Gemini, Mistral AI, xAI, Cerebras, OpenRouter,
  DeepSeek, Groq, Together AI, Fireworks AI, SiliconFlow, Ollama, LM Studio, vLLM and a custom endpoint.
- Several named accounts per service, such as OpenAI: Personal, Competition, Work. Each has its own key, address and models.
- A model menu grouped by service and account, with search, recent picks and keyboard control. The button names the account a chat uses.
- Model facts (context size, tools, image input, structured output, streaming), each with its source. Unknown facts say "Not known".
- API keys in Windows Credential Manager, bound to the address they were saved for and never sent to the interface.
- Destructive actions confirmed in a separate window the chat page cannot answer.
- Streaming chat with Markdown, code copy, retry, search, export, backup and restore.

Full list: [CHANGELOG.md](https://github.com/Mythiosss/Lumen/blob/v0.1.0/CHANGELOG.md).

## Getting started

1. Install and open Lumen. Settings opens on **Connections**.
2. **Add service**, pick a provider, name the account and paste your API key.
3. **Test connection**, then **Save**. In **Settings → Models**, **Find available models** loads the account's models.
4. Pick the account and model in the composer's model menu and start chatting.

## Known limitations

- Tested on Windows 11 x64 only. macOS and Linux are untested.
- Installing and uninstalling the MSI and NSIS installers on a clean Windows machine has not been manually tested yet.
- Automated tests use local mock servers; no live provider calls were made in automated testing.
- The manual acceptance checklist in `docs/verification.md`, including restoring a backup through the real file picker, is not yet done.
- No independent security audit has been done. The protections come from the project's own design and automated tests.
- No automatic updates.

## Feedback

Report bugs at https://github.com/Mythiosss/Lumen/issues.
