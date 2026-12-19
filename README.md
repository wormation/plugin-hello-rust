# Hello World Wormation plugin (Rust)

A standalone **Rust** example and GitHub Template repository for building custom
[Wormation](https://docs.wormation.com/) WebAssembly workflow nodes.

Other languages:
[JavaScript](https://github.com/wormation/plugin-hello-javascript) ·
[Python](https://github.com/wormation/plugin-hello-python)

[Wormation documentation](https://docs.wormation.com/) ·
[WASM plugin guide](https://docs.wormation.com/wormation/latest/plugins.html) ·
[Build your first plugin](https://docs.wormation.com/wormation/latest/plugin-tutorial.html) ·
[Wormation Agent Skills](https://github.com/wormation/agent-skills)

## What this example demonstrates

- **Host-rendered editor fields:** `select` (`mode`), conditional `string`
  (`greeting` with `showIf`), `text` (`note`), `number` (`repeat`, `1..=5`),
  `boolean` (`uppercase`, `splitUnnamed`, `callPostmanEcho`), and `keyValue`
  (`extraFields`), plus Wormation runtime expressions (`{{ $json.* }}`).
  `src/lib.rs` builds the form with `wormation_plugin_sdk::forms::Field`
  and validates its descriptor with `forms::schema`.
- **Dynamic output ports:** `output_ports` returns `["main"]` by default and
  `["main", "unnamed"]` when **Route unnamed items separately** is enabled.
- **Host logging:** `host::log` emits structured info logs during execution.
- **Package and node icons:** `manifest.toml` declares `assets/hello.svg`
  under `[icons]` and uses it as the package icon (`icon = "plugin:hello"`);
  the node selects the same icon with `plugin:hello` in its descriptor. The
  Plugins page, the palette and the canvas show it (Wormation v0.20.0+).
- **Postman Echo & dummy HTTP credential:** `manifest.toml` requests
  `hosts = ["postman-echo.com"]` and `http_credential = true`. The node works
  offline with zero grants approved; approving those capabilities enables the
  host-injected **HTTP credential** picker and lets the optional **Send to
  Postman Echo** toggle call `POST https://postman-echo.com/post` with
  worker-side credential injection and automatic secret redaction.

## Try the prebuilt release

1. Download `hello-rust-1.4.0.wormation-plugin` from
   [GitHub Releases](https://github.com/wormation/plugin-hello-rust/releases).
2. In your Wormation tenant, open **Admin settings → Plugins → Upload package**
   and select the `.wormation-plugin` file (not a raw `.wasm` file).
3. Open **Manage capabilities** on the uploaded version:
   - For offline transforms only, leave host and credential grants unchecked
     and select **Enable**.
   - To try Postman Echo with a dummy credential, approve `postman-echo.com`
     and **HTTP credential**, then select **Enable**.
4. Open or reload the flow editor and add **Hello World (Rust)** after
   **Start**.

### Try Postman Echo with a dummy HTTP credential

1. Under **Credentials**, create an **HTTP Bearer** (or **HTTP Header** /
   **HTTP Basic**) credential for origin `https://postman-echo.com` with any
   dummy token such as `demo-secret-token`.
2. In **Admin settings → Plugins → Manage capabilities**, ensure both
   `postman-echo.com` and **HTTP credential** are approved for `hello-rust`.
3. On the **Hello World (Rust)** node, select your dummy credential in the
   host-injected **HTTP credential** picker and turn on **Send to Postman Echo**.
4. Execute with `[{"name":"Ada"}]`. Inspect the output's `echo` object:
   `echo.status` is `200`, `echo.data` echoes the formatted greeting, and
   `echo.headers` shows that Wormation's worker redacted the dummy token before
   returning the response to the WASM guest.

## Start your own plugin from this template

Click **Use this template** on GitHub to create your own repository, then
update these identifiers together before your first release:

1. Replace `hello-rust` in `manifest.toml` (`id`) and `Cargo.toml` (`package.name`).
   Keep `[lib] name = "guest"` unless you also update `build.sh`.
2. Replace `example.hello-rust` with your own namespace (for example
   `acme.format`) in both `manifest.toml` (`kinds`) and `src/lib.rs`
   (`descriptors()`). Avoid reserved namespaces (`core`, `trigger`, `ai`,
   `vector`, `tenantpkg`, `integration`).
3. Update `display_name`, `description`, `config_schema`, and `execute` in
   `src/lib.rs`, and update `items.json`, `config.json`, `expected.json`, and
   `check.py`.
4. If your plugin needs no outbound HTTP calls or credentials, set `hosts = []`
   and `http_credential = false` in `manifest.toml` and remove the Postman Echo
   helper.
5. Reset `version = "1.0.0"` in `manifest.toml` and `Cargo.toml`.
6. Replace `assets/hello.svg` with your own plain SVG icon, or remove `icon`
   and `[icons]` from `manifest.toml` and use a built-in icon name such as
   `message-square` in the descriptor.

## Try the optional 0.3 clock

With an extended host and SDK 0.3.0, build `examples/clock.rs` separately.
It returns host UTC milliseconds for each input with its original index.
Keep `clock.toml` in sync with the descriptor. The default Hello build uses
the 0.2 world and remains the release target.

```sh
cargo build --locked --example clock --features clock --target wasm32-unknown-unknown --release
wasm-tools component new target/wasm32-unknown-unknown/release/examples/clock.wasm -o clock.wasm
"$WORMATION_SERVER" plugin pack --manifest clock.toml --component clock.wasm --output clock.wormation-plugin
"$WORMATION_SERVER" plugin test clock.wormation-plugin --items items.json
```

## Release on GitHub without a local compiler

This repository includes `.github/workflows/ci.yml` (read-only checks on
pushes and pull requests) and `.github/workflows/release.yml` (tag-triggered
releases via [wormation/plugin-release-action](https://github.com/wormation/plugin-release-action)).

```sh
git tag v1.0.0
git push origin v1.0.0
```

The tag must match `v<version>` from `manifest.toml` (canonical SemVer without
build metadata; a suffix such as `-rc.1` marks a GitHub prerelease). Check the
Actions job summary for the release link and SHA-256 hashes. Add the
`wormation-plugin` repository topic under **About** for public discovery.
Private repositories stay private; share their `.wormation-plugin` asset
manually. For signature-required installations, use a separate trusted signing
pipeline instead of unsigned GitHub releases.

## Build, test and pack locally

With [just](https://just.systems/), run `just package` to build and write
`<id>-<version>.wormation-plugin` in the repository root using `manifest.toml`.
Run `just build` for WASM only, `just test` for standard checks, or
`just validate` for the full suite. Run `just` to list recipes.
The recipes look for `WORMATION_SERVER`, then `wormation-server` on `PATH`,
then `../wormation/target/debug/wormation-server`.

Cargo pins [Wormation SDK 0.3.0](https://github.com/wormation/plugin-sdk/tree/v0.3.0)
with `guest` and `forms` enabled. Keep `Cargo.lock` in sync when upgrading the SDK.

Prerequisites: Rust 1.99 with `rustup target add wasm32-unknown-unknown`,
`cargo install wasm-tools --version 1.264.0 --locked`, Python 3.11+, and
`wormation-server` on `PATH` (or `WORMATION_SERVER=/abs/path/to/wormation-server`).
Use a packer, CI verifier and runtime supporting `wormation:node@0.2.0`.

Package and node icons need Wormation v0.20.0 or later on the packer,
servers and workers; older versions reject `icon` and `[icons]`.

```sh
sh build.sh
python3 check.py
```

`build.sh` compiles the Rust `cdylib` and converts it into the WebAssembly
component `plugin.wasm`. `check.py` verifies both `plugin.wasm` and a temporary
package offline (defaults, rich fields, dynamic ports, hidden field handling,
invalid configs, and denied HTTP). To create a distributable package:

```sh
cli="${WORMATION_SERVER:-wormation-server}"
"$cli" plugin pack \
  --manifest manifest.toml \
  --component plugin.wasm \
  --output hello-rust-1.4.0.wormation-plugin

"$cli" plugin test hello-rust-1.4.0.wormation-plugin \
  --items items.json \
  --config config.json
```

- **Signing:** Add `--signing-key /path/to/ed25519-seed` if your Wormation
  instance sets `WORMATION_PLUGIN_SIGNING_KEY`. Never commit private seeds.
- **Upgrades:** Installed versions are immutable and saved nodes stay pinned to
  their version and component SHA-256. Bump `version` in `manifest.toml`,
  rebuild, upload, and replace the node in a draft before retiring old versions.
- **Directory installation:** To share the node across all tenants without a
  manifest, place `plugin.wasm` in `WORMATION_PLUGIN_DIR` on the server and
  every worker (and set `WORMATION_PLUGIN_HTTP_ALLOW=example.hello-rust=postman-echo.com`
  if enabling Postman Echo) and restart them.
