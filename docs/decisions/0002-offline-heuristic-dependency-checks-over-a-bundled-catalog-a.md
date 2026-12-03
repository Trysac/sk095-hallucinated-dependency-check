# Offline heuristic dependency checks over a bundled catalog and line-oriented readers

Status: accepted (generated, pending human review)

## Context

Agents may add dependencies whose names are invented, and an attacker can register such names. The check must run before install, offline and deterministically, across several ecosystems, without executing the analysed code and with no runtime dependencies allowed.

## Decision

Use a small bundled data file (src/data/known.txt, loaded with include_str!) as the local catalog, extendable with --known. Read manifests and lockfiles with line-oriented readers in the standard library instead of full TOML, JSON, XML or Go parsers. Apply six rules: filler patterns, edit distance 1 with adjacent swaps counted as one edit, missing lockfile entries, unknown npm scopes, exact pins missing from the lockfile, and git or URL sources. Sort findings and render JSON and Markdown by hand so output is byte-identical across runs. Keep the CLI logic in the library (cli::run) so tests call it directly, and enforce size, depth and entry limits with a typed Error that has stable codes.

## Consequences

There are no dependencies and no network or environment access, and the output is reproducible. Line-oriented readers can miss unusual formatting, such as several dependencies on one line outside the supported shapes, and the catalog covers only well-known packages, so legitimate rare packages can be flagged. R03 and R05 apply only to ecosystems whose lockfile format is read (npm, Cargo, Go), and R04 applies to npm scopes only. Extending the catalog is a data change, not a code change.
