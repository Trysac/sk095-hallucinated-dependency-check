# Usage

```sh
dep-halluc check <path> [--known known.txt] [--format json|md]
```

- `<path>` is a manifest file or a directory. A directory is scanned for package.json,
  requirements.txt, Cargo.toml, go.mod and pom.xml. Hidden directories, `node_modules` and
  `target` are skipped, symbolic links are not followed, and at most 10000 entries and 8
  directory levels are visited.
- `--known <file>` adds names to the bundled catalog. Each line is `<ecosystem> <name>`
  (ecosystems: npm, pypi, crates, go, maven), `scope @name`, `filler <pattern>` or a bare name
  that applies to every ecosystem. Lines starting with `#` are ignored.
- `--format json|md` selects the report; the default is `md`.
- Files over 1 MiB are rejected. Dependency names over 214 bytes are not checked.

Lockfiles read next to the manifest: package-lock.json, Cargo.lock and go.sum.

The JSON report has `count` and a `findings` array. Each finding has `name`, `file`, `line`,
`rule`, `severity`, `message` and `suggestion` (a string or `null`).

## Exit codes

| Code | Meaning |
|---|---|
| 0 | No findings, or no manifests found |
| 1 | At least one finding |
| 2 | Usage error, unsupported file, unreadable or oversized input |

The tool makes no network calls, reads no environment variables and never runs the code it
analyses.
