# Command execution policy

Decision: ADR-0016 (accepted by default; **re-confirm at the start of Slice 9, before any code is written**).

## Tiers

1. **Preapproved templates.** You define a template once: program, fixed arguments, typed parameters with
   constraints, timeout, working directory. You review the exact command at creation. It then runs without
   asking each time. A template whose parameters are fixed or from a closed list also runs when `perceived`
   content is in context; one with free-text parameters still asks in that case.
2. **Free-form commands.** Disabled until `act.run_freeform` is enabled. Every execution shows the exact
   command, program, working directory and timeout, and needs an explicit click in trusted UI. There is no
   remember option and no standing grant. Neither the AI nor voice can confirm. The command is parsed into
   program plus arguments and run **without a shell**; shell operators (pipes, redirects, chaining) require
   explicitly selecting a shell, which is shown in the prompt.
3. **Restricted commands.** Never executed, even with ordinary confirmation, unless you deliberately change the
   security policy.

## Common execution rules

Runs as the user, never elevated; restricted environment; no stdin; timeout; output size cap. Feedback: visible
acknowledgement in the world, an action notice, and an audit record. Side-effecting actions are never retried
automatically.

## Proposed starting restricted classes (to review)

- Privilege escalation.
- Tampering with security tools (Defender, firewall, boot configuration).
- Credential-store access.
- Destructive disk and filesystem operations (format, partitioning, recursive deletion outside a designated
  sandbox folder, wipe).
- Registry writes to machine-wide and startup locations.
- Persistence (scheduled tasks, services, startup entries).
- Remote-code patterns (download and execute, encoded commands, evaluation of fetched text).
- Remote-access and lateral-movement tools.
- Account and user management.
- Shutdown, restart, sign-out.

## Changing the policy

A dedicated settings page, a typed confirmation phrase, per rule rather than all-or-nothing, optional time
limit, written to the audit log, and never reachable from the AI, a script, the Stage or any IPC message.

## Honest limit

Classifying free-form shell text is best effort. Obfuscation, aliases, nested interpreters and scripts that
call other scripts can defeat pattern matching. Protection comes from the layers together: no elevation,
shell-free execution by default, exact-command confirmation, the taint rule and the audit log. Commands that
look obfuscated or contain encoded content are treated as restricted. Commands that cannot be classified
confidently show an explicit "unclassified" warning in Tier 2.
