# Hexell Research 0.1.0 — Release notes

- **Status**: Unsigned Windows x64 alpha version (`signed: false`).
- **Targets**: `x86_64-pc-windows-msvc`, requires the WebView2 Runtime.
- **Tested without a network**: Acceptance series T01–T24 (88 acceptance tests).
- **Tried with real services**:
  - Whole studies with DeepSeek and with OpenRouter models, including a free model. The runs lasted from about 20 minutes to a little over an hour.
  - The science and health databases OpenAlex, Europe PMC, arXiv (through DataCite) and ClinicalTrials.gov.
  - Quality has been measured with only four questions, and the evaluator was an AI assistant.
- **Not tried systematically**:
  - The model services OpenAI, Anthropic, Gemini and Mistral, and local models.
  - Lean 4 and SageMath.
  - Installation on a clean Windows. There is no NSIS or MSI installation package and no code signing.
  - Writing an interrupted report to the end with a real model.
- **Recovery**: Installation and upgrade do not modify or delete an existing `library.sqlite` database. Removal (`uninstall.ps1`) keeps the user's data unless there is a separate `-PurgeData` confirmation.
