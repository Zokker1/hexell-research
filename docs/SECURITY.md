# Trust boundaries and failures

Protect the API keys, the user's documents, the research material, paid resources and the Windows profile. The model, the network, tool responses, MCP servers and imported files are untrusted. Local storage does not in itself mean encrypted storage. Tell what leaves for the cloud service. Restrict the default profile to local use until the user configures connections.

| Boundary | Implementation and required negative test |
|---|---|
| WebView → host | Use [Tauri capabilities](https://v2.tauri.app/security/capabilities/) permissions only in the necessary local windows. Restrict your own commands too. Strict CSP, no remote page in the main window, no shell or general file IPC. Test from a foreign window. |
| Secrets | [Windows Credential Manager](https://learn.microsoft.com/en-us/windows/win32/api/wincred/nf-wincred-credwritew), a separate identifier per profile. No reading a secret back into the UI. Mask before logging. Test all logs, errors and exports with a synthetic credential. |
| HTTP | Follow the [OWASP SSRF guide](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html). Restrict protocols and ports. Check all A and AAAA responses and also the actual connection target. Block non-public targets and metadata services. Check every redirect and do not pass credentials to a new target. A separate pinned connection for a local model. |
| Browser | Use a disposable profile without the user's cookies. Route the traffic of subrequests, downloads and other communication channels too through an enforced allowed broker, or block them. No automatic sign-in, form submission or publishing. |
| Files | A bound native selection and an immutable import copy. Check the size, MIME, extracted amount and path also after junctions. Block macros and external references. Keep an untrusted parser away from secrets. |
| Reports | Sanitise Markdown and HTML, block scripts, remote images off by default, safe external links. Export untrusted spreadsheet fields as text and prevent formulas from executing. |
| MCP | Off by default. Servers and tools allowed by the user. No automatic package retrieval. Local stdio must be run isolated with an approved program and a restricted environment. A changed schema or permission is requested again. |
| Development environment | Tests with their own profile and synthetic credentials. No real browser profile, disk data, credentials or network of the user in the offline gate. |

## Earlier tasks and test boundaries

T07 already adds pinning of the service address, separation of authorisations and a default ban on direct network traffic. T08 centralises the rules; only after that can addresses entered by the user be opened. The test broker and the temporary profile root are available only in a separately built test version. Reject compiling test functions into the release. In T24 also test the normal default path with a clean Windows user.

T15 does not wait for the model code tool of T18. Bring in the parser's low-privilege process supervisor already in T15 and test that unauthorised reading, network traffic and writing outside are blocked. T18 extends the same supervisor to model code and verifies the isolation again. The permissions of the browser and the stdio server are also checked separately. The safe default is to give earlier work stages only their own test inputs.

## Isolation of computation

Implement a local work supervisor and an [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) without network capabilities, with a separate identity and file permissions. Inputs read-only, a restricted result folder writable. Start suspended, attach to a supervised Windows Job Object and check the isolation actually achieved before the run. Limit processes, memory, execution time, disk use and output. Close inherited handles except for restricted channels. No keys, contents of the user's home directory, host database or network. Allow only checked libraries from locked environments. Check the results on the host before import.

A Job Object, venv, command filtering or a prompt alone is not a security boundary. If the isolation does not work on the Windows in question, keep the execution of model-produced code disabled, show the block and continue with other research methods. The protection tests of T18 are not acknowledged as successful with a missing environment. Test the deny paths only with your own synthetic targets. Make a separate security assessment before distribution.

Every external action needs a permission granted by the host for a specific run context. A web page can suggest a new source, but it cannot raise permissions, change the budget, read the user's files or accept its own result.
