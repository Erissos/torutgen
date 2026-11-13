# Original portable-package assets

The ZIP parts preserve project scenes/assets, legacy prototypes and licenses, source rollback
snapshots, non-executable package evidence, captures and original root package metadata.
Each part is an independent ZIP with original package-relative paths. MANIFEST.json records
the SHA-256 and byte count of every preserved original file; all ZIP contents were checked.

To restore the old layout, clone the Git repository into TORUTGEN/repository and extract every
part ZIP into the parent TORUTGEN directory. Source is already in repository. Compiled dist
packages, tool downloads and Rust target caches are intentionally regenerated from source.
Original package reports refer to the November 8 state and are retained as historical records.
