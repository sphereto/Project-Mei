# M3c: the talk key

Status: built. Checked on Linux with a stand-in microphone and speech program. Not run on Windows.

Hold **Ctrl+Alt+Space** in any program, wait for the beep, speak, and let go. She shows "Listening…", then answers
aloud with a caption. The chat window is not needed; if it is open, it shows what you said.

It needs the same two downloads as the mic button (`m3b-push-to-talk.md`).

## What to try on Windows

- With another program in front: `remind me in two minutes to stretch`.
- With a full-screen app in front: she still answers aloud. The caption may be hidden behind it.
- Tap the key without speaking: nothing is sent.
- While muted: you still get the beep and the caption, but she does not speak.
- If another program already uses the key, she logs a warning and the mic button still works.

## Limits

The key cannot be changed yet, and there is no switch to turn it off. The microphone is open only while the key is
held, for at most 30 seconds. The wake word is not built.
