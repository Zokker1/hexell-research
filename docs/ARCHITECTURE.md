# Architecture and boundaries

The product is a local research workspace for one user. One installation can manage several studies. The user interface is in Finnish. The search language may vary with the source; the final result follows the user's language. The researcher produces evidence and solutions. Free control of the user's computer is not part of the product.

## Target tree

~~~text
Cargo.toml, Cargo.lock, rust-toolchain.toml
apps/desktop/             package.json, package-lock.json, src/, src-tauri/
crates/core/              types, decisions, validation and a pure state machine
crates/engine/            division of work, per-run controller, clocks and ports
crates/storage/           SQLite, file contents, migrations and recovery
crates/policy/            permissions and admission of resources
crates/providers/         adapters, metering, key references
crates/tools/             registry, search, reading and connectors
crates/sandbox/           supervision of isolated work
crates/experiments/       experiments, inputs and repeats
crates/reports/           report versions, local compilation and export
workers/                  separate Python, document and browser processes
contracts/                message examples and later generated schemas
acceptance/               Python adapters, public/synthetic material
benchmarks/               benchmark driver and separate evaluation material
~~~

Create the modules only in their own task. The Tauri host assembles the dependencies. React does not connect directly to the database, model service or file system. Core knows no Tauri, HTTP or SQLite types. Engine uses the ports Clock, Store, Model, Tool, Policy and Reporter. The adapters implement the ports. Avoid circular crate dependencies. Make typed errors and translate user messages only in the presentation layer.

## First launch

Check the [Tauri prerequisites for Windows](https://v2.tauri.app/start/prerequisites/), the MSVC tools and WebView2. Use stable Rust and a suitable Node version, with npm as the package manager. Record the tested versions and exact commands. Create the Tauri 2 project with the name Hexell Research and the identifier fi.hexel.research. Tauri CLI as a local development dependency. Use Vite, React and strict TypeScript. Connect the IPC version query before other UI work. Target commands from the root:

~~~powershell
npm.cmd --prefix apps/desktop ci
npm.cmd --prefix apps/desktop run tauri dev
cargo test --workspace --locked
npm.cmd --prefix apps/desktop run check
npm.cmd --prefix apps/desktop run build
npm.cmd --prefix apps/desktop run tauri build
~~~

In the root Cargo workspace use the members apps/desktop/src-tauri and crates/* only for crates that exist. Name the core package hexel-core so that it does not shadow Rust's core library. Test the Rust ports first with the app_info version in T01, with opening the state in T02 and with a deterministic run in T03. Pack the Vite dist into the debug window under test with the command npm.cmd --prefix apps/desktop run tauri build -- --debug --no-bundle. Verify that the chosen CLI version supports it before locking. Do not leave tests dependent on a separately started development server.

Implement the npm scripts yourself. Install the dependencies before the offline gate. The tests must not require an existing user profile. Ship only the necessary runtimes, not the developer's Python paths.

## Run model

One Rust host per profile, a separate controller per run, Tokio jobs and one serialised SQLite writer. Reserve a queue of its own for control commands. Short transactions, no network request inside a lock. CPU and file work off the user interface thread. Execute work only after a persistent reservation. The user interface reattaches by taking a state snapshot and then the missing events.

Closing the window during active work offers minimising to the notification area or a saving pause. Quitting the application stops the local jobs. No hidden service. At launch, show the studies to be recovered before paid traffic continues. Reserve disk space for the local report. Do not promise saving during a disk error.
