# One small PostgreSQL 16 cluster per worktree, so fixers never wait for each other's database tests.
# Source it from inside your worktree, then call local_database. Runs from the SAME worktree take turns.
_w=$(basename "$(git rev-parse --show-toplevel 2>/dev/null)"); _c=$(printf '%s' "${_w#askhava-}" | tr -dc 'a-z0-9'); _p=$((5440 + $(printf '%s' "$_c" | cksum | cut -d' ' -f1) % 500))
exec 9>"/tmp/claude-0/s/255725667517/scratchpad/db-$_c.lock"; flock 9
local_database() {
  if ! pg_lsclusters -h | awk -v c="$_c" '$1=="16" && $2==c {f=1} END {exit !f}'; then
    sudo -n pg_createcluster 16 "$_c" -p "$_p" >/dev/null 2>&1 || { echo "cluster $_c failed" >&2; return 1; }
    printf "fsync = off\nsynchronous_commit = off\nfull_page_writes = off\nshared_buffers = 48MB\nmax_connections = 200\n" | sudo -n tee "/etc/postgresql/16/$_c/conf.d/fast.conf" >/dev/null
  fi
  _p=$(pg_lsclusters -h | awk -v c="$_c" '$1=="16" && $2==c {print $3}')
  pg_lsclusters -h | awk -v c="$_c" '$1=="16" && $2==c {print $4}' | grep -q online || sudo -n pg_ctlcluster 16 "$_c" start
  local pass sql role
  # A fresh local-only password each run: never written to a file, printed or committed.
  pass="$(head -c 18 /dev/urandom | base64 | tr -dc 'A-Za-z0-9')"
  sql=(sudo -n -u postgres psql -p "$_p" -q)
  for _ in 1 2 3 4 5 6 7 8 9 10; do "${sql[@]}" -tc "SELECT 1" >/dev/null 2>&1 && break; sleep 1; done
  "${sql[@]}" -tc "SELECT 1 FROM pg_roles WHERE rolname = 'laftly_ci'" | grep -q 1 || "${sql[@]}" -c "CREATE ROLE laftly_ci LOGIN CREATEDB"
  "${sql[@]}" -c "ALTER ROLE laftly_ci PASSWORD '${pass}'" >/dev/null
  "${sql[@]}" -tc "SELECT 1 FROM pg_database WHERE datname = 'laftly_ci'" | grep -q 1 || sudo -n -u postgres createdb -p "$_p" -O laftly_ci laftly_ci
  for role in laftly_app laftly_migrator; do
    "${sql[@]}" -tc "SELECT 1 FROM pg_roles WHERE rolname = '${role}'" | grep -q 1 || "${sql[@]}" -c "CREATE ROLE ${role} NOLOGIN"
    "${sql[@]}" -c "GRANT ${role} TO laftly_ci" >/dev/null 2>&1
  done
  export DATABASE_URL="postgres://laftly_ci:${pass}@localhost:${_p}/laftly_ci" PGPORT="$_p"
}
