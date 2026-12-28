# Service adapters

A profile has an identifier, a name, a provider, a checked base URL, the selected model, a key reference, a valid capability description, the source and date of the price information, sending permissions and, if necessary, a reasoning setting. The roles inherit the default model or select a profile. The model list may be manual if the service does not support listing. Do not hard-code changing prices, context sizes, model names or free quotas.

## Adapter-specific implementation

Check the linked service documents at the time of implementation and save a dated description of the protocol used and a synthetic test response. Test separately for each service the authentication, system instruction, tool input, tool response, end of streaming, error and cost information.

| Service | Starting point and the difference to test |
|---|---|
| [DeepSeek](https://api-docs.deepseek.com/guides/thinking_mode/) | Chat Completions, the thinking setting, continuing the current tool chain, the [finish reason](https://api-docs.deepseek.com/api/create-chat-completion) |
| [OpenAI](https://platform.openai.com/docs/api-reference/responses) | Responses, event types, result items and the tool call identifier |
| [Anthropic](https://docs.anthropic.com/en/api/messages) | Messages, content blocks, and tool_use and tool_result |
| [Google Gemini](https://ai.google.dev/gemini-api/docs/function-calling) | Generation parts, binding of the tool response and service-specific continuation state |
| [OpenRouter](https://openrouter.ai/docs) | Routing and a capability check for each underlying model |
| [Mistral](https://docs.mistral.ai/) | Chat and detection of the functions of the available model |
| [Ollama](https://docs.ollama.com/api/) | The local service's JSON stream and the installed models |
| [LM Studio](https://lmstudio.ai/docs/developer) | The local compatibility port and the loaded model |
| Custom | An OpenAI Chat Completions address approved separately by the user, a separate key and capability testing |

DeepSeek is the first real adapter. Recognise fragmented UTF-8, merge the SSE events and assemble the arguments by call identifier. Confirm the syntax, schema, permissions and idempotency before the tool. Return the continuation state required by the service in the same call chain only to that service according to its protocol. Keep the service-specific intermediate state separate from verifiable findings. If the session disappears, start a new conversation from the accepted observations.

`stop` means the end of the model's turn. Empty content, unfinished JSON, a missing final piece and `length` are handled through the error or context switch path. Do not construct a missing tool result. 401 waits for the user. 429 follows the service's waiting time and releases the work slot. 5xx and a network break are assessed in relation to work already sent. Avoid overlapping retries by the SDK and the run engine.

Test the connection separately for the model list and for a real low-cost model round. Show that the latter costs money. The status is not configured, configured, connection tested, tool chain tested or disruption. Mark the tested model and the time. A change to the address or the key reference invalidates the result. Do not change the service provider, geographical route or sending permissions without the user's knowledge.
