# The next model's first minutes

1. Read [AGENTS.md](AGENTS.md) if you have not already. Check [CURRENT.md](CURRENT.md) and the present local files. The work does not require a Git service.
2. Run `python scripts/gate.py check` and `python scripts/gate.py status`. The first time, also run `python scripts/selftest.py`. Use Python 3.12. If Python is not found, try `py -3.12`. Do not start a paid study.
3. Read [practical progress](docs/EXECUTION.md), especially in T01 and when recovering from an error. Open the [task order](ROADMAP.md) and the card indicated by the status. The first is [T01](tasks/T01.md). If the earlier evidence became outdated and the work is unfinished, look at CURRENT first. Cards passed in the past are tested again along with the next gate. Fix an earlier regression before moving on.
4. Read the [evidence instructions](docs/EVIDENCE.md) and the short documents required by the card. Make the missing implementations. Move to the next task only after passing.
5. When the context is running out, condense only what changed, which test failed, which decision was made and what is done next. Keep this in [CURRENT](CURRENT.md). Trust repeatable results.

**The first development goal** is a Windows window that starts and whose user interface fetches the version of the application through a real Rust command. Start by checking the environment and WebView2. Leave cloud services for later. In the T06 demo the user interface must already work without a network too.
