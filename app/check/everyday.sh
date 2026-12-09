# check.sh runs this at 590.

serve
mkdir -p "$out/site/everyday"
printf 'everyday\n' > "$out/site/everyday/file.txt"
cat > "$out/site/everyday/index.html" << 'HTML'
<title>everyday</title><a id=d href="file.txt" download="everyday.txt">d</a>
<script>
document.addEventListener('keydown', event => {
  if (event.key == 'r') document.title = 'ratio ' + window.devicePixelRatio;
  if (event.key == 'n') {
    Notification.requestPermission().then(answer => document.title = 'notifications ' + answer);
  }
  if (event.key == 'd') document.getElementById('d').click();
});
</script>
HTML

log="$out/everyday.log"
step=0
BROWSER_DRIVE=1 BROWSER_URL="${site}everyday/index.html" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load

everyday_section() {
  case $1 in
    Privacy) settings_open privacypasswords "Privacy & Passwords" ;;
    *) settings_open general General ;;
  esac
}
everyday_key() {
  send key w cmd
  expect '^browser: ui2 settings closed$' "⌘W didn't close Settings"
  send click $page_point
  send type "$1"
}

everyday_section Privacy
settings_row sitenotifications
expect '^browser: ui2 settings Core(NotificationPrompts, false)$' "a click didn't turn notification prompts off"
../tools/window-screenshot.sh "$pid" "$out/everyday-privacy.png" || fail "no window to capture"
everyday_key n
expect '^browser: title [0-9]* notifications denied$' \
  "with the question off, the page's request wasn't denied: $(grep 'notifications' "$log" | tail -1)"
everyday_section Privacy
settings_row sitenotifications
expect '^browser: ui2 settings Core(NotificationPrompts, true)$' "a click didn't turn notification prompts on again"

everyday_key d
expect '^browser: download [0-9]* done everyday.txt$' "with Ask off, the page's download didn't save"
everyday_section General
settings_row askwheretosave
expect '^browser: ui2 settings Core(AskWhereToSave, true)$' "a click didn't turn Ask where to save each file on"
everyday_key d
from=$step
chooser_shown() {
  if [ "$(uname)" = Darwin ]; then
    grep -q '^browser: save panel offers everyday' "$log"
  elif windows; then
    python3 -I check/app-windows.py dialogs "$(cat "/proc/$pid/winpid")" > "$out/dialogs.txt" &&
      grep -q . "$out/dialogs.txt"
  elif [ -n "${WAYLAND_DISPLAY:-}" ]; then
    swaymsg -t get_tree |
      jq -e --argjson pid "$(app_pid)" 'any(.. | objects; .pid? == $pid and .name? == "Save File")' > /dev/null
  else
    xdotool search --all --onlyvisible --pid "$(window_pid)" --name '^Save File$' > /dev/null 2>&1
  fi
}
shown=
for _ in $(seq 100); do
  chooser_shown && shown=1 && break
  kill -0 "$pid" 2>/dev/null || gone
  sleep 0.1
done
if [ -z "$shown" ]; then
  ../tools/window-screenshot.sh "$pid" "$out/everyday-ask.png" all || true
  ! windows || python3 -I check/app-windows.py list "$(cat "/proc/$pid/winpid")" > "$out/windows.txt" 2>&1
  fail "with Ask on, no chooser asked where to save the page's download (everyday-ask.png)"
fi
[ "$(sed -n "/^browser: drive $from: /,\$p" "$log" | grep -c '^browser: download [0-9]* done everyday')" = 0 ] ||
  fail "with Ask on, the page's download saved by itself"
../tools/window-screenshot.sh "$pid" "$out/everyday-ask.png" all || fail "no window to capture"
if [ "$(uname)" = Darwin ]; then
  send savecancel
  expect '^browser: save panel cancelled$' "the save panel wasn't cancelled"
else
  if windows; then
    python3 -I check/app-windows.py dialogs "$(cat "/proc/$pid/winpid")" cancel > /dev/null ||
      fail "the chooser asking where to save couldn't be cancelled"
  elif [ "$(uname)" = Linux ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    chooser=$(xdotool search --all --onlyvisible --pid "$(window_pid)" --name '^Save File$' | head -1)
    xdotool windowactivate --sync "$chooser" 2>/dev/null || xdotool windowfocus --sync "$chooser" ||
      fail "the chooser asking where to save couldn't have the keyboard"
    xdotool key Escape
  else
    send key escape
  fi
  for _ in $(seq 50); do
    chooser_shown || break
    sleep 0.1
  done
  ! chooser_shown || fail "the chooser asking where to save stayed once answered"
fi
everyday_section General
settings_row askwheretosave
expect '^browser: ui2 settings Core(AskWhereToSave, false)$' "a click didn't turn Ask where to save each file off again"
exec 3>&-
quit
echo "ok: with notification prompts off the page's request was denied with no question; and with Ask" \
  "where to save each file on, its download didn't save by itself, where with it off it did." \
  "Page zoom isn't driven: 2.0's choice menus carry no probe. Windows: $out/everyday-privacy.png," \
  "$out/everyday-ask.png"
