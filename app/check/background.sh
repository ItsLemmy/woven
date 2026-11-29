# check.sh runs this at 282.
# On the Mac a launch with no -g, as the Dock's, Finder's and plain `open`'s are, makes the app the
# active one, which the system does for that launch: the app activates itself only when a shell
# starts it, as check.sh's driven runs do, which need it active. A launch that asks not to activate
# the app, as `open -g` does for a script or an app working in the background, puts its window on
# screen behind the app the user is in, which keeps the front and the keyboard, and the app stays
# inactive once its UI has shown (#4519). The user's own action then brings it forward: the Dock
# menu's New Window opens its window in front of Finder's, the app active (#4540). Each launch is
# made with a Finder window in front. A Mac
# whose system activates Calculator launched by `open -g` too, as GitHub's hosted macOS 26 runner
# does, by `open -g` and by NSWorkspace with activates off alike (run 46233897220), skips that
# launch, saying so: what the app does there can't be told from what the system does.

if [ "$(uname)" != Darwin ]; then
  echo "skip: background: \`open -g\` and the activation it holds back are the Mac's alone"
  exit 0
fi

# The pid of the app in front as the system has it, or 0 with none.
frontmost() {
  osascript -l JavaScript -e '
    ObjC.import("AppKit");
    const app = $.NSWorkspace.sharedWorkspace.frontmostApplication;
    app.isNil() ? 0 : app.processIdentifier;'
}
# 1 if the app is the active one as the system has it, else 0.
app_active() {
  osascript -l JavaScript -e "
    ObjC.import('AppKit');
    const app = \$.NSRunningApplication.runningApplicationWithProcessIdentifier($pid);
    !app.isNil() && app.isActive ? 1 : 0;"
}
# Brings Finder to the front with a window of the check's folder, the app the user is in for the
# launch after.
finder_in_front() {
  finder=$(pgrep -x Finder) || fail "Finder isn't running to be in front"
  open "$PWD/$out"
  for _ in $(seq 100); do
    [ "$(frontmost)" = "$finder" ] && return 0
    sleep 0.1
  done
  fail "Finder didn't come to the front: the app in front is $(frontmost)"
}
# Launches the app by `open`, with -g when $1 is behind or acted, logging to background-$1.log, and
# sets $pid once it runs. Acted's takes the driver's commands, which send writes to it.
launch() {
  log="$out/background-$1.log"
  : > "$log"
  g=
  [ "$1" = front ] || g=-g
  set -- "$1" --env BROWSER_DISPLAY="$BROWSER_DISPLAY" --env BROWSER_CHECK=1
  if [ "$1" = acted ]; then
    rm -f "$out/drive"
    mkfifo "$out/drive"
    # Read and written, so the open doesn't wait for the app to read it.
    exec 3<> "$out/drive"
    step=0
    set -- "$@" --env BROWSER_DRIVE=1 --stdin "$out/drive"
  fi
  shift
  # shellcheck disable=SC2086 # -g or nothing
  open $g -a "$app" "$@" --stdout "$log" --stderr "$log"
  pid=
  for _ in $(seq 100); do
    pid=$(pgrep -nf "$browser" || true)
    [ -n "$pid" ] && break
    sleep 0.1
  done
  [ -n "$pid" ] || fail "open $g didn't launch the app"
}
# Quits the app `open` launched, which isn't this shell's child to wait for.
quit_launched() {
  quit_app
  for _ in $(seq 200); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.1
  done
  ! kill -0 "$pid" 2>/dev/null || fail "the app didn't quit"
  for _ in $(seq 100); do
    pgrep -f "$procs" > /dev/null || break
    sleep 0.1
  done
  ! pgrep -f "$procs" > /dev/null || fail "Chromium helper processes were left running"
}
# 1 if Calculator, launched by `open -g`, comes forward within 5 s of its launch, else 0, and
# quits it. The system's activation came about a second after the launch where it happened.
system_activates_background() {
  pkill -x Calculator 2> /dev/null || true
  open -g -a Calculator
  osascript -l JavaScript -e '
    ObjC.import("AppKit");
    let active = 0;
    for (let i = 0; i < 100 && !active; i++) {
      const all = $.NSRunningApplication.runningApplicationsWithBundleIdentifier("com.apple.calculator");
      if (all.count > 0 && all.objectAtIndex(0).isActive) active = 1;
      else delay(0.05);
    }
    active;'
  osascript -e 'tell application id "com.apple.calculator" to quit' > /dev/null 2>&1 || true
  for _ in $(seq 50); do
    pgrep -x Calculator > /dev/null || break
    sleep 0.1
  done
}

finder_in_front
launch front
await '^browser: launched by the system$' ||
  fail "open's launch wasn't the system's: $(grep -m1 '^browser: launched ' "$log")"
await '^browser: first frame at ' || fail "the window launched in front didn't draw"
! grep -q '^browser: launched behind$' "$log" ||
  fail "the launch by open put its window behind, the system's activation having come at $(grep -m1 '^browser: activated by the system at ' "$log" | cut -d' ' -f7-)"
# The system's activation comes from the launch, in its own time.
for _ in $(seq 100); do
  [ "$(app_active)" = 1 ] && break
  sleep 0.1
done
[ "$(app_active)" = 1 ] ||
  fail "the launch by open with no -g didn't make the app active: the app in front is $(frontmost)"
quit_launched

finder_in_front
if [ "$(system_activates_background)" = 1 ]; then
  echo "skip: background: the launch by open -g, as this Mac's system activates Calculator launched so too"
  exit 0
fi
finder_in_front
launch behind
# Whether the app was active at each step, for a failure to say when it came forward.
steps=
await '^browser: launched by the system$' ||
  fail "open -g's launch wasn't the system's: $(grep -m1 '^browser: launched ' "$log")"
steps="$steps launched:$(app_active)"
await '^browser: window on screen at ' || fail "the window launched behind didn't come on screen"
steps="$steps shown:$(app_active)"
grep -q '^browser: launched behind$' "$log" ||
  fail "the launch by open -g put its window in front, by step$steps: $(grep -m1 '^browser: activated by the system at ' "$log")"
# The UI out from under the launch picture, the launch's last step, by which Chromium has shown the
# window and the tabs it brought back.
await '^browser: UI shown at ' || fail "the UI launched behind didn't come out from under the launch picture"
steps="$steps ui:$(app_active)"
[ "$(app_active)" = 0 ] ||
  fail "the app launched by open -g came forward, by step$steps: $(grep -m1 '^browser: activated by the system at ' "$log")"
front=$(frontmost)
[ "$front" = "$finder" ] || fail "the launch by open -g took the front from Finder, to $front"
quit_launched

# The user's own action after a launch by `open -g` brings the app forward, where the app's own
# activations wait for the system's: the Dock menu's New Window, as the menu bar's Little ilo button
# and a needs-you notification's click do too, opens its window in front, with the keyboard. It's
# chosen in the Dock's own menu, through System Events, as the system lets an app come forward on
# the user's action alone, which the driver's dock command, from inside the app, isn't.
# Chooses $1 in the app's Dock menu, or fails where System Events isn't allowed to.
dock_choose() {
  osascript - "$(basename "$app" .app)" "$1" << 'EOF' > "$out/background-dock.txt" 2>&1
on run argv
  tell application "System Events" to tell process "Dock"
    set icon to UI element (item 1 of argv) of list 1
    perform action "AXShowMenu" of icon
    repeat 50 times
      if exists menu 1 of icon then exit repeat
      delay 0.1
    end repeat
    click menu item (item 2 of argv) of menu 1 of icon
  end tell
end run
EOF
}
finder_in_front
launch acted
await '^browser: UI shown at ' || fail "the UI launched behind to be acted on didn't come out from under the launch picture"
grep -q '^browser: launched behind$' "$log" || fail "the launch by open -g to be acted on put its window in front"
[ "$(app_active)" = 0 ] || fail "the app launched by open -g to be acted on came forward by itself"
opened=$(grep -c '^browser: window opened ' "$log")
if ! dock_choose "New Window"; then
  echo "skip: background: the Dock menu's New Window after a launch by open -g, as System Events can't use the Dock here: $(tail -1 "$out/background-dock.txt")"
  quit_launched
  exec 3>&-
  exit 0
fi
for _ in $(seq 100); do
  [ "$(grep -c '^browser: window opened ' "$log")" -gt "$opened" ] && break
  sleep 0.1
done
[ "$(grep -c '^browser: window opened ' "$log")" -gt "$opened" ] || fail "the Dock menu's New Window opened no window"
grep -q '^browser: activations let go, as the user acted$' "$log" ||
  fail "the Dock menu's New Window didn't let go of the activations held after a launch by open -g"
for _ in $(seq 100); do
  [ "$(app_active)" = 1 ] && break
  sleep 0.1
done
active_after=$(app_active)
# Driven, where it is: the last window opened, the Dock menu's.
send window "$(grep -c '^browser: window opened ' "$log")" behind
send stack
../tools/window-screenshot.sh "$pid" "$out/background-acted.png" all || fail "no window to capture"
[ "$active_after" = 1 ] ||
  fail "the Dock menu's New Window after a launch by open -g left the app behind $(frontmost): $(grep '^browser: stack ' "$log" | tail -1)"
[ "$(frontmost)" = "$pid" ] || fail "the Dock menu's New Window left $(frontmost) in front"
case $(grep '^browser: stack ' "$log" | tail -1) in
  "browser: stack driven") ;;
  *) fail "the window the Dock menu's New Window opened isn't in front: $(grep '^browser: stack ' "$log" | tail -1)" ;;
esac
quit_launched
exec 3>&-
echo "ok: background: a launch by open with no -g activates the app; one by open -g leaves Finder in front, and the Dock menu's New Window after it brings the app forward with its window in front"
