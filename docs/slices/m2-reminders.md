# M2: reminders, timers and a to-do list

Status: built. Checked on Linux: unit tests, and the real app under a virtual display (timer rings, Done, snooze, a
reminder missed while the app was closed). Not run on Windows.

## How to use it

Say it in the chat, or use the **Plans** button.

| You say | What happens |
|---|---|
| `remind me at 5 to call mom` | A reminder |
| `remind me in 10 minutes to stretch` | A reminder |
| `remind me every weekday at 17:45 to log off` | A repeating reminder (also every day, or every Monday and so on) |
| `set an alarm for 6:15` / `wake me up at 7` | A reminder called "Alarm" |
| `timer 10 minutes for the eggs` | A timer |
| `add milk to my list` / `todo: pay rent` | A to-do |
| `what's on my list` | She reads it back |
| `done` / `snooze` / `snooze 30` | Answers something that is ringing |
| `cancel that` | Removes what was added last |

When something is due she waves and says it, and the chat window opens (without taking the keyboard) with **Done** and
**Snooze**. Unanswered, she says it again every 5 minutes, 3 times in all.

## How it works

- `crates/planner`: the data, the repeat rules and the plain-phrase parser. No Tauri, no AI, no clock of its own.
- `apps/stage/src-tauri/src/plans.rs`: saves it, rings it, answers chat requests.
- Saved to `planner.enc` with the same key as her memory, so the memory recovery key covers it too.
- A message that is a request is handled on this PC. It is not sent to an AI, not learned from and not kept in her
  transcript.

## Limits

- Reminders ring only while the app runs. Missed ones ring at the next start. **Start with Windows** helps.
- The chat window does not open over a full-screen app. She still says it.
- Only English, and only fairly plain wordings. Anything else is ordinary talk.
- The plan also has AI creating reminders from free wording. That is not built.
- A custom clip for the wave goes in `reaction.alert.vrma`.
