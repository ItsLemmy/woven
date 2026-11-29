# check.sh runs this at 282.
# On the Mac a launch that asks not to activate the app, as `open -g` does for a script or an app
# working in the background, puts its window on screen behind the app the user is in, which keeps
# the front and the keyboard, and the app stays inactive once its window has drawn (#4519). A
# launch with no -g, as the Dock's, Finder's and plain `open`'s are, makes it the active app, which
# the system does for that launch: the app activates itself only when a shell starts it, as
# check.sh's driven runs do, which need it active. Each launch is made with Finder in front.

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
# Launches the app by `open`, with -g when $1 is behind, logging to background-$1.log, and sets
# $pid once it runs.
launch() {
  log="$out/background-$1.log"
  : > "$log"
  g=
  [ "$1" != behind ] || g=-g
  # shellcheck disable=SC2086 # -g or nothing
  open $g -a "$app" --env BROWSER_DISPLAY="$BROWSER_DISPLAY" --env BROWSER_CHECK=1 \
    --stdout "$log" --stderr "$log"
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

# Diagnosis for #4519, to come out: whether this runner keeps an app launched not to activate
# behind, Calculator by `open -g` and by NSWorkspace with activates off.
control() {
  osascript -l JavaScript -e '
    ObjC.import("AppKit");
    let app = null;
    for (let i = 0; i < 200 && !app; i++) {
      const all = $.NSRunningApplication.runningApplicationsWithBundleIdentifier("com.apple.calculator");
      if (all.count > 0 && all.objectAtIndex(0).isFinishedLaunching) app = all.objectAtIndex(0);
      else delay(0.05);
    }
    delay(2);
    app ? "active " + (app.isActive ? 1 : 0) : "didn'"'"'t launch"' 2>&1
  osascript -e 'tell application id "com.apple.calculator" to quit' > /dev/null 2>&1 || true
  for _ in $(seq 50); do
    pgrep -x Calculator > /dev/null || break
    sleep 0.1
  done
}
finder_in_front
open -g -a Calculator
echo "control: Calculator by open -g $(control)"
finder_in_front
osascript -l JavaScript -e '
  ObjC.import("AppKit");
  const config = $.NSWorkspaceOpenConfiguration.configuration;
  config.setActivates(false);
  $.NSWorkspace.sharedWorkspace.openApplicationAtURLConfigurationCompletionHandler(
    $.NSURL.fileURLWithPath("/System/Applications/Calculator.app"), config, null);
  delay(1);' > /dev/null 2>&1 || true
echo "control: Calculator by NSWorkspace, activates off, $(control), front $(frontmost) with Finder $finder"

finder_in_front
# When the app comes forward, from open's start.
osascript -l JavaScript -e "
  ObjC.import('AppKit');
  const start = Date.now();
  let said = 'not active in 15 s';
  for (let i = 0; i < 750; i++) {
    const all = \$.NSRunningApplication.runningApplicationsWithBundleIdentifier('$app_id');
    if (all.count > 0 && all.objectAtIndex(0).isActive) {
      said = 'active ' + (Date.now() - start) + ' ms after open';
      break;
    }
    delay(0.02);
  }
  said" > "$out/background-timing.txt" 2>&1 &
launch behind
# Whether the app was active at each step, for a failure to say when it came forward.
steps=
await '^browser: launched behind, by the system, active 0$' ||
  fail "the launch by open -g didn't stay behind: $(grep -m1 '^browser: launched ' "$log")"
steps="$steps launched:$(app_active)"
await '^browser: window on screen at ' || fail "the window launched behind didn't come on screen"
steps="$steps shown:$(app_active)"
await '^browser: first frame at ' || fail "the window launched behind didn't draw"
steps="$steps drawn:$(app_active)"
# The UI out from under the launch picture, the launch's last step, by which Chromium has shown the
# window and the tabs it brought back.
await '^browser: UI shown at ' || fail "the UI launched behind didn't come out from under the launch picture"
steps="$steps ui:$(app_active)"
wait $! || true
echo "timing: $(cat "$out/background-timing.txt"), launch window at $(grep -m1 '^browser: launch window at ' "$log" | cut -d' ' -f5-)"
[ "$(app_active)" = 0 ] ||
  fail "the app launched by open -g made itself active, by step$steps: $(grep -m1 '^browser: active after launching behind ' "$log")"
front=$(frontmost)
[ "$front" = "$finder" ] || fail "the launch by open -g took the front from Finder, to $front"
# What asked for an activation, which waited.
grep '^browser: activation held, ' "$log" | head -5
quit_launched

finder_in_front
launch front
await '^browser: first frame at ' || fail "the window launched in front didn't draw"
# The system's activation comes from the launch, in its own time.
for _ in $(seq 100); do
  [ "$(app_active)" = 1 ] && break
  sleep 0.1
done
[ "$(app_active)" = 1 ] ||
  fail "the launch by open with no -g didn't make the app active: the app in front is $(frontmost)"
grep '^browser: launched ' "$log" | head -1
quit_launched
