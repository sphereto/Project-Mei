# M4c: loose phrasing

Status: built. Checked on Linux against a stand-in AI. Not tried with a real AI service or on Windows.

With an AI service connected, `nudge me about the laundry later` gets "When should I remind you?", and your answer
(`in twenty minutes or so`) sets the reminder. She says back what she set; `cancel that` removes it.

## How it works

- Only sentences that sound like a request and that the plain phrases did not understand are sent.
- The AI is given fixed instructions and your sentence: no persona, memories or conversation.
- Its answer must be one of the plain phrases for adding a reminder, timer or list item. It cannot remove anything,
  open apps or search. Anything else is ignored and your words are handled as ordinary chat.
- "When?" waits two minutes, and only for the next thing you say.
- Each rewording counts against the AI budget, and a sentence that turns out to be chat costs a second request.

Without an AI service nothing changes. This also covers the "AI-created reminders" left open in M2.
