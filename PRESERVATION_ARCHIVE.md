# TORUTGEN preservation archive — 2026-11-13

This repository preserves the current 0.6.0-dev.4 engine source, documentation 0.8.3,
examples/assets, test evidence and portable-package project files before local disk cleanup.
The initial main history and docs/v0.1.0 tag were recovered from the original Git bundle.
The old tag has not been moved. This archive is not a new engine release or a claim of CI success.

## Preserved material

- Current source, manifests, Cargo.lock, documentation, quality tools and examples at repository root.
- Non-executable test evidence, screenshots and fixture assets.
- Original portable project scenes, legacy prototype/license files and source rollback snapshots
  in verified ZIP parts in preserved-package/; root package reports/manifests remain historical records of November 8.

## Intentionally omitted generated files

- target/ (Rust build cache), local/ preview builds, .tools/ downloaded tool runtimes.
- dist/ compiled distributions and executable/DLL/PDB copies inside test evidence.
- Python bytecode/cache directories and credentials/private environment files.

These files can be regenerated from preserved source. Source snapshots are preserved as ZIPs
because intermediate historical source versions were not committed in the original bundle.

## Restoring the portable layout

Clone this repository into a new TORUTGEN/repository directory, then extract all independent
ZIP parts in repository/preserved-package/ into its parent TORUTGEN directory. MANIFEST.json
contains original paths, byte counts and verified SHA-256 values. Keep the Git repository in
repository/. Follow README.md and Build-Torutgen.ps1 to rebuild engine distributions.
Do not treat old PACKAGE_MANIFEST.json fields as the current GitHub import status.
