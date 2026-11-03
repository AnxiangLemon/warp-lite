# Windows Lite tooling

- `bootstrap.ps1` installs the local Rust/MSVC toolchain.
- `install_build_deps.ps1` delegates to bootstrap.
- `../run-lite.ps1` builds and runs Lite.
- `../package-lite.ps1` creates the portable Lite package.
- `../generate-third-party-licenses.py` generates dependency and resource notices.

See [development instructions](../../docs/development.md) for verification commands.
