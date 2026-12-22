# Slice 5a: she remembers

Status: built and verified on Linux (unit tests; the real app driven under a virtual display across restarts, with a
fake AI server to inspect what was sent). Not run on Windows.

## What you can try

1. In the chat window say "my name is Sam" and "I live in Cebu".
2. Quit and start her again. The last exchanges show dimmed under "earlier", and "what is my name" or
   "what do you know about me" answers from memory.
3. **Memory** (top right) lists what she knows. **Forget** removes a fact; **Forget everything** asks twice;
   the box switches remembering off.

## What it does

- Learns a few kinds of fact from plain sentences: name, home, where you are from, work, birthday, likes, dislikes.
  It is pattern matching, so unusual phrasing is missed and now and then something may be picked up wrongly. The panel
  is where you correct that.
- A new single-valued fact (a new home) replaces the old one; the old one stays under "Faded".
- Facts you stop mentioning fade from use (base-level learning, about 55 days after a single mention) but are kept and
  can be restored. She never deletes anything on her own.
- Forgetting a fact also removes the transcript lines that mention it, and clears the AI's short-term conversation.
- With an AI connected, up to six remembered facts and the last few exchanges are included in requests.
  **Those leave your computer**, to the service you chose.
- With remembering off, she learns and records nothing and passes no facts or earlier conversation to an AI. What she
  already knows stays until you forget it, and she may still use it in her own written lines.

## Where it is kept

`memory.json` in her data folder, **as plain text**. Anyone who can read your files can read it. Encryption at rest
(ADR-0021) is Slice 5b. A damaged file is moved aside to `.bad`, not overwritten.

## Not in this increment

- Encryption (5b).
- Summaries of past conversations, and AI-assisted fact extraction.
- Searching or editing the text of a fact.
