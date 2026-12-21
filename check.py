"""Test Hello locally using the same Wormation CLI that packs the upload."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--full", action="store_true", help="Check additional input and config cases")
args = parser.parse_args()
cli = [os.getenv("WORMATION_SERVER", "wormation-server"), "plugin"]


def test(artifact, items="items.json", config=None):
    """Run the actual WASM. The CLI may print log lines before its JSON result."""
    command = [*cli, "test", artifact, "--items", items]
    if config:
        command.extend(["--config", config])
    output = subprocess.check_output(command, text=True)
    lines = output.splitlines(keepends=True)
    start = next(i for i, line in enumerate(lines) if line.lstrip().startswith("{"))
    return json.loads("".join(lines[start:]))


# The component and the packaged node should produce identical results.
with tempfile.TemporaryDirectory() as tmp:
    bundle = Path(tmp) / "hello.wormation-plugin"
    subprocess.run(
        [*cli, "pack", "--manifest", "manifest.toml", "--component", "plugin.wasm", "--output", bundle],
        check=True,
    )
    manifest = json.loads(bundle.read_text())["manifest"]
    if manifest.get("icon", "").startswith("plugin:"):
        icon = manifest["icon"].removeprefix("plugin:")
        assert manifest["icons"][icon].startswith("<svg")
    assert not manifest.get("hosts") and not manifest.get("http_credential")

    expected = json.loads(Path("expected.json").read_text())
    for artifact in ("plugin.wasm", bundle):
        assert test(artifact) == expected
        assert test(artifact, config="config.json") == {"main": [
            {"name": "Ada", "message": "Hi Ada"},
            {"name": "Lin", "id": 2, "message": "Hi Lin"},
            {"id": 3, "message": "Hi world"},
        ]}

    # A missing greeting uses the default. An explicit invalid value must fail.
    full = args.full or os.getenv("CHECK_FULL") == "1"
    config = Path(tmp) / "invalid.json"
    for value in (["   ", 42, None, False] if full else ["   "]):
        config.write_text(json.dumps({"greeting": value}))
        result = subprocess.run(
            [*cli, "test", bundle, "--items", "items.json", "--config", config],
            capture_output=True, text=True,
        )
        assert result.returncode != 0 and "greeting must be a non-empty string" in result.stderr, result

    if full:
        items = Path(tmp) / "items.json"
        items.write_text("[]")
        assert test(bundle, items) == {"main": []}
        items.write_text('[{"name":"  "},{"name":" Ada ","message":"old"}]')
        assert test(bundle, items) == {"main": [
            {"name": "  ", "message": "Hello world"},
            {"name": " Ada ", "message": "Hello Ada"},
        ]}

# The separate HTTP example uses local fixtures and never contacts a service.
subprocess.run(["cargo", "test", "--locked", "--example", "http_items"], check=True)
print("All plugin checks passed.")
