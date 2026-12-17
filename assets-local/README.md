# assets-local (git-ignored)

Put local-only assets here: your development VRM, FBX, textures, Blender files.

- Nothing in this folder is committed (see `.gitignore`).
- Keep a checksum manifest of what is here in `docs/measurements/asset-ledger.md` (names, SHA-256, source,
  license summary), not the files themselves.
- Never upload these files to GitHub, CI artifacts, or cloud storage (ADR-0031).
