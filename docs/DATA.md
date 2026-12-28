# Local data model

Profile-specific application data is in the user's LocalAppData folder. The tests have their own temporary root. SQLite, foreign keys enabled on every connection, WAL, a suitable busy timeout and a durable write mode. The writer is responsible for versions. Use migrations in numerical order and a transaction. Take a backup that has been tested to restore before a breaking change. A newer unknown schema is opened at most for reading.

## Tables

Every object has an identifier and a creation time. Study-specific references are bound to run_id at the database level too. Events and versions are append-only. Summary views may be rebuilt. Build the tables in the cards that use them.

| Entity | At least these data and conditions |
|---|---|
| runs, goals | run_id, parent, state, rev, epoch, goal_rev, mode, deadline_utc, finish_by, active_ms, limits, profile_ref, stop_reason. Goals identified by (run_id,goal_rev), the text and the reason for the change. |
| commands, events | UNIQUE(run_id,command_id), payload_hash, ack. PRIMARY KEY(run_id,seq), event_id UNIQUE, v, kind, rev, payload, at. The state change and the event in the same transaction. |
| objectives, dependencies, branches | question, acceptable evidence, required, owner, method, status, goal_rev. Check cycles before inserting. |
| jobs, attempts | objective, tool, hash of the arguments, epoch, deadline, lease, state, idempotency_key, provider_request_ref. UNIQUE(job_id,attempt_no). |
| ledger, quotas | attempt, billing method, currency, price version, reservation, actual, unknown part, search and token usage, interval. UNIQUE(attempt_id,entry_kind,external_id), use a non-null identifier. |
| sources, source_versions, fragments | original and canonical address, file reference, retrieval time, visibility, author, source family, content hash if allowed, locator, processing state. |
| claims, evidence_edges, assessments | claim version, class, status, supporting or opposing source passage or experiment, direct or indirect support, uncertainty, assessor and justification. |
| experiments, artifacts | input and result hash, code, environment, seed, tool version, status, size, MIME and relative content reference. |
| sections, reports, report_refs | versions of the sections, goal version, order, references to claim versions, snapshot_seq, partial, open points and reference to the rendered file. |
| profiles, permissions | service, model, key reference, scope of use, source and validity of the permission. No secret values. |
| memory_fts | a derived FTS5 index of the permitted passages. Restrict the search by run_id and valid permissions before handing over results. |

## Lifecycle of a job and a payment

In one transaction check the state of the run, the authorisation, epoch, the remaining amount and the quota. Reserve the ceiling and create a queued job. The worker claims the job and marks the sending state before the external effect. Perform the I/O outside the transaction. Admit sending through one per-run queue. Check the latest commands and epoch right before handing over to the adapter. If cancellation precedes sending, release the unused reservation atomically. If sending started, handle the charge separately from the acceptance of the result. Record the actual or the uncertainty, the update of the job state, the observations and the event atomically. Protect against duplicate responses with unique keys.

Use integer billionths of the currency and checked arithmetic, and round a reservation up. Amount available in the same currency = user limit − actuals − committed reservations. Do not count an unclear reservation twice or release it automatically. Different currencies are not added up without a named rate and date. An unknown price prevents new paid work under a hard money limit. Do not assume a zero price.

At launch, restore queued without a new reservation. Sending without a result is unknown until reconciliation is obtained from the service provider or the user. Check the real extent of the idempotency support. A timeout after sending does not show that the request was not received.

## Unambiguous conditions of recovery

Keep separate rev (the state revision that matters for the user's commands), seq (every event), goal_rev (a change of meaning) and epoch (the publishing permission of a running job). An ordinary progress event does not cause a command conflict. In addition to the command identifier, store the hash of the whole normalised command. A worker has no right of its own to write state. Every accepted data change gets the corresponding sequence number in the same transaction. Uniqueness is per run identifier. The snapshot states the last seq included in it. Protect concurrent updates with the condition WHERE rev = expected.

The SQLite tables are the primary source of recovery. The event log is a path for checking and joining. In T02, test that a public snapshot assembled from the events matches. Do not repeat external effects from the event history. Mark an active run of an earlier process as recoverable to a pause, resolve the unclear requests and handle an already expired delivery even without a network connection.

When a late charge is confirmed, record the change on the same attempt once and replace the reservation with the actual. If the response is still missing, show the quality of the information. Exceeding a limit prevents new costs, but the user gets the local report. The amounts of time, calls and records are metrics. Page the whole history and use 64-bit counters; do not limit the total size of a stored run on the basis of a memory window.

## Files and continuity

Write to a temporary file on the same disk, close, check the size and SHA-256, rename to the content identifier and link it to the record. Use profile-specific and study-specific paths. Clean up items left without a reference in a controlled way. Do not publish a reference before a successful save. Back up SQLite with its backup interface and the contents according to one logical version. Test the restore into a temporary folder before switching. Deletion by the user also covers the search index, cache and artifacts. Tell the user about exports and backups that remain separate.

Order of building the context: the user's goal and latest constraints, the open question, known limitations, counter-evidence, essential original passages, recent history. Reserve space for the response and the tool result. Verify the integrity of tool pairs. If the package does not fit, narrow the fetched material or split the subtask. Do not truncate the latest observations mechanically.
