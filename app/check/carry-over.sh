# check.sh runs this at 95.

if [ -n "${BROWSER_FLATPAK:-}" ]; then
  echo "skip: carry-over. A Flatpak's profile sits in its own sandbox, out of another app's reach."
  exit 0
fi
serve
dir="$PWD/$out/carry-over"
ilo="$dir/ilo-check"
woven="$dir/woven"
rm -rf "$dir"
count_off "$ilo"

log="$out/carry-over-ilo.log"
step=0
BROWSER_DRIVE=1 BROWSER_URL="http://127.0.0.1:$port/session?set" \
  BROWSER_PROFILE_DIR="$(native_path "$ilo")" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
tab=$(sed -n 's/^browser: loaded \([0-9]*\) .*/\1/p' "$log" | tail -1)
await "^browser: title $tab session chromium sees n item\$" ||
  fail "the ilo-shaped profile's page didn't set its cookie and stored item"
quit
printf '%s' '{"agents":[{"client":"codex","token":"from-ilo","name":"'"$(cat branding/product)"'"}]}' \
  > "$ilo/Agents"
listed() { (cd "$1" && find . -type f -exec cksum {} + | sort -k3); }
before=$(listed "$ilo")

log="$out/carry-over-woven.log"
step=0
plain="127.0.0.1:$port/session"
BROWSER_DRIVE=1 BROWSER_URL="http://$plain" BROWSER_PROFILE_DIR="$(native_path "$woven")" \
  BROWSER_CARRY_FROM="$(native_path "$ilo")" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await "^browser: profile carried over from " || fail "woven's first launch didn't carry the ilo profile over"
await "^browser: today [0-9]* [0-9]*\$" ||
  fail "the carried profile didn't bring ilo's saved tab back beside the new one: Today is \"$(today)\""
await "^browser: loaded [0-9]* http://$plain\$" || fail "the carried profile didn't load the new page"
served "^GET chromium $plain cookie h=$port; n=$port\$" "the carried profile didn't send ilo's cookies" \
  "^GET chromium $plain "
tab=$(sed -n "s|^browser: loaded \([0-9]*\) http://$plain\$|\1|p" "$log" | tail -1)
await "^browser: title $tab session chromium sees n item\$" ||
  fail "the carried profile's page didn't find ilo's cookie and stored item"
quit

[ "$(listed "$ilo")" = "$before" ] || fail "the carry-over changed ilo's profile"
[ ! -e "$woven.carrying" ] || fail "the carry-over left its landing folder"
python3 -I -c '
import json, sys
agents = json.load(open(sys.argv[1]))["agents"]
sys.exit(not agents or any("name" in agent for agent in agents))' "$woven/Agents" ||
  fail "an agent connected in ilo isn't asked to connect again: $(cat "$woven/Agents")"

log="$out/carry-over-again.log"
step=0
BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$(native_path "$woven")" \
  BROWSER_CARRY_FROM="$(native_path "$ilo")" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
quit
! grep -q "^browser: profile carried over" "$log" || fail "a later launch carried the profile over again"
echo "ok: carry-over. woven's first launch brought an ilo profile's tab and cookies over, left ilo's as it was, asked its agents to connect again, and a later launch carried nothing."
