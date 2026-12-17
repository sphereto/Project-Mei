# ADR-0016: Command execution in three tiers
Status: Accepted (by default); re-confirm at the start of Slice 9
Date: 2026-12-16
Supersedes / Related: v0.3 DEC-14; docs/security/command-policy.md

## Context
She should be able to run commands, with safety layered by how risky the command is. The user chose a hybrid policy.

## Decision
Commands are classified before anything else, then handled by tier:

1. **Preapproved templates** (user-defined: program, fixed arguments, typed parameters, timeout, working directory; the exact command reviewed at creation) run **without asking each time**. A template whose parameters are fixed or from a closed list also runs when `perceived` content is in context; one with free-text parameters still asks in that case.
2. **Free-form commands** are disabled until `act.run_freeform` is enabled. Every execution shows the exact command, program, working directory and timeout and needs an explicit click in trusted UI. No remember option, no standing grant; neither the AI nor voice can confirm. Free-form commands are parsed into program plus arguments and run **without a shell**; shell operators require explicitly selecting a shell, shown in the prompt.
3. **Restricted commands** never execute, even with ordinary confirmation, unless the user deliberately changes the security policy (typed confirmation phrase, per rule, optional time limit, logged, reachable only from the UI).

## Consequences
Safer automation with real convenience for templates; Tier 2 is deliberately slow. Classifying shell text is best effort: obfuscation, aliases and nested interpreters can defeat pattern matching, so protection comes from the layers together (no elevation, shell-free by default, exact-command confirmation, taint rule, audit). Obfuscated or encoded commands are treated as restricted; unclassifiable ones show an explicit unclassified warning in Tier 2.

## Alternatives
Templates only; free-form with standing grants.

## Revisit when
The restricted list is too strict or too loose, or a bypass is found.
