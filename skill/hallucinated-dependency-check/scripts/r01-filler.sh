#!/bin/sh
# SK095-R01: a name is not in the small known list and carries a filler pattern.
# usage: sh r01-filler.sh <manifest>...   exit 0 clean, 1 findings, 2 usage error
here=$(dirname "$0")
if [ "$#" -eq 0 ]; then
  echo "usage: r01-filler.sh <manifest>..." >&2
  exit 2
fi
status=0
for file in "$@"; do
  if [ ! -f "$file" ]; then
    echo "$file: not a readable file" >&2
    exit 2
  fi
  out=$(awk -f "$here/names.awk" "$file" | awk -v file="$file" '
    BEGIN {
      n = split("react lodash express requests numpy flask django serde tokio axios", list, " ")
      for (i = 1; i <= n; i++) known[list[i]] = 1
      m = split("-utils-helper -helper-utils -pro-ai -ai-pro -ultimate-ai -super-utils", fill, " ")
    }
    {
      name = tolower($2)
      for (j = 1; j <= m; j++) {
        if (!(name in known) && index(name, fill[j]) > 0) {
          print file ":" $1 ": SK095-R01 " $2 " is not in the small known list and has the filler pattern " fill[j]
          break
        }
      }
    }')
  if [ -n "$out" ]; then
    printf '%s\n' "$out"
    status=1
  fi
done
exit "$status"
