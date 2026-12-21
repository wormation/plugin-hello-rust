# Hello World: a Wormation plugin in Rust

This template builds one WebAssembly node, **Hello World (Rust)**. It reads
items from `main`, sets `message` on each object and returns them in order on
`main`. It needs no network access, credentials or running server.

```text
Input                 Default output
{"name":"Ada"}   →    {"name":"Ada","message":"Hello Ada"}
{"id":3}         →    {"id":3,"message":"Hello world"}
```

## Build and run

Use Rust via `rustup` (CI uses 1.99.0). Install the target and component tool once:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-tools --version 1.264.0 --locked
```

Build from the repository root. This step only needs Rust and `wasm-tools`.

```sh
sh build.sh
```

To run `plugin.wasm` locally, put `wormation-server` (0.26+) on `PATH` or set
`WORMATION_SERVER` to the binary's absolute path. No database is required.

```sh
cli="${WORMATION_SERVER:-wormation-server}"
"$cli" plugin test plugin.wasm --items items.json
"$cli" plugin test plugin.wasm --items items.json --config config.json
```

The first run matches [expected.json](expected.json). The second uses
`{"greeting":"Hi"}` from [config.json](config.json). Change `Hi` to `Welcome`
and rerun the second command. Settings changes need no rebuild. Restore `Hi`
before running the checks below.

## How Wormation loads and runs the plugin

The Wormation worker runs the node inside its **plugin host**. The WebAssembly
component is the **guest**. In [src/lib.rs](src/lib.rs), `guest::export!`
exposes the three methods of the `Guest` trait. The host calls those methods
directly, so the plugin needs no `fn main()`.

The diagram follows an installed tenant package using `wormation:node@0.2.0`.
For **Hello World (Rust)**, follow **Fixed ports** and **Output** and skip
both optional host calls. The node uses the `greeting` setting to write
`message` on each item and returns `guest::main(items)`, the SDK shortcut
for output on `main`.

**The worker caches the compiled component and creates a fresh guest for each execution.**

```mermaid
sequenceDiagram
  autonumber
  box Wormation worker
    participant W as Run executor
    participant H as Plugin host
    participant G as WASM guest
  end

  W->>H: Resolve installed kinds
  opt Component missing from cache
    H-->>W: Compilation pending
    Note over W,G: The worker releases the run while the host compiles the component.
    H->>G: descriptors()
    G-->>H: Kinds, forms and ports
    W->>H: Retry after compilation
  end
  H-->>W: Node registry ready

  W->>H: Run with config and items
  Note over H,G: Create a fresh guest instance
  alt Fixed ports
    Note over H,G: Use the descriptor's output names
  else Dynamic ports
    H->>G: output_ports(kind, config)
    G-->>H: Port names
  end

  H->>G: execute(kind, ctx)
  opt Guest logs a message
    G->>H: host::log(level, message)
  end
  opt Guest requests HTTP
    G->>H: host::http_fetch(request)
    H-->>G: HTTP response or error
  end

  alt Output
    G-->>H: NodeResult::Output
    H-->>W: Validated items by port
  else Suspend
    G-->>H: NodeResult::Suspend(until)
    H-->>W: Parsed RFC 3339 deadline
    W->>H: Run again when due
    Note over H,G: Resolve ports on a fresh instance
    H->>G: execute(kind, ctx)<br/>ctx.resumed = true
  else Guest error
    G-->>H: NodeError::Config or<br/>NodeError::Execution
    H-->>W: Node error
  end
```

The `plugin test` command above runs the guest locally without a worker or
network access.

## Make your first code change

Open [src/lib.rs](src/lib.rs). The `Guest` trait defines three methods:

| Method | What to edit |
| --- | --- |
| `descriptors` | The palette entry, input and output ports, and the **Greeting** text field. |
| `output_ports` | For dynamic routing, return the ports available for the current settings. |
| `execute` | The loop that formats each message. Try adding `!` after `{name}`. |

`execute` uses `Hello` when the greeting is omitted and rejects blank or
non-string greetings. A missing, blank or non-string name becomes `world` in
the message. The original `name` and other fields stay intact.

After changing Rust, rebuild and update the expected messages in
[expected.json](expected.json) and [check.py](check.py). With Python 3.11+:

```sh
sh build.sh
python3 check.py --full
```

If you use [just](https://just.systems/), `just run` builds and runs the
configured example. `just validate` checks formatting, the component, a
temporary package and the offline HTTP example. Run `just` for all recipes.

## Create your own plugin

1. Select **Use this template** on GitHub. Give the package a new `id` in
   [manifest.toml](manifest.toml) and the same `name` in [Cargo.toml](Cargo.toml).
   Set both versions to `1.0.0`. Keep the library name `guest` for `build.sh`.
2. Replace `example.hello-rust` in `kinds` and `descriptors()` with a namespaced
   kind such as `acme.greet`. Update the display name, description and
   [icon](assets/hello.svg). Run `cargo check` to refresh `Cargo.lock` after
   renaming, then commit the lockfile.
3. Adapt the form, transform and fixtures. Keep the grants empty for an offline
   node. [SDK 0.4.0](https://github.com/wormation/plugin-sdk/releases/tag/v0.4.0)
   provides `guest` and `forms`. The default guest exports protocol `0.2.0`.
   See the [offline HTTP example](examples/README.md) for response handling.

## Package and install

Run `just package` or, for this template:

```sh
"$cli" plugin pack --manifest manifest.toml --component plugin.wasm \
  --output hello-rust-2.0.0.wormation-plugin
```

The CLI requires a fresh output path; `just package` replaces the local build
after packing succeeds. Upload the `.wormation-plugin` under
**Admin settings → Plugins**, enable it, then reload the editor and look under
**Data**. For installations requiring signatures, use the
[signing instructions](https://docs.wormation.com/wormation/latest/plugins.html).
GitHub CI checks pushes and pull requests; a `v<version>` tag matching the
manifest triggers the unsigned release workflow.

**Upgrading from 1.x:** Keep [1.4.1](https://github.com/wormation/plugin-hello-rust/tree/v1.4.1)
enabled for pinned flows. Version 2 uses `greeting` directly. It removes the
mode selector, repeat, uppercase, note, extra fields, `unnamed` output, Postman
Echo and `credentialConfigured`. Check settings, connections and downstream
expressions in a draft before switching versions.

[Plugin tutorial](https://docs.wormation.com/wormation/latest/plugin-tutorial.html) ·
[JavaScript template](https://github.com/wormation/plugin-hello-javascript) ·
[Python template](https://github.com/wormation/plugin-hello-python) ·
[Agent skills](https://github.com/wormation/agent-skills)
