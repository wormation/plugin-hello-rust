# List all available recipes.
default:
    just --list

# Prefer an explicit CLI path, then PATH, then a local Wormation checkout.
export WORMATION_SERVER := env('WORMATION_SERVER', ```
    command -v wormation-server ||
    command -v ../wormation/target/debug/wormation-server ||
    command -v ../../wormation/target/debug/wormation-server ||
    echo wormation-server
    ```)

# Build plugin.wasm.
build:
    sh build.sh

# Run the example with the greeting in config.json and print the output.
run: build
    "$WORMATION_SERVER" plugin test plugin.wasm --items items.json --config config.json

# Build a versioned package for tenant upload.
package: build
    #!/bin/sh
    set -eu
    # Derive the filename from the manifest so renaming the plugin also updates it.
    bundle=$(python3 -c 'import tomllib; print("{id}-{version}.wormation-plugin".format(**tomllib.load(open("manifest.toml", "rb"))))')
    # The packer needs a fresh path. Replace the local build only after success.
    out=$(mktemp -d .pack.XXXXXX)
    trap 'rm -rf "$out"' EXIT
    "$WORMATION_SERVER" plugin pack --manifest manifest.toml --component plugin.wasm --output "$out/$bundle"
    mv "$out/$bundle" "./$bundle"
    echo "Created $bundle"

# Build and test the component and a temporary package.
test: build
    python3 check.py

# Check Rust formatting and run the full suite, including empty input.
validate: build
    cargo fmt --all -- --check
    python3 check.py --full
