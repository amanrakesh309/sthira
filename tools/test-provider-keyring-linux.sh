#!/usr/bin/env bash
# Synthetic keys only; never connects to the owner's D-Bus session or keyring.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
for qa_tool in dbus-run-session gnome-keyring-daemon gdbus cargo rg; do
  command -v "$qa_tool" >/dev/null || { echo "Missing test dependency: $qa_tool" >&2; exit 1; }
done
qa_root="$(mktemp -d /tmp/sthira-provider-keyring.XXXXXX)"
chmod 700 "$qa_root"
mkdir -m 700 "$qa_root/runtime" "$qa_root/data" "$qa_root/config" "$qa_root/cache" "$qa_root/control"
export STHIRA_PROVIDER_KEYRING_TEST_ROOT="$qa_root"
export XDG_RUNTIME_DIR="$qa_root/runtime" XDG_DATA_HOME="$qa_root/data"
export XDG_CONFIG_HOME="$qa_root/config" XDG_CACHE_HOME="$qa_root/cache"
unset GNOME_KEYRING_CONTROL GNOME_KEYRING_PID DBUS_SESSION_BUS_ADDRESS DBUS_STARTER_ADDRESS DBUS_STARTER_BUS_TYPE
unset DISPLAY WAYLAND_DISPLAY
printf 'Private keyring fixture: %s\n' "$qa_root"
dbus-run-session -- bash -euo pipefail -c '
  printf "%s\n" "synthetic-disposable-keyring-password" | gnome-keyring-daemon --foreground --unlock --components=secrets --control-directory "$STHIRA_PROVIDER_KEYRING_TEST_ROOT/control" > "$STHIRA_PROVIDER_KEYRING_TEST_ROOT/keyring.log" 2>&1 &
  qa_keyring_pid=$!
  trap "kill $qa_keyring_pid 2>/dev/null || true" EXIT
  qa_ready=false
  for qa_tick in {1..50}; do
    if gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.NameHasOwner org.freedesktop.secrets | rg -q true; then qa_ready=true; break; fi
    sleep 0.1
  done
  "$qa_ready" || { echo "Private Secret Service did not start" >&2; exit 1; }
  STHIRA_TEST_ISOLATED_KEYRING=1 cargo test --locked --offline -p sthira-core --test provider_credentials_test -- --ignored --exact platform_keyring_across_processes
'
