# Prints "<line> <name>" for every dependency in package.json, requirements.txt or Cargo.toml.
function emit(name) {
  if (name != "") print FNR, name
}
FNR == 1 { section = 0 }
FILENAME ~ /package\.json$/ {
  if ($0 ~ /"(dependencies|devDependencies|optionalDependencies|peerDependencies)"[ \t]*:[ \t]*\{/) {
    section = ($0 !~ /\{.*\}/)
    next
  }
  if (section && $0 ~ /\}/) { section = 0; next }
  if (section && match($0, /"[^"]+"[ \t]*:/)) {
    name = substr($0, RSTART + 1, RLENGTH - 1)
    sub(/".*/, "", name)
    emit(name)
  }
  next
}
FILENAME ~ /requirements[^\/]*\.txt$/ {
  line = $0
  sub(/[ \t]*#.*/, "", line)
  sub(/^[ \t]+/, "", line)
  if (line == "" || line ~ /^-/) next
  name = line
  sub(/[ \t=<>!~;\[@].*/, "", name)
  emit(name)
  next
}
FILENAME ~ /Cargo\.toml$/ {
  if ($0 ~ /^\[/) { section = ($0 ~ /^\[(dev-|build-)?dependencies\][ \t]*$/); next }
  if (section && $0 ~ /^[A-Za-z0-9_-]+[ \t]*=/) {
    name = $0
    sub(/[ \t]*=.*/, "", name)
    emit(name)
  }
}
