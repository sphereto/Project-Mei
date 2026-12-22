# ADR-0028: Default character presence and initiative profile
Status: Superseded by ADR-0036
Date: 2026-12-16
Supersedes / Related: v0.3 sections 11.6, 12.3; amended before acceptance for visible sleeping

## Context
Low-initiative defaults for the calm maid were approved; values are data in her profile, tuned in S13, never hardcoded. She sleeps visibly on screen when idle.

## Decision

| Setting | Default |
|---|---|
| Presence policy | Visible by default; may park to the side after long focused user activity |
| Away | Enabled but conservative: rare and short (up to about 30 minutes per session) |
| Initiative level | Low (about 0.2 on a 0 to 1 scale) |
| Proactive utterances | At most about 2 per hour, minimum gap about 20 minutes |
| Proactive channel | Non-verbal and subtitle first; voice only in direct conversation unless enabled |
| Response ladder ceiling | Ambient triggers up to templates (level 2); direct conversation up to level 4 |
| Quiet periods | None scheduled; automatic quiet during fullscreen, meetings, do-not-disturb and fast typing |
| Interruption and distraction sensitivity | High |
| Expressiveness | Low to moderate |
| Sleeping | Visible, seated on a surface in view; candidate when the user has been idle about 10 minutes and energy is low, or in her sleep window; wakes gracefully on pat, poke or conversation; wakes after the user has been active about 2 minutes |
| Sleep location | Profile setting; default visible; `away` is an option |

## Consequences
She feels present but unobtrusive; every number is a slider. A visible sleeper keeps the Stage rendering, so the SLEEP render tier (ADR-0033) must be cheap.

## Alternatives
Away-to-sleep by default.

## Revisit when
S13 review, or after living with her for a few days.
