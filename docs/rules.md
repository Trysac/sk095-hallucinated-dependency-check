# Rules

All rules are heuristics over a small bundled catalog. A finding means "look at this name",
not "this package is malicious". The tool never queries a registry.

## SK095-R01

- What: the name is not in the catalog and contains a filler pattern such as `-utils-helper` or
  `-pro-ai`.
- Why: invented names often glue generic words onto a real package name.
- Fix: use the suggested base package, or confirm the name with a human and add it to a
  `--known` file.
- Caveat: the patterns are a short list; real packages may contain them.

## SK095-R02

- What: the name is unknown and one edit (insertion, deletion, substitution or adjacent swap)
  away from a known name, for names of 4 or more characters.
- Why: typosquatting and hallucinated near-misses such as `reqeusts`.
- Fix: use the suggested known package.
- Caveat: only catalog names are compared, so a legitimate unlisted package may be flagged.

## SK095-R03

- What: a dependency has no entry in the lockfile, or the lockfile is missing.
- Why: an unlocked name is resolved at install time, which is when a squatted name would be
  fetched.
- Fix: generate the lockfile and review the new entries before installing.
- Caveat: only package-lock.json, Cargo.lock and go.sum are read, so requirements.txt and
  pom.xml never raise R03. Renamed Cargo dependencies may be reported.

## SK095-R04

- What: an npm name `@scope/name` whose scope is not in the catalog.
- Why: an invented scope is a name an attacker can register.
- Fix: check the scope with a human; add it with a `scope @name` line in a `--known` file.
- Caveat: the catalog knows few scopes, and only npm names are checked.

## SK095-R05

- What: the manifest pins an exact version of a known package that is absent from the
  lockfile entries of that package.
- Why: a version that was never locked may not exist.
- Fix: use the suggested locked version or regenerate the lockfile.
- Caveat: only exact pins are checked (npm `1.2.3`, Cargo `=1.2.3`, Go versions).

## SK095-R06

- What: the dependency comes from a git or URL source.
- Why: such sources bypass registry review.
- Fix: pin a reviewed commit or use the registry release.
- Caveat: every git or URL source is reported, reviewed or not.
