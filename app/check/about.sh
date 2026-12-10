# check.sh runs this at 420.

engine_version= engine_version_said= minimized= build_said=
[ "$(uname)" != Darwin ] || engine_version=yes
for file in "$app"/VERSION "$app"/[0-9]*.[0-9]*.manifest; do
  [ ! -e "$file" ] || engine_version=yes
done

log="$out/about.log"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL='data:text/html,<title>about</title>' "$browser" \
  < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
if windows; then
  send click $page_point
  in_browser RenderWidgetHostViewCocoa "a click on the page didn't give it the keyboard"
  send minimize
  send minimize
  send click $page_point
  in_browser RenderWidgetHostViewCocoa \
    "a click on the page once the window was back from minimized didn't give it the keyboard"
  page_shortcut , settings
  settings_on_general "⌘, from the page didn't show Settings"
  send key w cmd
  expect '^browser: ui2 settings closed$' "⌘W didn't close Settings"
  minimized=" A click on the page once its window was back from minimized gave it the keyboard, and ⌘, from it showed Settings."
fi
if [ "$(uname)" = Darwin ]; then
  await '^browser: reveal window shown$' || fail "the Woven 2.0 shell didn't finish opening"
fi
send menu "About $product"
expect '^browser: ui2 settings opened$' "About $product didn't open Settings' About room"
if [ -n "$engine_version" ]; then
  await '^browser: ui2 settings about Version .* · Chromium [0-9]*\.[0-9.]*$' ||
    fail "About didn't name the engine's Chromium version"
  said=$(sed -n 's/^browser: ui2 settings about .* · Chromium //p' "$log" | tail -1)
  engine_version_said=" on Chromium $said"
fi
if [ "$(uname)" = Darwin ]; then
  shown=$(sed -n 's/^browser: ui2 settings about Version [^ (]* (\([0-9]*\)).*/\1/p' "$log" | tail -1)
  numbered=$(plutil -extract CFBundleVersion raw -o - "$app/Contents/Info.plist")
  if [ "$checked_app_id" = dev.browser.app ]; then
    [ -z "$shown" ] || fail "a dev build's About showed build $shown, which only a prod build has"
    build_said=" A dev build's About showed no build number."
  else
    [ "$shown" = "$numbered" ] ||
      fail "About showed build ${shown:-none}, not the $numbered its CFBundleVersion has"
    build_said=" About showed build $shown, its CFBundleVersion."
  fi
fi
../tools/window-screenshot.sh "$pid" "$out/about.png" all ||
  fail "no window to capture"
send clickid settings-room-syncaccount
send state
expect '"settings_room":"Sync & Account"' "clicking Sync & Account didn't switch Settings' room"
send key w cmd
expect '^browser: ui2 settings closed$' "⌘W didn't close Settings"
exec 3>&-
quit
[ -n "$engine_version" ] || echo "skip: about's engine version. This engine was packaged before" \
  "it carried one (engine/linux/package.sh)."
echo "ok: About $product showed About$engine_version_said and switched to Sync & Account.$build_said$minimized Windows: $out/about.png"
