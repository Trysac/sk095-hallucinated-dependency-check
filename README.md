# hallucinated-dependency-check

Checks dependency manifests offline and flags package names that look hallucinated or
suspicious before you install. It uses local heuristics and a bundled catalog only: no
network, no environment reads, and the analysed code is never executed.

The command is `dep-halluc`; the library crate is `hallucinated_dependency_check`.

## Install

```sh
cargo install --path .
```

## Use it in an agent

To use it in an agent, copy the folder `skill/hallucinated-dependency-check/` to where it looks for skills (Claude Code: `~/.claude/skills/`), start a new session and ask for the task ("Check the dependencies the agent just added.") or call `/hallucinated-dependency-check`.

## Usage

```sh
dep-halluc check <path> [--known known.txt] [--format json|md]
```

Example: `tests/fixtures/py_bad/requirements.txt` holds `requests-pro-ai`,
`reqeusts==2.31.0` and an unpinned git URL.

```sh
dep-halluc check tests/fixtures/py_bad --format md
```

```text
# Dependency check report

3 finding(s).

| Name | File | Line | Rule | Severity | Suggestion | Message |
|---|---|---|---|---|---|---|
| requests-pro-ai | requirements.txt | 1 | SK095-R01 | error | requests | unknown name with filler pattern "-pro-ai" |
| reqeusts | requirements.txt | 2 | SK095-R02 | error | requests | unknown name one edit away from known package "requests" |
| pkgname | requirements.txt | 3 | SK095-R06 | warning | - | git or URL source without a revision; pin a commit, tag or branch |
```

Manifests read: package.json, requirements.txt, Cargo.toml, go.mod, pom.xml. Lockfiles read:
package-lock.json, Cargo.lock, go.sum. `--known` adds names (one per line) to the catalog.
Output is sorted and identical across runs.

## Rules

| Id | Meaning |
|---|---|
| SK095-R01 | Name absent from the catalog with a filler pattern such as `-utils-helper` |
| SK095-R02 | Name one edit away from a known name |
| SK095-R03 | Dependency without an entry in the lockfile |
| SK095-R04 | npm scope absent from the catalog |
| SK095-R05 | Pinned version absent from the lockfile for a known name |
| SK095-R06 | Git or URL source without a revision |

See `docs/rules.md` and `docs/usage.md`.

## Exit codes

- `0`: no findings, or no manifests found.
- `1`: at least one finding.
- `2`: usage error or unreadable input.
