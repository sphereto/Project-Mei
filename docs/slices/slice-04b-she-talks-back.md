# Slice 4b: She talks back (offline chat)

Status: built and verified on Linux (unit tests, the real app driven under a virtual display with typed input).
Not run on Windows.

You can now type to her. This follows ADR-0009: conversation lives in a separate, ordinary **Companion window**, not in
the transparent Stage. It is still entirely offline. Her answers come from authored lines chosen by rules, with no AI
provider, no network and no budget. That is the first rung of the response ladder (ADR-0018); the later rungs plug in
behind the same window.

## What it does

- **Open it** from the tray menu: **Chat...** (dev runs can set `COMPANION_OPEN_CHAT=1`). It is a normal window with a
  frame and a taskbar button. Closing it only closes the chat; she carries on living.
- **Type and press Enter.** Your line appears on the right. Her answer appears on the left and, if the Stage is up, as a
  subtitle above her head, with a small attentive "talk" reaction (a soft smile and a nod) that lasts as long as the
  subtitle. Lines she says on her own (resting, waking up, coming out of hiding) also show in the chat if it is open.
- **How she picks an answer** (`speech.conversation` in `activities.json`): your message is lowercased and stripped of
  punctuation, then matched against each intent's `keywords`. Whole words only ("high" does not match "hi"); the
  longest matching keyword wins; ties go to the earlier intent. No match gives a `fallback` line.
- **Her mood shapes the answer.** An intent can have `moods`: lines used only while a condition holds
  (`"energy<0.25"`, `"boredom>0.6"`). The first matching mood wins; otherwise the intent's plain lines.
- **Asleep.** Talking to her while she sleeps wakes her (the same groggy wake as a poke) and she answers with an
  `asleep` line.
- **She remembers nothing yet.** She never repeats the same line to the same kind of message twice in a row, and that is
  all. Real memory is Slice 5.
- **It matters to her.** Each message eases `social_desire` and `boredom` and nudges `happiness` up (`effects`, plus an
  intent's own `emotions`), so talking to her actually changes how she feels and what she does next.
- **Held or perched.** She still answers where she is; chatting never puts her down.

The shipped intents are greeting, how_are_you, thanks, name, love, sorry, tired, bored, bye and help.

## Plumbing

- `brain::conversation`: `normalize`, `match_intent`, `Condition` (pure, unit tested).
- `Brain::chat(now_ms, text) -> Option<ChatTurn>`; `None` when a character has no conversation lines.
- Engine: `Command::Chat`; every event that carries `say` is also sent to all windows as a `said` event, so the chat
  window has one source for her words and shows each line once, with or without a Stage.
- Tauri command `chat_send(text)` (trimmed, at most 400 characters). Both windows are listed in
  `capabilities/default.json`.
- Renderer: `companion.html` + `src/companion.ts` (a second Vite page), the transcript in `chatlog.ts` (tested), a `talk`
  recipe in `reactions.ts`. Text is inserted with `textContent`, never as markup. Light and dark follow the system.

## Not in this increment

- A provider (an actual language model), the budget meter, the egress gateway, record-replay (ADR-0017, 0018, 0030).
- Memory and persistence of the transcript (Slice 5). Closing the chat clears it.
- A hotkey or double-click to open the chat; the tray item is the only way for now.
- Voice and gestures (Slices 4 and 7).

## Not verified (needs Windows)

The window itself (frame, taskbar button, focus when opened from the tray, whether it ever sits behind the always-on-top
Stage), WebView2 text input and IME, and the real look in light and dark mode. Under the virtual display used here the
Stage's transparency is not composited, so it painted black over the chat window; this does not happen with the real
transparent window.
