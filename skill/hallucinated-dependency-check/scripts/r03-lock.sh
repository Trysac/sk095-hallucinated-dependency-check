#!/bin/sh
# SK095-R03: a dependency has no entry in the lockfile next to its manifest.
# usage: sh r03-lock.sh <package.json|Cargo.toml>   exit 0 clean, 1 findings, 2 usage error
here=$(dirname "$0")
file=$1
if [ "$#" -ne 1 ] || [ ! -f "$file" ]; then
  echo "usage: r03-lock.sh <package.json|Cargo.toml>" >&2
  exit 2
fi
dir=$(dirname "$file")
base=$(basename "$file")
case "$base" in
  package.json) lock="$dir/package-lock.json" ;;
  Cargo.toml) lock="$dir/Cargo.lock" ;;
  *) echo "r03-lock.sh: unsupported manifest $base" >&2; exit 2 ;;
esac
out=$(awk -f "$here/names.awk" "$file" | while read -r num name; do
  case "$base" in
    package.json) needle="\"node_modules/$name\"" ;;
    *) needle="name = \"$name\"" ;;
  esac
  if [ -f "$lock" ] && grep -F -q "$needle" "$lock"; then
    continue
  fi
  echo "$file:$num: SK095-R03 $name has no entry in $lock"
done)
if [ -n "$out" ]; then
  printf '%s\n' "$out"
  exit 1
fi
exit 0
