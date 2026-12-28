# Interfaces v1

The [message examples](../contracts/examples.json) are golden data. Define the actual DTOs as Rust serde types. Derive the schemas and TypeScript types from the same source. Test the round trip and an unknown version. Unknown fields of model decisions and commands are rejected. The client skips future event types while keeping the cursor. Use UTF-8, UTC times in RFC3339 format, string identifiers and large monetary amounts encoded as strings.

## IPC

| Request | Input | Result |
|---|---|---|
| zoom_set | factor (0.5–3) | empty or an error; changes only the size of the window's view |
| app_info | empty | version, schema, available features |
| run_create | v, request_id, objective, mode, deadline_utc, limits, profile_refs, grant_ids, file_ids | run_id, rev, cursor |
| run_command | v, command_id, run_id, expected_rev, kind, payload | accepted, rev, seq, reason |
| run_snapshot | run_id | state, goal_rev, epoch, report reference, time used, costs, cursor, open questions |
| run_events | run_id, after_seq, page_size | ascending page, next_seq, has_more |
| run_list, report_get, source_get, experiment_get | identifier owned by the profile, or paging | versioned view |
| provider_list, provider_models, provider_test, profile_save, secret_set, secret_delete | profile and purpose-specific input | masked state, features, no return of the key |
| tool_list, tool_grant, import_select, export_select, backup, restore, run_delete | native selection or bound authorisation | job identifier and receipt |

The commands are pause, resume, stop, finish {within_s}, steer {text}, extend {deadline_utc}, snapshot_report and resolve {block_id, choice}. Always verify the ownership of run_id. Do not accept control commands from the model. An outdated edit produces a conflict error and the current revision. The same command_id and content return the same acknowledgement. The same identifier with different content is an error.

The desktop push message is a wake-up. A persistent event contains v, event_id, run_id, seq, rev, at, kind, goal_rev, epoch, payload. Use the events goal.changed, job.queued, job.started, job.finished, job.unknown, source.read, claim.changed, review.decided, cost.changed, report.saved, run.state. Do not transfer huge documents in events. Join the channel, fetch the snapshot, read the rows after its cursor, merge by identifiers and repair gaps with paging.

## Model and tools

The model adapter takes a model reference, capabilities, a bounded context, the requested schema, tool descriptions and a cancellation signal. The stream is delta, tool_fragment, usage, end or error. Parse a call only when it is complete. A native call and a structured action proposal go through the same validation.

The common fields of a decision are v, goal_rev, kind, objective_id, purpose and payload. Accepted variants:

- plan {objectives[{id, question, required, evidence_needed, depends_on}]} and branch {question, method, impact, depends_on}.
- tool {name, args, expected_observation}, experiment {protocol, input_ids, expected_observation}, review {claim_ids, check}.
- finding {statement, evidence_ids, relation, caveat}, close_branch {result, gaps} and propose_finish {criterion_results, unresolved, recommendation}.
- blocked {reason, missing_input}. The controller decides on waiting.

A tool is passed job_id, attempt_id, run_id, epoch, goal_rev, the name, validated parameters, a bounded authorisation and a cancellation signal. The return is success, empty, denied, unavailable, retryable, invalid, cancelled or unknown. It is accompanied by observation_ids, artifact_ids, provenance, usage and a safe error code. Only a successful verifiable observation qualifies as evidence. The host produces the identifiers, costs and permissions.

Errors are classified as invalid_input, conflict, unavailable, denied, quota, timeout, transport, provider, interrupted, storage, corrupt and unknown_billing. Return to the user an explanation in the language of the application (Finnish or English, D36), a possible corrective action and a correlation identifier. Do not leak the raw HTTP response.

## Interpretation rules and boundary tests

- Use snake_case in JSON fields. v=1. Identifiers are strings bound on the server. State and paging counters travel as exact integers. Prevent JavaScript rounding with lossless parsing if you choose a representation of more than 53 bits. A price is a non-negative integer as a string, with the currency separate. No floating-point numbers for comparing prices.
- run_create creates goal version 1 and the root objective. deadline requires a future deadline_utc value. auto and open use a null value. limits.money_nano and limits.search_calls may be null. A paid run without a limit requires a separate valid permission. Raising the money limit requires a new user command resolve {block_id, choice} and a setting approved by the host. The model does not set permissions.
- request_id identifies a creation request, command_id identifies changes. Pause, resume, stop and snapshot_report take an empty object. within_s is a non-negative whole number of seconds. Check time overflow. A quota block is resolved with the choice retry, skip or finalize. Retry alone must not repeat a charge that remained unknown.
- The ids proposed by a work stage are names internal to the plan. The host binds them to persistent identifiers and checks the root, missing dependencies and cycles. Resolve a multi-part native call into one batch to be confirmed. Keep the original tool identifiers and return one protocol response for each, also for a refused permission. Do not treat an error as evidence.
- propose_finish requires exactly one result for each valid required sub-objective. The fields are objective_id, status (met, unmet or unknown), claim_ids and basis. Do not accept an empty list. If the root was not divided, assess root. Every met needs a justification bound to the current goal and claim identifiers. In a task without external sources, use the user's input, a checked calculation or a clearly marked reasoned assessment. recommendation is complete or partial. Response text alone does not change the state without a separate decision by the host.
- The examples are unit tests of different stages. T02 checks the event fields, T03 the create and decision messages, T04 the command and ack pair, and T10 the proposal, claim and evidence chain. Use q2 of the example as the only required leaf objective, version 2 and the registered source version s2v1. Reject the invalid examples at their own boundary. An unknown tool is rejected in the registry even when the message is syntactically intact.
