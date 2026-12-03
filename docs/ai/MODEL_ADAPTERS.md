# Model Adapters — Quira

**Status:** Existing design and implementation spike, intentionally deferred
(2026-11-19; build reconciliation 2026-11-24). The `ModelAdapter` trait and
`MockAdapter` are declared in the Rust build and pass mock-only tests. No
provider adapter, live model call or HTTP integration exists. See
[`README.md`](../../README.md) and [`ROADMAP.md`](../../ROADMAP.md) Stage 5.

## 1. Interface

The `ModelAdapter` trait is the common contract that all provider integrations
must satisfy. It is defined in `services/api/src/ai/adapter.rs` and has 9
methods:

| Method | Purpose |
|---|---|
| `provider()` | Returns provider identity string (e.g. "deepseek", "anthropic"). Used in provenance records. |
| `model()` | Returns model identifier as configured for this adapter (e.g. "deepseek-flash"). |
| `capabilities()` | Returns `AdapterCapabilities` — boolean flags describing what this model supports. |
| `build_request(prompt, history, temperature, max_tokens)` | Constructs a chat-completion request for the provider's format. |
| `parse_response(raw)` | Parses the provider's raw response into `AdapterResponse` (text + usage). Also translates provider errors into quiet `AiError`/`AdapterError`. |
| `execute(request)` | Executes the request against the provider. Each adapter supplies its own transport; the trait has no HTTP client dependency. |
| `estimate_cost(usage)` | Returns estimated cost in USD for given token usage, based on adapter's configured pricing. Returns `None` if unknown. |
| `is_retryable_error(error)` | Classifies whether a failure suggests retry. Default uses `is_retryable()` on `AdapterErrorKind`. |
| `request_timeout()` | Optional request timeout. Defaults to 60 seconds. |

## 2. `AdapterCapabilities` (5 boolean flags + 2 limits)

| Field | Meaning |
|---|---|
| `structured_outputs` | Model supports structured outputs conforming to a JSON schema. |
| `tool_calling` | Model supports tool/function calling. |
| `streaming` | Model supports streaming output. |
| `max_context_tokens` | Maximum context window in tokens (default: 1_000_000). |
| `max_output_tokens` | Maximum output tokens in a single request (default: 8192). |
| `confidence` | Model can return confidence scores with responses. |
| `thinking_trace` | Model can emit a thinking/chain-of-thought trace. |

Default implementation (in `AdapterCapabilities::default()`) sets all flags to
`false` except `max_context_tokens: 1_000_000` and `max_output_tokens: 8192`.

Advertise only capabilities the model actually supports; do not features that
would mislead the router.

## 3. `AdapterRequest` and `AdapterResponse`

### 3.1 `AdapterRequest`
| Field | Purpose |
|---|---|
| `prompt` | Raw prompt text (may include system instructions and conversation history condensed into the provider's expected format). |
| `config` | `AdapterRequestConfig` — optional model-specific configuration. |

### 3.2 `AdapterRequestConfig`
| Field | Purpose |
|---|---|
| `temperature` | Option<f32> — in [0, 1]. Higher = more creative/stochastic. |
| `max_tokens` | Option<u32> — max tokens to generate; provider may truncate if exceeded. |
| `top_p` | Option<f32> — optional top-p/nucleus sampling parameter. |
| `penalty` | Option<f32> — optional frequency/presence penalty. |
| `extra` | serde_json::Value — provider-specific flags passed through as-is. |

### 3.3 `AdapterResponse`
| Field | Purpose |
|---|---|
| `text` | The generated text content. |
| `usage` | `TokenUsage` — token consumption for this request. |
| `finished_at` | String — RFC 3339 UTC timestamp (set by caller if model does not include one). |
| `finish_reason` | Option<String> — model-specific finish reason ("stop", "length", "tool_calls", etc.). |

### 3.4 Constructors
- `AdapterResponse::new(text, usage, finished_at)` — constructs a response with `finish_reason: None`.

## 4. `MockAdapter` — Deterministic CI/Testing

The `MockAdapter` never contacts an external provider. It is useful for:

- Deterministic adapter tests.
- Contract validation.
- CI pipelines where paid API calls are not feasible.

Default returns: `response_text: "{}"`, `usage: TokenUsage::new(0, 0)`, 
`fixed_finished_at: now_rfc3339()`, `returns_structured: false`, 
`structured_payload: None`.

Methods that matter:
- `provider()` → `"mock"`.
- `model()` → `"mock-v1"`.
- `capabilities()` → returns only `structured_outputs` if `returns_structured` is true.
- `build_request()` → returns `AdapterRequest` with prompt and default config.
- `parse_response()` → returns structurally valid `AdapterResponse`; if `returns_structured` and `structured_payload` set, serialises payload to JSON; otherwise returns raw text.
- `execute()` → calls `parse_response()` and maps errors.
- `estimate_cost()` → always returns `None` (mock has no pricing).
- `request_timeout()` → `Duration::from_secs(5)` (shorter than default 60s).

## 5. Provider Integrations — Not Yet Implemented

No concrete provider adapters exist in this codebase. The following candidate
details were recorded at design time from provider documentation; they were
**not re-verified in Stage 0 and are not implementation evidence**:

### 5.1 DeepSeek V4.1-Flash (primary candidate)
- Model name: `deepseek-flash`
- Version: `DeepSeek-V4.1-Flash-1017`
- Context: 1M tokens
- Pricing: $0.003 (off-peak) / $0.006 (peak) per 1M input tokens; $0.006 / $0.012 per 1M output tokens
- Capabilities: JSON output, tool calls, Responses API, Anthropic-format compatibility
- Source cited at design time (not re-checked in Stage 0): DeepSeek documentation

### 5.2 Anthropic Claude Opus 5.5 (escalation candidate)
- Model ID: `claude-opus-5-5`
- Bedrock: `anthropic.claude-opus-5-5`
- API pricing: $4 input / $20 output per 1M tokens (standard); $8 / $40 (Fast)
- Context: 1M tokens
- Capabilities: structured outputs, tool calling
- Reported available at design time: September 22, 2026
- Source cited at design time (not re-checked in Stage 0): Anthropic documentation

### 5.3 Gemini 4 Carbon (future candidate)
- Introductory pricing: $2 input / $10 per 1M tokens (through November 30, 2026, then $4/$20)
- Context: 1M tokens
- Not yet listed in official Gemini API model list; unverified API availability
- Documented as future candidate, subject to actual developer API availability.

### 5.4 GPT-6.1 Sol (future candidate)
- Model ID: `gpt-6.1-sol`
- Pricing: $2 input / $0.10 cached input / $10 output per 1M tokens
- Context: 1,050,000 tokens
- Max output: 128K
- Capability: tool calling via Responses API
- Source cited at design time (not re-checked in Stage 0): OpenAI documentation.

## 6. Adding a New Provider Adapter

To add a new provider adapter:

1. Implement `ModelAdapter` trait with provider-specific:
   - `provider()` → unique string identifier.
   - `model()` → model ID string.
   - `capabilities()` → `AdapterCapabilities` with accurate flags.
   - `build_request()` → provider-format request.
   - `parse_response()` → `Result<AdapterResponse, (AiError, AdapterError)>`.
   - `execute()` → (may use default or override).
   - `estimate_cost()` → `Option<f64>` from configured pricing.
   - `is_retryable_error()` → (may use default).
   - `request_timeout()` → `Duration`.

2. Do **not** hardwire model identifiers into domain logic. All routing is
   configurable via `ExperimentDefinition.models` (`ModelRef`).

3. Provider SDK types must stay inside the adapter; educational contracts
   depend only on the common interface.

4. Add unit tests; consider MockAdapter overrides for deterministic behaviour.

## 7. Verification Status

The adapter module was declared and compiled on 2026-11-24. `cargo check --locked
--all-targets` and `cargo test --locked` passed; `MockAdapter` tests are
mock-only and make no network call.

| Check | Current status |
|---|---|
| `cargo check` / `cargo test` | **Passed** with Rust 1.100.0 |
| MockAdapter tests | **Passed** as part of the library suite |
| Provider-specific adapters | 0 implemented; no provider verified |
| Live model calls | 0 |
| Trait method/capability counts | 9 methods; 5 boolean flags + 2 integer limits |

## 8. To Support Stage 5

- Implement the D-020/ADR 0016 authentication and ownership model before learner
  data exists.
- Resolve O-006 before any live provider call with learner data.
- Implement concrete provider adapters without changing domain logic.
- Verify provider capabilities and pricing from official documentation.
- Do not fabricate performance results or claim models have been evaluated.