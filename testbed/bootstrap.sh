#!/usr/bin/env bash
# Start the test RomM servers, create the admin account and scan the synthetic library.
#
#   ./bootstrap.sh          start both servers (5.4.1 on :8541, 5.5 beta on :8550)
#   ./bootstrap.sh 54       start only 5.4.1
#   ./bootstrap.sh down     stop and remove everything (all data is in tmpfs)
#
# Test credentials: admin / rommdeck-test (local testing only).
set -euo pipefail
cd "$(dirname "$0")"

ADMIN_USER=admin
ADMIN_PASS=rommdeck-test
EXPECTED_ROMS=13

if [[ "${1:-}" == "down" ]]; then
  docker compose down -v
  exit 0
fi

case "${1:-all}" in
  54) services=(db-54 romm-54); ports=(8541) ;;
  55) services=(db-55 romm-55); ports=(8550) ;;
  *) services=(db-54 romm-54 db-55 romm-55); ports=(8541 8550) ;;
esac

python3 -I seed/make_library.py ./library >/dev/null
docker compose up -d "${services[@]}"

for port in "${ports[@]}"; do
  base="http://localhost:${port}/api"
  printf 'waiting for RomM on :%s ' "$port"
  for _ in $(seq 1 120); do
    if curl -fs "$base/heartbeat" >/dev/null 2>&1; then break; fi
    printf '.'; sleep 2
  done
  version=$(curl -fs "$base/heartbeat" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["SYSTEM"]["VERSION"])')
  echo " up (RomM $version)"

  # The first admin can be created without authentication, but the request
  # still needs RomM's CSRF cookie echoed back in the x-csrftoken header.
  jar=$(mktemp)
  curl -fs -c "$jar" -o /dev/null "$base/heartbeat"
  csrf=$(awk '/romm_csrftoken/ {print $7}' "$jar")
  curl -fs -b "$jar" -X POST "$base/users" -H "x-csrftoken: $csrf" -H 'Content-Type: application/json' \
    -d "{\"username\":\"$ADMIN_USER\",\"email\":\"admin@example.com\",\"password\":\"$ADMIN_PASS\",\"role\":\"admin\"}" \
    >/dev/null 2>&1 || echo "  admin already exists"
  rm -f "$jar"

  curl -fs -X POST "$base/tasks/scan" -u "$ADMIN_USER:$ADMIN_PASS" -H 'Content-Type: application/json' -d '{}' >/dev/null \
    || echo "  scan request refused (already running?)"

  printf '  scanning '
  for _ in $(seq 1 90); do
    total=$(curl -fs -u "$ADMIN_USER:$ADMIN_PASS" "$base/roms?limit=1" \
      | python3 -I -c 'import json,sys; print(json.load(sys.stdin).get("total", 0))' 2>/dev/null || echo 0)
    if [[ "$total" -ge "$EXPECTED_ROMS" ]]; then break; fi
    printf '.'; sleep 2
  done
  echo " $total games"
done
