# Implementation order within one session

## The first card without guessing

1. Run the [initial check](../START_HERE.md). Also check `node --version`, `npm.cmd --version`, `rustup show active-toolchain` and `cargo --version`. On Windows, verify MSVC linking with a small temporary Rust program and the availability of WebView2. Do not replace the whole project folder with a generator. Create the application in the empty subfolder apps/desktop. Do not rename the root.
2. First create the workspace, the Tauri host and a small hexel-core version test. The empty library of T01 does not need a database. The version of the application is derived from the Cargo package. Also check that the version in the Tauri configuration is consistent. Only T02 connects saving to disk.
3. Implement the Vite frontend, the npm scripts and app_info. Create the dependency locks. Fetch the locked dependencies before the offline test. If Tauri generates schema files, generate a stable version before the gate. Do not delete or hide production files that change during the test.
4. For the acceptance test make a separate debug build that uses an empty profile and a closed test transport. Launch a window that uses the packaged local frontend. Read the version number actually shown by the user interface from the Windows automation interface, compare it with the Cargo version and close the window in a controlled way. Do not test only the Rust function or give an expected value you entered yourself as the product's measured result. Launch diagnostics must not be a release IPC.
5. First make a small unit test, then one named Gate method at a time. An unfinished focus is expectedly red until all the names have been implemented. Run the gate only when the whole card is finished. Renew the README sections of T01 before the acceptance run.

## Small context, many work cycles

Use several small changes during one session if necessary. Limit one work cycle to one product path and its test case. For example, a work identifier of T14 may be T14/Gemini/tool-turn. It is the working memory of CURRENT, not a new gate. Do not load all 24 tasks or the original research notes at once.

| Cards | Connect first | Keep the later responsibility separate |
|---|---|---|
| T01–T02 | version and empty library → SQLite → snapshot | no network and no real model |
| T03–T05 | replayer → controller → commands → costs | use synthetic time and work consumption |
| T06 | the real window controls the same engine | only the demo chosen by the user uses the replayer |
| T07–T09 | service adapter → tool permissions → sources | the external service is replaced at the protocol level in the test |
| T10–T12 | evidence → memory → report | a single lead researcher is enough. Parallelism only in T13 |
| T13–T17 | order and permissions → one adapter at a time | repeat the vertical path already made for each adapter |
| T18–T20 | isolation → real computation → optional libraries → browser and MCP | missing isolation is an obstacle, not a licence to bypass |
| T21–T24 | appearance → export → comparisons → distribution | the final human and live service checks separate |

For each connector keep a version-controlled capability list that shows the implementing module, the authentication method, the test response, the success and error tests and the limitations. Test the completeness of the list against the [tool matrix](TOOLS.md) and the [service matrix](PROVIDERS.md). Do not infer the set of required connectors only from the registry already implemented. If an official service has ceased or access is blocked, record the exact observation and the effect; do not invent a service response.

## Handling an obstacle

- **A live key or payment permission is missing**. Continue implementing the real adapter and the synthetic protocol test. The live level remains open. Do not mark the interface as working in the production service.
- **A mandatory test needs a missing Windows environment**. Record in CURRENT the reason, the real test and the command that starts it. Do not open the next card as accepted. Independent implementations can be made and tried with the focus command. Return to the first unaccepted card as soon as the obstacle is removed.
- **A regression appears in an earlier card**. Locate the first faulty module in the checks field of the receipt. Fix it with a targeted focus run. Finally run the original cumulative gate again. Do not create a parallel registry.
- **An earlier acceptance became outdated because of a source change**. Confirm the intended change from the working memo. The cumulative run of the next card being worked on is good as a recheck. If the previous card is the only one modified, run it again.
- **The session changes**. Record in CURRENT the last accepted card, the current subtask, the tested and missing connectors, the changed paths, the latest fault and the next command. Do not copy whole logs. Do not edit the evidence by hand.
