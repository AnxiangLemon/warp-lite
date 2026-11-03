#!/usr/bin/env python3
"""Generate Cargo and bundled-resource license notices for a Lite package."""

import argparse
import json
from pathlib import Path
import subprocess
import tempfile


ADDITIONAL_LICENSES = [
    ("Warp Lite and local AGPL components", "AGPL-3.0-only", "LICENSE-AGPL"),
    ("Alacritty", "Apache-2.0", "crates/warp_terminal/src/model/LICENSE-ALACRITTY"),
    ("Hack Font", "MIT", "app/assets/bundled/fonts/hack/LICENSE.md"),
    ("Roboto Font", "OFL-1.1", "app/assets/bundled/fonts/roboto/LICENSE.txt"),
    ("bash-preexec", "MIT", "app/assets/bundled/bootstrap/bash-preexec-LICENSE.md"),
    ("rudder-sdk-rust", "MIT", "app/src/server/telemetry/LICENSE-RUDDER-SDK-RUST.txt"),
    ("Windows Terminal / OpenConsole / ConPTY", "MIT", "app/assets/windows/LICENSE-WINDOWS-TERMINAL"),
    ("DirectX Shader Compiler", "NCSA", "app/assets/windows/LICENSE-DXC"),
    ("GitHub Desktop", "MIT", "app/src/code_review/GITHUB-DESKTOP-LICENSE"),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="destination THIRD_PARTY_LICENSES.txt")
    parser.add_argument("--target", help="Cargo target triple (defaults to the Rust host)")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    output = args.output.resolve()
    target = args.target
    if not target:
        version = subprocess.run(
            ["rustc", "-vV"], cwd=root, check=True, capture_output=True, text=True,
        )
        target = next(line.removeprefix("host: ") for line in version.stdout.splitlines()
                      if line.startswith("host: "))
    targets = subprocess.run(
        ["rustc", "--print", "target-list"], cwd=root, check=True, capture_output=True, text=True,
    )
    if target not in targets.stdout.splitlines():
        parser.error(f"Unknown Rust target: {target}")
    notices = [
        f"\n{name} ({license_id})\n{'-' * 80}\n"
        f"{(root / path).read_text(encoding='utf-8')}\n"
        for name, license_id, path in ADDITIONAL_LICENSES
    ]
    ledger = json.loads((root / "vendor" / "sources.json").read_text(encoding="utf-8"))
    notices.append("\nLocal source package declarations (all vendored packages)\n" + "-" * 80 + "\n")
    notices.extend(
        f"{package['name']} {package['version']}: {package['license']}\n"
        f"Source: {package['source']}\n\n"
        for package in ledger["packages"]
    )
    output.parent.mkdir(parents=True, exist_ok=True)
    # Keep a previous complete notice intact if cargo-about fails.
    with tempfile.TemporaryDirectory(prefix="lite-licenses-", dir=output.parent) as directory:
        generated = Path(directory) / output.name
        subprocess.run(
            [
                "cargo", "about", "generate", "--locked", "--fail",
                "--no-default-features", "--features", "warp_lite", "--target", target,
                "--manifest-path", str(root / "app" / "Cargo.toml"),
                "-c", str(root / "about.toml"), "-o", str(generated),
                str(root / "about.hbs"),
            ],
            cwd=root,
            check=True,
        )
        with generated.open("a", encoding="utf-8", newline="\n") as file:
            file.writelines(notices)
        generated.replace(output)
    print(f"Generated {output}")


if __name__ == "__main__":
    main()
