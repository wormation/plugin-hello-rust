"""Verify the built component and a temporary bundle against the Wormation host CLI."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--full", action="store_true", help="Run additional negative config checks")
args = parser.parse_args()

subprocess.run(["cargo", "test", "--locked", "--example", "http_items"], check=True)

cli = [os.getenv("WORMATION_SERVER", "wormation-server"), "plugin"]
component = Path("plugin.wasm")
print("SHA256", hashlib.sha256(component.read_bytes()).hexdigest())

expected_default = json.loads(Path("expected.json").read_text())
expected_rich = {
    "main": [
        {
            "name": "Ada",
            "message": "HI ADA, HI ADA",
            "credentialConfigured": False,
            "note": "Demo note",
            "extras": {"source": "hello-plugin"},
        },
        {
            "name": "Lin",
            "id": 2,
            "message": "HI LIN, HI LIN",
            "credentialConfigured": False,
            "note": "Demo note",
            "extras": {"source": "hello-plugin"},
        },
    ],
    "unnamed": [
        {
            "id": 3,
            "message": "HI WORLD, HI WORLD",
            "credentialConfigured": False,
            "note": "Demo note",
            "extras": {"source": "hello-plugin"},
        },
    ],
}


def parse_cli_json(raw: str):
    """Parse JSON payload from wormation-server plugin test output (which may start with host log lines)."""
    for line in raw.splitlines(keepends=True):
        if line.lstrip().startswith("{"):
            return json.loads(raw)
        raw = raw[len(line):]
    raise ValueError("Missing JSON result from wormation-server plugin test")


with tempfile.TemporaryDirectory() as tmp:
    tmp_path = Path(tmp)
    bundle = tmp_path / "test.wormation-plugin"
    subprocess.run(
        [*cli, "pack", "--manifest", "manifest.toml", "--component", component, "--output", bundle],
        check=True,
    )
    # A `plugin:` package icon must be embedded as SVG markup, never a path.
    manifest = json.loads(bundle.read_text())["manifest"]
    if manifest.get("icon", "").startswith("plugin:"):
        name = manifest["icon"].removeprefix("plugin:")
        assert manifest["icons"][name].startswith("<svg"), manifest["icons"]

    def write_json(name, value):
        path = tmp_path / name
        path.write_text(json.dumps(value))
        return path

    stale_hidden = write_json("stale.json", {"mode": "standard", "greeting": "Ignored", "uppercase": False})
    many_items = write_json("many_items.json", [{"name": f"User{i}"} for i in range(11)])
    echo_cfg = write_json("echo.json", {"callPostmanEcho": True})
    blank_greeting = write_json("blank_greeting.json", {"mode": "custom", "greeting": "   "})
    repeat_high = write_json("repeat_high.json", {"repeat": 6})

    success_cases = [
        (component, "items.json", [], expected_default),
        (bundle, "items.json", [], expected_default),
        (bundle, "items.json", ["--config", "config.json"], expected_rich),
        (component, "items.json", ["--config", stale_hidden], expected_default),
    ]
    error_cases = [
        (component, "items.json", ["--config", blank_greeting], "greeting must be a non-empty string"),
        (component, "items.json", ["--config", repeat_high], "repeat must be an integer between 1 and 5"),
        (component, many_items, ["--config", echo_cfg], "callPostmanEcho supports at most 10 items per run"),
        (bundle, "items.json", ["--config", echo_cfg], "plugin HTTP target is not allowed"),
    ]
    if args.full or os.getenv("CHECK_FULL") == "1":
        extra_invalid = [
            ("num_greeting.json", {"mode": "custom", "greeting": 42}, "greeting must be a non-empty string"),
            ("repeat_low.json", {"repeat": 0}, "repeat must be an integer between 1 and 5"),
            ("bad_bool.json", {"uppercase": "yes"}, "uppercase must be a boolean"),
            ("bad_mode.json", {"mode": "bogus"}, "mode must be 'standard' or 'custom'"),
            ("bad_extras.json", {"extraFields": [{"name": 123, "value": "x"}]}, "extraFields must be an array"),
        ]
        for filename, cfg, err in extra_invalid:
            error_cases.append((component, "items.json", ["--config", write_json(filename, cfg)], err))

    def run_success(case):
        artifact, items_file, extra_args, expected = case
        raw = subprocess.check_output([*cli, "test", artifact, "--items", items_file, *extra_args], text=True)
        assert "Processing 3 item(s)" in raw and "postman_echo=false" in raw, raw
        result = parse_cli_json(raw)
        assert result == expected, (artifact, extra_args, result)

    def run_error(case):
        artifact, items_file, extra_args, expected_err = case
        proc = subprocess.run(
            [*cli, "test", artifact, "--items", items_file, *extra_args],
            capture_output=True,
            text=True,
        )
        assert proc.returncode != 0 and expected_err in proc.stderr, (artifact, extra_args, proc)

    workers = min(4, os.cpu_count() or 2)
    with ThreadPoolExecutor(max_workers=workers) as pool:
        futures = [pool.submit(run_success, c) for c in success_cases]
        futures += [pool.submit(run_error, c) for c in error_cases]
        for future in futures:
            future.result()

print("All plugin checks passed.")
