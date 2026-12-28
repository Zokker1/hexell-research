# Implementation contract of the controller

## Who decides?

The model proposes a question to study, a tool, an experiment, closing a branch or finishing. The host checks the decision and is the only one to change persistent state. No silent success is attached to an empty response, a missing tool or a loop error.

The setting `mode` is auto, open or deadline. Auto aims at the smallest sufficient evidence. Open also allows justified study of alternatives and counter-evidence. The model can end both in good time. Deadline sets the latest delivery time in UTC. The user's money and search limits are separate. A missing limit is null; zero prevents that consumption. Do not replace null with a large integer. Without a cost limit a paid run requires a conscious choice by the user.

## States and events

| From | Event | Consequence |
|---|---|---|
| created | start accepted | running, first goal version and planning job |
| running | sufficiency proposal | reviewing, reserve an assessment and stop conflicting extra work |
| reviewing | a named gap and a useful test | running, corrective work |
| reviewing | verified or genuinely unresolved | finalizing, proposed complete or partial |
| running, reviewing | permission, resource or essential information is missing from all paths | waiting, reason and next action |
| running, reviewing, waiting | pause | pausing and paused, freeze distribution and save the resume point |
| paused, waiting | resume and the obstacle removed | running or the earlier check, reconcile unfinished jobs |
| running, reviewing, waiting, pausing, paused, finalizing | finish | finalizing, freeze the distribution of new branches |
| finalizing | the report has been saved | completed or partial, with the reason that applied |
| partial, stopped | compose, when the summary is missing and there is material | finalizing without a deadline, only writing and selected images (D61) |
| any active state | stop | stopping and stopped, prevent new jobs immediately |
| any active state | unrecoverable fault | failed and the latest intact version readable |

Completed, partial, stopped and failed versions are immutable. Continuing the study from them creates a new run with parent_run_id and the chosen starting point. Writing an unfinished report to the end (compose) is an exception: it adds a new version to the same run and does not fetch new information. If the writing is interrupted or the application is closed, the run returns to the partial state with the reason. A refinement to an active run increases the goal_rev value. In the middle of finishing, a new research direction is offered as a follow-up study. Extending the time before finishing changes the deadline; it does not by itself activate new research.

## Work cycle

~~~text
wait for a command, a job result, an expiring clock or a ready task
handle a stop that has already arrived before accepting new work
read the state and the revision number
reconcile the result only with the right job and the valid generation
record the possible charge of an outdated response once as well
update the dependencies and the local version of the report
select only a task that has a goal, a method and an effect on the decision
check the permission, deadline, reservation and parallel capacity
record the decision and the outgoing job atomically
release the locks, check cancellation and send the job
~~~

Automatic ending goes through the reviewing state. The user's finish or the original deadline can bypass it only to deliver a partial result, unless acceptance is already in force. Use completed as the storage state and complete as the corresponding assessment decision. The local first summary is created already at the run_create stage. It must not be called a finished answer.

- snapshot_report is a request that does not change state, for any existing run. resolve applies to a named blocked job and can reopen it only after the reason has been checked.
- pause does not move the UTC deadline. Expiry during a pause or the waiting state saves the latest local result without new network calls. extend changes a future deadline also during a pause. In a time-bound run the host starts finishing already before expiry, based on the writing reserve.
- steer is allowed in the running, reviewing, waiting and paused states. Make a new goal version of it, keep the earlier text and bind the reusable observations to the rechecked version. The pause does not end and no permission is granted. Pausing accepts only stop, finish and snapshot requests.
- Stop invalidates the right to publish results immediately. Lock the final state transition in the database with the expected rev value. An already published final result is preserved if the command arrives only in a terminal state. A repeated stop returns the state. Other illegal transitions return the conflict code without side effects.
- Moving to a pause releases the workers. Save the recovery point and mark the unclear attempts before the paused state. Do not wait without limit for the service's acknowledgement. In recovery, handle a stop request first, then a possible deadline and only last the continuation of the work.

Every command has an idempotency identifier. Of two simultaneous finishes the shorter deadline wins. Stop always takes precedence. Do not reject a stop command solely because of an outdated view revision. A job already sent cannot always be cancelled on the server. Increase the epoch value on cancellation and on a change of goal. A running job is also identified by its attempt identifier. An invalid result does not change the new report. Record in the log why it was ignored.

## Finish now or in N minutes

1. Acknowledge the command locally before the next model call. Calculate and store finish_by = min(original deadline, earlier finish_by, receipt + within_s in seconds). Skip missing times. The user interface converts minutes to seconds. Use a monotonic clock in the running process and UTC time on disk. Handle an expired time before distributing new jobs, also when returning from sleep.
2. Freeze a stable local interim report of the run first. Zero means publishing now without depending on the network. Do not reset the evidence if finishing fails.
3. Finishing may start only checks of the finished observation material and writing, when on the basis of estimated duration, storage reserve and costs they will make it in time. Use observed delays and a conservative initial state. With an unknown delay keep the local alternative.
4. The host's timer publishes an intact version by the deadline at the latest on a normally working computer. Reject content that arrives after this. Mark as partial if required evidence remained open. If the computer was off, recover and record the actual delay.

## Queues and jams

Parallelism is a limit on simultaneous use. Put excess work in a queue. Use alternating branch selection and ageing. The same question, action, material version and result do not increase the evidence. Require a changed input, a new method or a justified repeat experiment. A local retry of an error may be limited, delayed and cancellable. If all alternatives are blocked, wait for an event without making model calls. Do not call the critic to assess its own acceptance endlessly.
