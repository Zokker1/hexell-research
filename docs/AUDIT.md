# Feasibility review of the plan · version 2

**19.12.2026 · Scope** — the plan, the task cards, the acceptance registry and the collection of development evidence. The 54 files of the original ZIP package matched the working tree before the corrections. The background research and its source registry were not changed.

## Findings and handling

| Finding | Correction and check |
|---|---|
| Shortening the registry to one task passed the old check command. | Check the fixed delivery scope, files, roadmap and names. selftest cuts the registry short and expects error code 2. |
| One extra Dummy test, a log text and a seeming attachment were enough for T01 to be accepted. | The test runner records the unittest events that actually happened. Misleading console output does not produce named successes. |
| One shared file was enough for several observations. Added files were not detected afterwards. | Attachments are in test-specific folders. The inventory is checked as a whole. The content of the observations is still checked in review. |
| The implementer of the first card would have had to work out for themselves how evidence is written and what settings a targeted run uses. | A ready-made observe helper, the focus command, a temporary test root per module and a clear difference between a targeted and a cumulative test. |
| Small cards could require finished parts of a later stage. | An order of parts was added to all cards. The demo implementation, test transport, parser isolation, computation tool and real service test were separated. |
| Stop and finish could compete, and the behaviour of pause, waiting and a late charge was left partly open. | Event precedence, the persistent time limit, versions and acceptance are described in the CONTROL, DATA and CONTRACTS instructions. |
| The last gate could require its own receipt. | The offline test of T24, the final verify and the live assessment are carried out at different stages. |
| The old handover did not distinguish implementing the next task from repairing a regression that had already appeared. | The start instructions, the status command and the [continuation path](EXECUTION.md) name whose turn it is to be repaired. |

## Independent repeat

From the root, run `python scripts/selftest.py --full` with Python 3.12. The synthetic test uses a temporary working directory whose name has a space and Finnish letters. It also tries bypasses, missing files, changed inputs, the last gate and a change of the log. It does not produce a single real application receipt.

The limitation is important. The checker cannot detect all bad tests, deliberate forgery or a mere constant value in place of a working implementation. Check the critical tests in review and repeat in a clean environment. Real use of the product, operation of the chosen Flash model, the paid interfaces, a long-lasting study and the installation package must be demonstrated in connection with the implementation. The old ZIP contains private references, as does the new transfer package.
