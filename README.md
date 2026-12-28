<img src="apps/desktop/brand/mark.svg" width="72" alt="">

# Hexell Research

A desktop research agent for Windows. You ask a question and set a spending limit. Hexell searches the web and open scientific databases, reads the sources, checks its own claims against them, and writes a cited report. Your studies stay on your computer.

**Status: alpha (0.1.0).** It works end to end, but it is unsigned, quality has only been measured on a few questions, and you have to build it from source. The interface and the reports are available in English and Finnish.

![The start page: the question, the depth with a price estimate, the options and the consent text](docs/images/new-study.png)

## What it does

| Mode | Result |
|---|---|
| **Deep research** | Splits the topic into themes, reads about 12–90 sources (or continues until nothing new is found) and writes a report of up to about 50 pages. |
| **Analyse sources** | Compares about 10 sources, or only the pages you give. |
| **Summarise or rewrite** | Works from the addresses you paste in. |
| **Invent something new** | Develops a new method, looks for earlier versions of it, and tests it against a simpler alternative. |
| **Custom** | You switch each source and tool on or off. It can also run without any sources. |

Reports can be saved as PDF, Word, Markdown, HTML, Excel, CSV or JSON.

![A finished report with the sources next to each paragraph](docs/images/report.png)

*The start page is shown with a made-up question. The report is a real one: [Microplastics in drinking water](docs/examples/microplastics-in-drinking-water.md).*

## Example report

[**How much microplastic is there in drinking water, and what is known about its effects on human health?**](docs/examples/microplastics-in-drinking-water.md) Hexell read 36 sources in 67 minutes with a free model, so the report cost nothing. The text is unedited. A note at the top lists the mistakes found when it was checked. This was the fourth attempt: the first three were rejected and led to fixes in the program, so it shows what Hexell can do, not what every run gives.

## How it tries to stay honest

- **Every note points to a passage.** A note stores a short quote, the paragraph number and a hash of the page version. A separate review step judges whether the passage supports the claim, and the report is written from the checked notes.
- **It looks for evidence against itself.** Before writing, it picks out the claims the answer rests on and searches for sources that contradict them.
- **Retracted papers are dropped.** Publications are checked in Crossref before the report is written.
- **Calculations are done twice.** A second request solves the same problem without seeing the first solution. The result is used only if the two agree.
- **Experiments state their criteria first.** The model records what would support or refute the hypothesis before the program runs.
- **Model-written code is isolated.** It runs in a Windows AppContainer and a Job Object, with no network and no access to your files.
- **Spending is reserved before a request is sent.** A request that does not fit the limit is not sent. If the connection breaks and the cost is unclear, a paid request is not silently repeated.

By default the reviewer is the same model in a separate request. You can choose a different model for it in the settings.

## Measured quality

Four questions, one run each, with the same model (`deepseek-flash`) answering directly and through Hexell:

| | Direct answer | Hexell | Hexell after a search fix |
|---|---|---|---|
| Sampled claims fully supported by the cited source | 17/32 | 25/32 | 24/32 |
| Key points covered | 20.5/24 | 18/24 | 19/24 |
| Factual errors found (serious) | 9 (6) | 4 (3) | 3 (0) |
| Cost of all four answers | $0.09 | $1.72 | $1.70 |

Hexell was more faithful to its sources. The direct answer covered slightly more, was much cheaper and took minutes instead of about half an hour. The sample is too small for firm conclusions, and the grading was done by an AI assistant that knew which system wrote which answer. [Method, results and limitations](benchmarks/live/RESULTS.md).

## Known limitations

- It misses some of the central papers of a field, mainly because the search does not find them.
- Citations can point to the wrong source, especially with small or free models. Check anything important.
- Superscripts can be lost when a page is read, so 10⁸ may appear as 108.
- A 16-question benchmark is locked, but its first full run stalled and has not been completed.
- It has not been tested on a clean Windows installation. There is no signed installer.
- Reports on health topics do not replace a doctor or a pharmacist.

## Build and run

You need Windows 11 x64, [Rust](https://rustup.rs) (the version is pinned in `rust-toolchain.toml`), the Visual Studio C++ build tools with the Windows SDK, Node.js and the WebView2 runtime. In PowerShell, from the root of the repository:

~~~powershell
npm.cmd --prefix apps/desktop ci
npm.cmd --prefix apps/desktop run build
cargo build --release --locked -p hexel-research --features custom-protocol
.\target\release\hexel-research.exe
~~~

`Start-Hexell.bat` does the same and starts the app. (Some internal names use the older spelling "hexel".)

To try it without any keys, open **Settings → Other features and testing** and start the demo. A real study needs:

- **A model:** a key for DeepSeek, OpenAI, Anthropic, Gemini, Mistral or OpenRouter, or a local model in Ollama or LM Studio. OpenRouter also has free models, but their providers may store what you send.
- **Web search (optional):** a key for Brave Search (paid) or Tavily (1,000 free searches a month, no payment card). Tavily support is new and has not yet been tried in a real study. OpenAlex, Europe PMC, arXiv, ClinicalTrials.gov, openFDA and NIH DSLD are free and need no key.
- **Calculations and experiments (optional):** Python 3.10 or newer. Experiments can use NumPy, SciPy, pandas, scikit-learn, SymPy, NetworkX and statsmodels if they are installed.

Keys are kept in the Windows Credential Manager. The question and the source texts go to the model service you choose, and the search terms go to the search services you leave switched on. The start page lists the recipients before you begin.

## Code

| Folder | Contents |
|---|---|
| `apps/desktop` | Tauri 2 app, React and TypeScript interface, interface tests |
| `crates/engine` | The research process: planning, reading, checking, calculation, experiments and writing |
| `crates/core`, `crates/storage` | State machine, SQLite storage, spending records |
| `crates/providers`, `crates/tools`, `crates/policy` | Model services, search and databases, network rules |
| `crates/reports` | PDF, Word, Excel, HTML and other exports |
| `crates/sandbox`, `workers` | Isolated processes for files and model-written code |
| `benchmarks/live` | Quality benchmark |

~~~powershell
cargo test --workspace --locked
npm.cmd --prefix apps/desktop run check
~~~

See also the [design documents](docs/INDEX.md) and the [user guide](docs/user/USER_GUIDE.md). Some Finnish remains in the code on purpose: the Finnish interface texts, the prompts and reports for Finnish studies, and the tests that check them. The recorded benchmark questions, answers and data files are also kept in their original language, with a [glossary](benchmarks/live/README.md#glossary-of-the-saved-files). The project is developed with AI coding assistants: `AGENTS.md`, `START_HERE.md`, `CURRENT.md` and `tasks/` are their instructions and working notes, and `scripts/gate.py` runs the acceptance tests.

## License

[MIT](LICENSE). The dependencies have their own [licenses](docs/user/LICENSES.md).
