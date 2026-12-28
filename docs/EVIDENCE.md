# Verification of the software

This evidence concerns the product that is built. The user's research sources are stored in a [different system](QUALITY.md).

## Using the gate

Python 3.12, from the root of the project. If necessary, set `$env:PYTHONUTF8='1'` in PowerShell. Run code only from a reviewed local working tree. A development test executes the project's own code with an ordinary user's rights. It is not an isolation environment.

~~~powershell
python scripts/gate.py check
python scripts/selftest.py
python scripts/gate.py status
python scripts/gate.py focus T01
python scripts/gate.py run T01
python scripts/gate.py verify
~~~

- check checks the whole of 24 cards and 88 named acceptance tests, the local document references, and the names, order and tests of the cards against the [registry](../acceptance/gates.json).
- selftest creates a separate test project with all the cards and synthetic test results. Add --full to rehearse all 24 gates. It does not open the product's gates.
- status shows historical progress and whether the latest full acceptance so far matches the current working tree. Use CURRENT as well.
- focus Tnn runs only one module with identical offline settings and records the result in the evidence/private/focus folder. The result is for narrowing down a fault and does not add to the acceptance history.
- run Tnn allows the next or an earlier card and runs T01–Tnn in order. It stops at the first failing module. Fix the fault and run the same command again. Changes made after the check make the earlier receipt outdated as proof of the current state.
- verify returns zero only when all cards have been run from the same, still valid working tree and the latest gate covers the whole plan. Otherwise code 1. An invalid registry, a broken receipt or a wrong execution order produces code 2. Live evidence is checked separately.

## Contract for writing a test

The module is `acceptance/test_t01.py`, the class `Gate(unittest.TestCase)`, the public method names straight from the card. The [test runner](../scripts/run_suite.py) collects the names of the tests that really started and passed from the unittest interface. Output that resembles test names is not accepted. Skipped, expectedFailure, a duplicate test or a missing method prevent acceptance. Write the observation of each named test only after the real checks. Extra tests are placed in a separate class. They must not bypass the gate. Do not replace the test runner or change its results.

### Isolate all test environments

The commands focus and run set HEXEL_OFFLINE=1, CARGO_NET_OFFLINE=true, NPM_CONFIG_OFFLINE=true, HEXEL_TEST_HOME (a new temporary directory for the module) and HEXEL_EVIDENCE_DIR. Prepare the locked dependencies before the gate. Make an empty subpath of its own for each test case for the profile and the WebView2 data. Do not use real keys stored in Windows. Environment variables that contain secrets are filtered by name, but do not trust the filter. The variables are not a network firewall or an isolation boundary. Connect restricted test transports instead of cloud services. Close the child processes before deleting the temporary folder.

### Observation material

Use the ready-made [observe helper](../acceptance/proof.py) once for each named test method. The helper writes an observations.json file and test-specific attachments under the task being run. The file paths are for example T01/test_boot/boot.json. Give the helper clean bytes that have already been checked. Check the return code of the subprogram and the effect itself. When filtering a subtest, also verify that the right test was executed. Save safe diagnostics of a failure in the test log. Only synthetic or distributable material is used in the tests.

~~~python
# Implement launch_test_profile_and_read_version and read_cargo_version in T01.
import json
import unittest
from acceptance.proof import observe

class Gate(unittest.TestCase):
    def test_boot(self):
        actual = launch_test_profile_and_read_version()
        version = read_cargo_version()
        self.assertTrue(version)
        self.assertEqual(actual["ipc_version"], version)
        self.assertEqual(actual["exit"], 0)
        observe(self, stimulus="Clean local profile",
                expected=f"app_info {version}, exit 0",
                observed=f"app_info {actual['ipc_version']}, exit {actual['exit']}",
                method="Windows window, IPC and controlled shutdown",
                files={"boot.json": json.dumps(actual).encode()})
~~~

Do not use a mere text search of the source code as a product test. The checker requires the fields and a test-specific attachment and checks integrity. The reviewer verifies that the test really measures the named feature.

## Checking a receipt

The schema version of the receipt is 2. Run only one gate at a time. If the requirements change in the future, update the card, the registry, the roadmap and the checker's scope test with the same documented decision. Versions of an earlier receipt schema are not interpreted as current. The tool saves in the directory `evidence/runs/<aika>-<kortti>-<id>/` the SHA-256 list of the input files, the test logs, the checksums of the attachments, the commands, the return codes, the result, the times and the receipt's own checksum. Only adding new directories is part of normal use. A run cut off midway without a final checksum locks the audit. Check the reason, keep that directory separately in the evidence/incomplete folder and document the move in CURRENT. Do not delete or fix results by hand.

The working tree of the receipt does not include CURRENT.md, the runtime folders runs, live, incomplete and private of the evidence tree, .env secrets or generated and dependency folders. The exact boundary is in the [snapshot function of the checker](../scripts/gate.py). Keep production code, migrations and test inputs in the tracked source folders. An update of the lock files during a run requires a new test. The tests must not make unjustified changes to the project.

Hashes reveal changes. A local checker or log does not guarantee that something is unforgeable, that a test is meaningful or that production use succeeds. Check the test itself, the raw result and the conclusion derived from it. Do a clean repeat for the release. Private run directories are not version-controlled by default. When the work moves to another computer, transfer the reviewed receipts safely or run the acceptances from the beginning. Do not write secrets to the log. Filtering is only extra protection.

## Levels of evidence

| Level | What can be said |
|---|---|
| Plan | The behaviour has been defined |
| Offline gate | The named tests passed with this local version |
| Live | The named service and model work with an identified input |
| Long run | Real duration, user control and the report have been measured |
| Assessed quality | Predefined comparisons, gaps and results have been reviewed |

Use the [review template](../evidence/REVIEW_TEMPLATE.md) for live and human checks. An unfilled form, the mere word PASS or the existence of a folder is not acceptance.
