# Open findings

State of 2026-12-30, commit db26092, from reading all production code. IDs are stable: E = error, R = refactoring. Remove an entry when it is done. Order and status of the implementation: `docs/refactoring-plan.md` (M14). Line numbers move, the names stay.

## Errors

| ID | What happens | Demanded | Place |
|---|---|---|---|

## Refactorings

Benefit / risk: 1 low, 2 medium, 3 high. Complexity as in AGENTS.md.

| ID | Rule | What | Benefit | Risk | Complexity |
|---|---|---|---|---|---|
| R24 | D1 | Full option table from which clap definitions, configuration and completion are generated | 3 | 3 | high (ADR); R4 with R5 is the simpler way (Q-244) |
