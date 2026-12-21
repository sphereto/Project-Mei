# Slice 4e: AI settings panel and the API key

Status: built and verified on Linux (unit tests; the real app driven under a virtual display, including saving through
the panel and chatting with the saved settings). The **Windows Credential Manager code is type-checked and linted
against the real `windows-sys` definitions but has never been run**. Not run on Windows.

You no longer need environment variables. In the chat window, **AI settings** (top right) opens a panel.

## The panel

- **Service**: Off (her own words only), Anthropic, or OpenAI-style (including local servers like Ollama).
- **Model**, **Server address**, **API key**, **Monthly cap**, and the two **prices** (blank means the default; see 4d
  for the placeholder prices).
- **Save** checks the whole combination first, exactly as start-up would, and shows the reason in plain words if it would
  not work ("The API key is required for anthropic"). Nothing is saved, and no key stored, unless it is valid. On
  success the engine switches provider immediately: no restart, and the footer updates.
- **Forget key** removes the stored key.
- The key box is write-only: the page can send a new key and learn whether one is stored, but it is never sent back.
  The line under it says where the key goes.

## Where things are kept

- Choices go in `settings.json` in her data folder (atomic writes; a damaged or foreign file is moved aside to `.bad`).
  It never contains the key, and a test pins that.
- The key goes to **Windows Credential Manager** (a generic credential named `DesktopCompanion/api-key`), encrypted for the signed-in user. On other systems (Linux development) there is no such store,
  so the key is held in memory until she quits, and the panel says so.
- Environment variables (`COMPANION_*`) still work and **override** the saved settings, which keeps test runs
  predictable. The panel notes when they are in force. A fixed-seed development run reads and writes no settings unless
  `COMPANION_DATA_DIR` names a folder.

## How it is built

- `provider::settings`: the `Settings` type, `to_vars` (settings become the same variables `setup::from_lookup` reads, so
  there is one place that decides what a combination means), `validate`, atomic `load`/`save`.
- `platform-win::credential`: `read`, `write`, `delete`, `storage()`. The Windows half uses `CredReadW`, `CredWriteW`,
  `CredDeleteW` and `CredFree`, each `unsafe` block small and commented. The other half is a session-only map.
- Engine: `Command::Reconfigure` rebuilds the AI from the current settings (a recipe closure, so the first start and a
  later change go through identical code). The old worker ends when its mailbox is dropped.
- Tauri commands `ai_settings_get`, `ai_settings_save`, `ai_key_forget`; the panel logic is `aisettings.ts` (tested).

## Checking the Windows code without Windows

The crate was copied to a scratch workspace with `windows-sys` made unconditional and compiled with `--cfg windows` for
that one crate, which type-checks and clippy-checks all the Windows code (including the older code) against the real
signatures. That finds wrong types and lints. It cannot tell whether the calls behave correctly at run time.

## Not verified (needs Windows)

Storing, reading, replacing and forgetting a key in Credential Manager (and that it appears there as
`DesktopCompanion/api-key`); that the key survives a restart; the panel's look in WebView2; the panel's small-window
scrolling (the panel scrolls inside a 520px window, which is usable but cramped).

## Not in this increment

- Showing the key partially or revealing it; an "is this key valid?" test button (it would spend a request).
- Per-day cap setting and the budget warnings as pop-ups (the footer colour is the only signal).
- Redaction of typed text before it is sent (ADR-0017).
