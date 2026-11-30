# Session handoffs

One file per working session that changed code or measured something: `YYYY-MM-DD-<agent>-<topic>.md`.

Template:

```markdown
# <date> · <agent> · <topic>

## Asked
What the owner asked for, in one or two lines.

## Done
- change → commit hash

## Measured
- run_XXXX: what it showed (numbers)

## Failed / ruled out
- what, and why

## Not proven
- guesses still open

## Next
- the exact next step and its verification
```

`HANDOFF.md` at the root is always the current state. Files here are the history.
