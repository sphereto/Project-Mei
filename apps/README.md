# apps/

`stage/`: the Tauri application. Today it is the transparent Stage window (Slice 1). `src-tauri/` is Rust glue
(window, cursor thread, tray); it is its own Cargo workspace so engine CI needs no webkit or Windows SDK.
The Companion window arrives with Slice 4. See `docs/slices/slice-01-she-appears.md`.
