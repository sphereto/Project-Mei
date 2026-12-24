# M3a: her voice

Status: built. Checked on Linux with a silent stand-in voice, and type-checked for Windows. Not run on Windows, so
nothing has been heard yet.

## How to use it

She says aloud what appears in her speech bubble, and her mouth moves with it. A new line cuts off the old one.
To silence her, tick **Mute voice** in the tray menu or **Mute her voice** in Settings. She is not muted to start with.
She stays quiet while a full-screen app is in front.

## What to try on Windows

- Type `what's on my list`: you hear it, and her mouth moves roughly in time.
- Send two messages quickly: only the newer one is finished.
- Mute while she is talking: she stops at once. Restart: she is still muted.
- Set `timer 1 minute`: she says it when it rings.

## How it works

- `crates/platform-win/src/speech.rs`: the voice built into Windows (free, offline; an English female voice if there
  is one) and playback.
- `crates/voice`: reads the loudness of the sound, one level per 40 ms.
- `apps/stage/src-tauri/src/voice.rs`: one thread that speaks the newest line and sends the levels to the Stage.
- `packages/stage/src/mouth.ts`: opens the model's `aa` mouth shape to match.

## Limits

- No cloud voice, no choosing a voice, and no speed test of the local voice (all allowed for by ADR-0020).
- The mouth follows loudness, not the shapes of the sounds.
- Testing without Windows: `COMPANION_FAKE_VOICE=1`.
- Push-to-talk is described in `m3b-push-to-talk.md`.
