# Optional scientific computing packages

Calculations (T18, D31) work without external libraries, using only the Python standard library (`statistics`, `decimal`, `fractions`, `random`, `json`, `csv`, SVG generation).

The laboratory (D34) additionally uses the libraries `numpy`, `scipy`, `pandas`, `scikit-learn`, `sympy`, `networkx` and `statsmodels` installed in the computer's Python. Others are not used yet. Hexell copies them and the parts they need into its own folder `laboratorio`, records the versions and renews the copy when the versions change.

The application **does not install** packages automatically from the network. The optional packages listed below can be installed separately by the user. If a package is missing, the user interface and diagnostics report its status honestly as `unavailable`.

## Python packages

| Package | Purpose |
|---|---|
| `numpy` | Numerical array and matrix computation |
| `scipy` | Optimisation, integration, distributions and tests |
| `sympy` | Symbolic algebra and equation solving |
| `pandas` | Manipulation of tabular data |
| `matplotlib` | Charts and visualisations |
| `duckdb` | Local analytical SQL engine |
| `mpmath` | Arbitrary-precision computation |
| `pint` | Checking of physical units |
| `networkx` | Graph and network analysis |
| `ortools` | Combinatorial optimisation and constraint solving |
| `statsmodels` | Statistical models and regression analysis |
| `scikit-learn` | Machine learning and cross-validation |
| `simpy` | Event-based simulation |
| `z3-solver` | SMT solver and search for counterexamples (`unknown` is not a proof) |

The user's `site-packages` directory is not given to the isolated program. A program written by the model sees only the copy made by Hexell, to which it cannot write. The installed versions are recorded in the details of every experiment.

## External tools

- **Lean 4** (`lean`): a formal proof checker. A missing binary is always marked `unavailable`, and an unfinished `sorry` proof is not accepted as a proof.
- **SageMath** (`sage`): an algebraic computing environment. An incompatible or missing installation is marked `unavailable`.
