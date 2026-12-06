---
name: hallucinated-dependency-check
description: "Check dependency manifests offline and flag package names that look hallucinated or suspicious before installing. Uses local heuristics and a bundled data file only; makes no network calls. Use when an agent added dependencies or a package name looks unfamiliar."
metadata:
  version: "1.0.0"
---

# Hallucinated dependency check (Lite)

Offline review of dependency manifests before `install`. Use it on your own code only.

## When to use

- An agent added or changed dependencies.
- A package name looks plausible but unfamiliar.
- Right before running an install command.

## When NOT to use

- Calls to functions that do not exist in a real package: use api-hallucination-check.
- Known vulnerabilities: use a vulnerability scanner; the check makes no network calls.
- Confirming a package is legitimate: heuristics flag suspects; verify the registry page and maintainer yourself.
- License and maintenance health of Go modules: use go-deps-review.
- Maven, Gradle or NuGet health beyond names: use jvm-dotnet-deps-review.

## Agent flow

1. Find the manifests: package.json, requirements.txt, Cargo.toml.
2. Run `sh scripts/check-all.sh <project-dir>`.
3. Read each finding, printed as `file:line: RULE message`, with its reason.
4. Ask the human to confirm every flagged name. Do not install anything.
5. Suggest the closest well-known package.
6. Deliver a short report.

## Scripts

They need only `sh`, `grep`, `sed` and `awk`, and make no network calls.

- `scripts/check-all.sh <dir>`: runs the two checks on every manifest.
- `scripts/r01-filler.sh <manifest>...`: SK095-R01, unknown name with a filler pattern.
- `scripts/r03-lock.sh <manifest>`: SK095-R03, dependency without a lockfile entry.
- `scripts/names.awk`: helper that lists dependency names.

Exit codes: 0 no findings, 1 findings, 2 usage error.

## Limits

Lite covers R01 and R03 with a short known list. Put one dependency per line in
package.json. Findings are hints, never proof. See `references/checklist.md`.
