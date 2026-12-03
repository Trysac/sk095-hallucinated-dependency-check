#!/bin/sh
# Runs the Lite checks (R01 and R03) on every manifest below a directory.
# usage: sh check-all.sh <directory>   exit 0 clean, 1 findings, 2 usage error
here=$(dirname "$0")
if [ "$#" -ne 1 ] || [ ! -d "$1" ]; then
  echo "usage: check-all.sh <directory>" >&2
  exit 2
fi
report=$(find "$1" -type f \( -name package.json -o -name requirements.txt -o -name Cargo.toml \) ! -path '*/node_modules/*' | sort | while read -r file; do
  sh "$here/r01-filler.sh" "$file"
  case "$(basename "$file")" in
    requirements.txt) ;;
    *) sh "$here/r03-lock.sh" "$file" ;;
  esac
done)
if [ -n "$report" ]; then
  printf '%s\n' "$report"
  exit 1
fi
exit 0
