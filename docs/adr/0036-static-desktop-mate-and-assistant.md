# ADR-0036: A desktop mate and assistant; life simulation discontinued
Status: Accepted
Date: 2026-12-22
Supersedes / Related: Supersedes ADR-0010, 0011, 0012 and 0028. Changes the vision's "ongoing simulated existence".

## Context
The owner changed the plan: she should stay on the desktop as a desktop mate and assistant, without a simulated life.
The goal is unchanged: a companion that feels full of life.

## Decision
- **No autonomous life.** She does not wander, pick activities, run needs, moods or a sleep cycle, hide or perch by her
  own choice, or start idle chatter. She speaks unprompted only for something the user asked for, such as a reminder.
- **Life comes from presentation:** idle movement, breathing, blinking, gaze, expressions, reactions to touch, speech.
- **The user places her.** By default she stays exactly where she is let go, in the air if need be, with a small drop
  and spring back. Dropped at a side of the screen she hides there at that height and peeks. A switch, off by default,
  makes her fall to the taskbar or onto a window's title bar and stay there instead.
- **The simulation is switched off, not removed.** One setting, listed under "Discontinued" and off by default, turns
  it back on. It gets no new features or fixes beyond keeping the build green.
- **Animation:** code-made motion for now. The owner will supply clips; each slot falls back to code-made motion when
  its clip is missing (keeps ADR-0027's semantic slots).
- **Assistant work** is the new direction: reminders and tasks, voice, help on the PC.

## Consequences
Much less to tune and test. The engine, transparent Stage, chat, providers, budget, egress gateway and encrypted
memory carry over (ADR-0003, 0013, 0017, 0021). Voice and PC actions keep their rules (ADR-0015, 0016, 0020).
How lively she feels now depends mostly on animation quality.

## Alternatives
Delete the simulation code (loses the option to return); keep it running at a low level (contradicts the request).

## Revisit when
She feels lifeless after living with her with real clips.
