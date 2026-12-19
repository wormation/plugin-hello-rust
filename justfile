# List all available recipes.
default:
    just --list

export WORMATION_SERVER := env('WORMATION_SERVER', `command -v wormation-server || echo ../wormation/target/debug/wormation-server`)

# Build plugin.wasm.
build:
    sh build.sh

# Build a versioned package for tenant upload.
package: build
    #!/bin/sh
    set -eu
    bundle=$(python3 -c 'import tomllib; print("{id}-{version}.wormation-plugin".format(**tomllib.load(open("manifest.toml", "rb"))))')
    out=$(mktemp -d .pack.XXXXXX)
    trap 'rm -rf "$out"' EXIT
    "$WORMATION_SERVER" plugin pack --manifest manifest.toml --component plugin.wasm --output "$out/$bundle"
    mv "$out/$bundle" "./$bundle"
    echo "Created $bundle"

# Build and test the component and a temporary package.
test: build
    python3 check.py

# Run the full suite, including extra invalid configuration cases.
validate: build
    python3 check.py --full
