# Integration catalog

What Lumen supports, what it could support, and on what terms.
- **Status:** `supported` = a preset ships, its protocol is covered by mock tests (each Stage C preset also by its own routing test), and its endpoint, auth and model list were checked in official docs; `partial` = it works, with a documented gap; `researching` = facts still unconfirmed; `later` = a good fit, not built yet; `deferred` = possible, but costly or blocked; `no` = will not be built. A connection form alone never counts as support.
- **Base URLs and auth** come from each provider's documentation. The **Checked** section at the end lists what was confirmed in official docs on 2026-12-05, with URLs and confidence. Facts still marked **(verify)** were not confirmed there and must be checked before a preset ships.
- **Capabilities** mean what the protocol adapter can send. A specific model may support less, and Lumen shows only what the selected model *and* connection support (see `docs/architecture/workspace-plan.md`, Stage C).

## Direct model providers

| Service | Status | Protocol in Lumen | Base URL | Auth | Model list | Usage / billing data | Notes |
|---|---|---|---|---|---|---|---|
| OpenAI | supported | OpenAI Chat, OpenAI Responses | `https://api.openai.com/v1` | API key (Bearer) | `GET /models` | Usage and Costs APIs need an **admin** key; Lumen will not ask for one. Rate-limit headers on each response. | One service, two protocols (B1). |
| Anthropic API | supported | Anthropic Messages | `https://api.anthropic.com` | API key (`x-api-key`; the models-list page now also shows Bearer) | `GET /v1/models` (with `max_input_tokens` and `capabilities`) | Usage and Cost API needs an **admin** key. | API keys only. **Claude subscription sign-in is out of scope** (see `docs/architecture/agent-runtime-feasibility.md`). |
| Google Gemini | supported | Gemini | `https://generativelanguage.googleapis.com/v1beta` | API key (`x-goog-api-key`) | `GET /v1beta/models` (`inputTokenLimit`, `supportedGenerationMethods`) | None through the API key. | |
| Mistral AI | **supported (Stage C)** | OpenAI Chat | `https://api.mistral.ai/v1` | API key (Bearer) | `GET /v1/models` (`max_context_length`, `capabilities`) | None known | Lumen reads `max_context_length`. Sends `max_tokens` (documented); `max_completion_tokens` is not documented. Mistral's separate `/openai/v1` endpoint is a public preview and is not used. |
| xAI | **supported (Stage C)** | OpenAI Responses | `https://api.x.ai/v1` | API key (Bearer) | `GET /v1/models` (`context_length`) | `usage.cost_in_usd_ticks` per response (not shown) | xAI calls Chat Completions deprecated, so the preset uses Responses. Responses does not support `frequency_penalty`/`presence_penalty`; Lumen's Responses adapter never sends them. |
| DeepSeek | supported | OpenAI Chat | `https://api.deepseek.com` (the preset's `/v1` form also works) | API key (Bearer) | `GET /models` (`context_window`, `max_output_tokens`) | `GET /user/balance`: availability and balance per currency | Lumen reads `context_window`. `frequency_penalty`/`presence_penalty` "no longer supported"; `temperature` has no effect in thinking mode. Current ids: `deepseek-flash`, `deepseek-v4-pro`. |
| Cohere | later | OpenAI Chat via its compatibility API | `https://api.cohere.ai/compatibility/v1` | API key (Bearer) | Not in the compatibility API | None known | Works today as a Custom connection with model ids typed by hand. `reasoning_effort` accepts only `none` and `high`; `n`, `logit_bias`, `parallel_tool_calls` unsupported. A preset waits for a model list (native `GET /v1/models` is on another host and format). |
| Perplexity | researching | — | `https://api.perplexity.ai/orchestrator/v1` (Orchestrator, OpenAI format) | API key (Bearer) | Orchestrator list page not read; Agent API `GET /v1/models` is public | None known | Sonar Chat Completions support **ended 2026-09-27**; the Agent API (`POST /v1/agent`) is a different, search-first format. The Orchestrator is another multi-vendor gateway like OpenRouter. Build only if users ask for Perplexity search. |

## Inference platforms and gateways

| Service | Status | Protocol | Base URL | Auth | Model list | Usage / billing data | Notes |
|---|---|---|---|---|---|---|---|
| OpenRouter | supported | OpenAI Chat | `https://openrouter.ai/api/v1` | API key (Bearer) | `GET /models` | **`GET /api/v1/key`**: `limit`, `limit_remaining`, `usage`, daily/weekly/monthly usage (USD) | Unsupported parameters are ignored per model. |
| Groq | supported | OpenAI Chat | `https://api.groq.com/openai/v1` | API key (Bearer) | `GET /models` | `x-ratelimit-*` and `retry-after` headers | `logprobs`, `logit_bias`, `top_logprobs` return 400; `frequency_penalty`/`presence_penalty` "not yet supported by any of our models". Lumen sends them only when the user sets them. |
| Cerebras | **supported (Stage C)** | OpenAI Chat | `https://api.cerebras.ai/v1` | API key (Bearer) | `GET /v1/models` (no context field) | Not documented as headers | `max_tokens` is an alias of `max_completion_tokens`; `n` must be 1. Context stays unknown unless entered. |
| Together AI | supported | OpenAI Chat | `https://api.together.ai/v1` (preset changed in Stage D; accounts saved with `api.together.xyz` keep that address and key) | API key (Bearer) | `GET /v1/models` (response fields not documented) | None known | Model ids are namespaced. Nothing says `.xyz` is retired, so saved accounts are not moved: moving one would need the key entered again for the new address. |
| Fireworks AI | **partial** | OpenAI Chat | `https://api.fireworks.ai/inference/v1` | API key (Bearer) | Only account-scoped `GET /v1/accounts/{id}/models` (a different format); no OpenAI-style list documented | None known | Chat and streaming work; models are typed by hand (`accounts/fireworks/models/...`). The preset says so. |
| SiliconFlow | supported | OpenAI Chat | `https://api.siliconflow.com/v1` | API key | `GET /models` | Not re-checked | Not re-verified in Stage C. |
| NVIDIA NIM (hosted) | later | OpenAI Chat | `https://integrate.api.nvidia.com/v1` | API key | `GET /models` | None known | Works as a Custom connection. |
| Hugging Face Inference Providers | later | OpenAI Chat (chat only) | `https://router.huggingface.co/v1` | HF access token (Bearer) | `GET /v1/models` | None known | Another router; low added value next to OpenRouter. |

## Enterprise clouds

| Service | Status | What it needs | Notes |
|---|---|---|---|
| Azure OpenAI / Foundry | later (works as Custom) | v1 base `https://<resource>.openai.azure.com/openai/v1` (no `api-version` needed); `api-key` header; `model` = **deployment name** | Custom connection with Header auth `api-key` works with today's code. Not a preset yet: the base is per resource, `GET /openai/v1/models` was not confirmed (and may list base models, not deployments), and Entra ID sign-in is deferred. |
| AWS Bedrock | researching | Bedrock API key as Bearer; OpenAI-compatible base `https://bedrock-runtime.<region>.amazonaws.com/openai/v1` (Responses) or `bedrock-mantle.<region>.api.aws/v1` | AWS calls long-term API keys "for exploration only" and short-term keys last up to 12 hours, so a key-based preset would be fragile. `bedrock-runtime` has no `GET /models`. Proper support means SigV4 and AWS profiles. |
| Google Vertex AI | deferred | Google Cloud API key (testing) or Application Default Credentials (production), project, region | Gemini API keys already cover individual users. ADC/OAuth is its own project. |

## Local and self-hosted

| Service | Status | Base URL | Notes |
|---|---|---|---|
| Ollama | supported | `http://localhost:11434/v1` | Add a "server not running" health state (Stage F). |
| LM Studio | supported | `http://localhost:1234/v1` | Same. |
| vLLM | supported | `http://localhost:8000/v1` | Same. |
| llama.cpp server | candidate | `http://localhost:8080/v1` | OpenAI-compatible server built into llama.cpp. A one-line preset. |
| Any OpenAI-compatible, Anthropic-compatible or Gemini-compatible server | supported (Custom) | user-supplied | Manual model ids allowed. |

## Tools and external services

| Integration | Status | Notes |
|---|---|---|
| MCP servers (local stdio, remote Streamable HTTP) | candidate (Stage G) | Current spec revision 2026-07-28. Remote auth is OAuth 2.1 with PKCE, Protected Resource Metadata (RFC 9728) and `iss` validation (RFC 9207). Lumen runs no tools today, so this changes its security model and needs its own ADR. |
| Local files, terminal, Git | candidate (Stage H, as agent tools) | Built-in tools with per-call approval. |
| GitHub, Google Workspace, Slack, Discord | deferred | Through MCP servers first; no hard-coded integrations until the MCP layer is proven. |
| Claude subscription (Claude Code) | blocked | See `docs/architecture/agent-runtime-feasibility.md`. Not built without Anthropic's written authorization. |

## Will not be built

- Signing in with a consumer chat subscription (ChatGPT, Claude.ai, Gemini app) to get API access, or reusing browser cookies or session tokens.
- Pooling or automatically rotating accounts to get around rate limits or quotas.
- Unofficial "free API" relays that resell or proxy other services' consumer accounts.

## Checked (official docs, read 2026-12-05)

| Item | Result | Source | Confidence |
|---|---|---|---|
| Perplexity endpoints | Agent API `POST /v1/agent` (alias `/v1/responses`); Orchestrator `POST /orchestrator/v1/chat/completions`; Bearer auth. Sonar Chat Completions became the Agent API in July 2026. | https://docs.perplexity.ai/changelog, https://docs.perplexity.ai/docs/orchestrator/quickstart, https://docs.perplexity.ai/docs/agent-api/quickstart | High |
| Perplexity: is root `/chat/completions` still live; models list | Not stated in the docs read. `GET /v1/models` comes from a changelog summary. | same | Low / medium |
| Cohere compatibility base URL | `https://api.cohere.ai/compatibility/v1` for chat (one audio example uses `.com`). Streaming and tools supported. | https://docs.cohere.com/docs/compatibility-api, https://docs.cohere.com/reference/list-models | High |
| Mistral | `/v1/chat/completions` with stream and tools; `GET /v1/models`. OpenAI-compatibility wording and Bearer auth not seen. | https://docs.mistral.ai/api/endpoint/chat, https://docs.mistral.ai/api/endpoint/models | High / low |
| xAI | Base `https://api.x.ai/v1`, `POST /v1/responses`. Chat Completions and the models list not on the page read. | https://docs.grok.com/docs/api-reference (redirected from docs.x.ai) | High / low |
| DeepSeek | Base `https://api.deepseek.com`; `GET /user/balance` exists. | https://api-docs.deepseek.com/, https://api-docs.deepseek.com/api/get-user-balance | High |
| Cerebras | Base `https://api.cerebras.ai/v1`; `GET /v1/models`. | https://inference-docs.cerebras.ai/introduction, https://inference-docs.cerebras.ai/api-reference/models | High |
| Hugging Face router | `https://router.huggingface.co/v1`, `GET /v1/models` across providers. | https://huggingface.co/docs/inference-providers/index | High |
| MCP spec revision | 2026-07-28 (from the schema links on the "latest" page). | https://modelcontextprotocol.io/specification/latest | High |
| Stage C re-check: Mistral | Base `https://api.mistral.ai/v1`, `Authorization: Bearer`, `POST /v1/chat/completions` with `stream`, `tools`, `max_tokens`; `GET /v1/models` with `max_context_length` and `capabilities`. Error body shape not documented. | https://docs.mistral.ai/capabilities/completion/, https://docs.mistral.ai/api/endpoint/chat, https://docs.mistral.ai/api/endpoint/models | High (error shape: unknown) |
| Stage C re-check: xAI | Base `https://api.x.ai/v1`, Bearer. Responses is the primary API; Chat Completions "deprecated". `GET /v1/models` with `context_length`. Ids include `grok-4.7`. | https://docs.grok.com/docs/api-reference, https://docs.grok.com/developers/rest-api-reference/inference/models.md, https://docs.grok.com/developers/models.md | High |
| Stage C re-check: Cerebras | Base `https://api.cerebras.ai/v1`, Bearer, `chat.completion.chunk` streaming, tools, `GET /v1/models` (`id`, `owned_by` only). `[DONE]` and rate-limit header names not documented. | https://inference-docs.cerebras.ai/api-reference/chat-completions, https://inference-docs.cerebras.ai/api-reference/models | High |
| Stage C re-check: Groq, Together, Fireworks, OpenRouter, DeepSeek | As in the tables above. Fireworks' OpenAI-style model list not found; Together's docs use `api.together.ai`. | https://console.groq.com/docs/openai, https://docs.together.ai/docs/openai-api-compatibility, https://docs.fireworks.ai/api-reference/list-models, https://openrouter.ai/docs/api-reference/overview, https://api-docs.deepseek.com/api/list-models | High |
| Stage C re-check: Perplexity | Sonar Chat Completions support ended 2026-09-27; Orchestrator at `/orchestrator/v1/chat/completions`. | https://docs.perplexity.ai/docs/agent-api/migrate-from-sonar/overview.md, https://docs.perplexity.ai/docs/orchestrator/quickstart.md | High |
| Stage C re-check: Azure, Bedrock, Vertex | Azure v1 base and `api-key`; Bedrock API keys as Bearer and OpenAI-compatible bases; Vertex API keys or ADC. Azure models list and Vertex endpoints not confirmed. | https://learn.microsoft.com/en-us/azure/ai-foundry/openai/api-version-lifecycle, https://docs.aws.amazon.com/bedrock/latest/userguide/api-keys.html, https://docs.aws.amazon.com/bedrock/latest/userguide/bedrock-mantle.html, https://docs.cloud.google.com/vertex-ai/generative-ai/docs/start/api-keys | Medium |

## Model facts (Stage D, checked 2026-12-05)

What each model list reports, and so what Lumen can show per account and model. Everything not listed is **unknown** unless the user sets it in Settings → Models → Capabilities. A reported "no" is kept as "no"; a field that is missing, null, of the wrong type, zero, negative or above 100,000,000 tokens is unknown. A repeated id is listed once (the first entry wins).

| Service | Model list | Context (field) | Tool calling | Image input | Structured output (JSON schema) | Streaming |
|---|---|---|---|---|---|---|
| OpenAI | `GET /models` | not reported | unknown | unknown | unknown | unknown |
| Anthropic | `GET /v1/models` | `max_input_tokens` (input limit) | unknown in the list; **docs**: all current models (bundled preset models only) | `capabilities.image_input.supported` | `capabilities.structured_outputs.supported` (Anthropic's flag also covers JSON mode and strict tool schemas) | unknown |
| Google Gemini | `GET /v1beta/models` | `inputTokenLimit` (input limit) | unknown | unknown | unknown | unknown |
| Mistral AI | `GET /v1/models` | `max_context_length` | `capabilities.function_calling` | `capabilities.vision` | unknown | unknown |
| xAI | `GET /v1/models` | `context_length` | unknown (`capabilities` holds reasoning effort only) | unknown (only `/v1/language-models` has modalities; not read) | unknown | unknown |
| Cerebras | `GET /v1/models` | not reported | unknown | unknown | unknown | unknown |
| Groq | `GET /openai/v1/models` | `context_window` | unknown | unknown | unknown | unknown |
| DeepSeek | `GET /models` | `context_window` (input + output) | unknown | `input_modalities` contains `image` | unknown | unknown |
| OpenRouter | `GET /api/v1/models` | `context_length` | `supported_parameters` contains `tools` | `architecture.input_modalities` contains `image` | `supported_parameters` contains `structured_outputs` | unknown |
| Together AI | `GET /v1/models` | `context_length` if present (field not documented) | unknown | unknown | unknown | unknown |
| Fireworks AI | none in OpenAI format | — | unknown | unknown | unknown | unknown |
| Custom OpenAI-compatible | `GET {base}/models` if the server has one | any of the fields above, if present | as above | as above | as above | unknown |

- **Sources** shown to the user: the account's model list (with the day it was read), the provider's documentation (bundled with a preset, with the day it was checked), set by the user, or "saved earlier, source not recorded" (a context saved before Stage D).
- **Streaming** is reported by no model list. Lumen does not mark it from the fact that it can send streaming requests.
- **Docs facts** ship only for the bundled Anthropic models: 1M-token context, tool use, image input (Anthropic models overview). Structured output is stated there only for some models, so it is left unknown.
- **Mistral error format:** not documented on the pages read. Lumen reads `error.message`, `message` or `detail`, which covers the common shapes.
- **Azure OpenAI v1:** `GET {endpoint}/openai/v1/models` is documented and returns only `id`, `created`, `owned_by`; whether it lists deployments or base models is not stated. A Custom connection to Azure therefore gets no facts. https://learn.microsoft.com/en-us/rest/api/microsoft-foundry/azureopenai/models?view=rest-microsoft-foundry-v1
- **Vertex AI:** API keys (express mode) or Application Default Credentials; the request endpoint was not confirmed. Still deferred.

Sources: https://platform.claude.com/docs/en/api/models-list, https://platform.claude.com/docs/en/about-claude/models/overview, https://openrouter.ai/docs/api/api-reference/models/list-all-models-and-their-properties, https://docs.grok.com/developers/rest-api-reference/inference/models.md, https://console.groq.com/docs/api-reference, https://api-docs.deepseek.com/api/list-models, https://docs.mistral.ai/api/endpoint/models, https://aistudio.google.com/api-reference/models, https://docs.together.ai/docs/openai-api-compatibility
