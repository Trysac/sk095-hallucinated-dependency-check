# Project record

## Objective

Check dependency manifests offline and flag package names that look hallucinated or suspicious before installing. Uses local heuristics and a bundled data file only; makes no network calls

## Scope

- In scope: the public API documented in [README.md](../README.md), documented and tested.
- Out of scope: anything that needs dependencies or I/O without an accepted ADR.

## Timeline

| Date | Event |
|---|---|
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric | Value |
|---|---|
| Tokens (input / output) | 1200004 / 146571 |
| Hours (human) | pending measurement |
| Cost (USD) | 1.5998 |

## Factory run sk095 (measured from API usage)

| Date (UTC) | Phase | Model | Batch | Input | Output | Cache write | Cache read | Cost (USD) |
|---|---|---|---|---|---|---|---|---|
| 2026-12-03 | generation | claude-sonnet-5-5 | yes | 4572 | 114463 | 0 | 5845 | 0.5772 |
| 2026-12-03 | fix-1 | claude-sonnet-5-5 | no | 22 | 3114 | 20867 | 247444 | 0.1469 |
| 2026-12-03 | fix-2 | claude-sonnet-5-5 | no | 20 | 2901 | 12236 | 184335 | 0.1376 |
| 2026-12-03 | audit | claude-sonnet-5-5 | no | 14 | 6093 | 42456 | 184532 | 0.1856 |
| 2026-12-03 | fix-3 | claude-sonnet-5-5 | no | 26 | 11406 | 47050 | 534892 | 0.5445 |
| 2026-12-03 | docs | claude-haiku-5-5 | no | 38302 | 8594 | 0 | 0 | 0.0081 |

Total: $1.5998. Prices: Anthropic list prices. Providers serve the current version of each model id, so the date tells which version answered; versions, launch stages and price sources per line are in the factory's model register (docs/MODELS.md).
