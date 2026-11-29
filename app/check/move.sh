# check.sh runs this at 865, only when named.
# A profile ilo 0.3.0 last opened moves to this build in place (#4510): the released 0.3.0 takes a
# login cookie and leaves its Space, as if it had set up Codex, which this build finds connected
# under ilo's name. This build opens the same profile, brings the Space back and plays the move's
# card instead of the update's notes: the new name (m1), Your assistants where the build has
# threads (2), and Other apps for Codex (m3), whose rows connect nothing by themselves, and its
# Start Browsing leaves the card for the user's own tabs with no command bar. The cookie is still
# sent, so the update signed nobody out. A launch after plays nothing, and 0.3.0 opens the profile
# again with its cookie, as the two run the same Chromium.
#
# The released app uses the real Keychain, so here both are given Chromium's mock one: the cookie's
# key is then the same, as the real one is between the two because each names its Keychain item,
# and its profile's folder, after the app's name, which the update keeps. CHECK_MOVE_KEYCHAIN's leg
# runs the move on the VM's own Keychain too, from two signed DMGs.
# Only in a check VM, with a profile of the run's own, never the owner's.

if [ "$(uname)" != Darwin ] || [ "$(sysctl -n kern.hv_vmm_present)" != 1 ]; then
  echo "skip: move. It runs the released 0.3.0, so only in a Mac check VM."
else
  serve
  released=v0.3.0
  # The server's lines from now on: since sets where they begin, sent waits for the request $1
  # with the cookies $2.
  since() { since=$(($(wc -l < "$out/site.log") + 1)); }
  sent() {
    local request="^GET chromium 127.0.0.1:$port/$1 cookie $2\$"
    for _ in $(seq 300); do
      tail -n "+$since" "$out/site.log" | grep -q "$request" && return 0
      kill -0 "$pid" 2> /dev/null || return 1
      sleep 0.1
    done
    return 1
  }

  # The same move on the real Keychain, the VM's own login keychain (#4510), from two DMGs signed
  # as releases are: CHECK_MOVE_KEYCHAIN=<$released's DMG>:<the build's DMG>. Both apps are
  # Developer ID, notarized, and under one designated requirement, which the cookie key's Keychain
  # item is granted to. $released signs in, making the item, "ilo Safe Storage", and encrypting
  # its cookies with the key in it; the build replaces its bundle in place, as Sparkle's installer
  # does, and its first launch sends the login cookie with no Keychain prompt, which would hang it.
  # Each launch is macOS's, by open, in the login session: over ssh the login keychain is locked,
  # and Chromium would run with no cookie key at all. `security` only reads the item's state and
  # deletes it between runs, never its secret, and nothing else in the Keychain.
  if [ -z "${CHECK_MOVE_KEYCHAIN:-}" ]; then
    echo "skip: move's real-Keychain leg. CHECK_MOVE_KEYCHAIN=<$released's DMG>:<a signed build's DMG> runs it."
  else
    kdir="$PWD/$out/move-keychain"
    rm -rf "$kdir"
    mkdir -p "$kdir/Applications" "$kdir/update"
    old_dmg=${CHECK_MOVE_KEYCHAIN%%:*}
    new_dmg=${CHECK_MOVE_KEYCHAIN#*:}
    [ -f "$old_dmg" ] && [ -f "$new_dmg" ] && [ "$old_dmg" != "$new_dmg" ] ||
      fail "CHECK_MOVE_KEYCHAIN names '$old_dmg' and '$new_dmg', not two DMGs"
    id=$(cat branding/id)
    team=$(/usr/libexec/PlistBuddy -c 'Print :com.apple.developer.team-identifier' entitlements/release.plist)
    requirement="designated => identifier \"$id\" and anchor apple generic and certificate leaf[subject.OU] = \"$team\""
    item="$app_name Safe Storage"
    installed="$kdir/Applications/$app_name.app"
    kprofile="$kdir/profile"
    # The $app_name.app on the DMG $1, copied to $2, as the user drags it out and Sparkle extracts it.
    from_dmg() {
      hdiutil attach -nobrowse -readonly -mountpoint "$kdir/mount" "$1" > /dev/null ||
        fail "couldn't mount $1"
      ditto "$kdir/mount/$app_name.app" "$2" || {
        hdiutil detach "$kdir/mount" > /dev/null
        fail "$1 has no $app_name.app"
      }
      hdiutil detach "$kdir/mount" > /dev/null || fail "couldn't eject $1"
    }
    # The app $1, called $2, is signed as a release is: Developer ID of the team, notarized, and
    # under the requirement the item is granted to. What codesign and Gatekeeper say goes in $2's files.
    released_as() {
      codesign -dv --verbose=4 "$1" > "$kdir/$2.codesign.txt" 2>&1
      codesign --verify --deep --strict "$1" >> "$kdir/$2.codesign.txt" 2>&1 ||
        fail "the $2 app's signature doesn't verify: $kdir/$2.codesign.txt"
      [ "$(plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist")" = "$id" ] ||
        fail "the $2 app isn't $id"
      spctl -a -vv "$1" > "$kdir/$2.spctl.txt" 2>&1 || fail "Gatekeeper refuses the $2 app: $(cat "$kdir/$2.spctl.txt")"
      grep -q '^source=Notarized Developer ID$' "$kdir/$2.spctl.txt" &&
        grep -q "^origin=Developer ID Application: .* ($team)\$" "$kdir/$2.spctl.txt" ||
        fail "the $2 app isn't notarized Developer ID of $team: $(cat "$kdir/$2.spctl.txt")"
      said=$(codesign -d -r- "$1" 2>&1 | grep '^designated => ')
      [ "$said" = "$requirement" ] || fail "the $2 app's requirement is '$said', not '$requirement'"
    }
    # The item's attributes, which say who it's for and when it was made, never its secret.
    key_state() {
      security find-generic-password -s "$item" 2> /dev/null | grep -E '"(acct|svce|cdat|mdat)"'
    }
    forget_key() {
      for _ in 1 2 3; do
        security find-generic-password -s "$item" > /dev/null 2>&1 || return 0
        security delete-generic-password -s "$item" > /dev/null || fail "couldn't delete \"$item\""
      done
      fail "\"$item\" is still in the login keychain after three deletes"
    }
    # Opens the installed app as macOS opens one, with the run's BROWSER_ settings, the profile,
    # the page $2 and the log $1, and sets pid to open's, which waits for the app to end. The
    # drivers' pipe is opened read-write, so an app that never starts can't hang the check on it.
    open_installed() {
      log="$out/move-keychain-$1.log"
      step=0
      since
      (
        export BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$kprofile" BROWSER_URL="$site$2"
        set --
        for name in $(env | sed -n 's/^\(BROWSER_[A-Z0-9_]*\)=.*/\1/p'); do
          eval "set -- \"\$@\" --env \"$name=\${$name}\""
        done
        exec open -n -W "$@" --stdin "$out/drive" --stdout "$log" --stderr "$log" "$installed"
      ) &
      pid=$!
      exec 3<> "$out/drive"
    }
    # The installed app's window, in move-keychain-$1.png.
    shot() {
      opened=$(pgrep -f "^$installed/Contents/MacOS/Browser( |\$)" | head -1)
      ../tools/window-screenshot.sh "$opened" "$out/move-keychain-$1.png" || fail "no window to capture"
    }
    procs_was=$procs
    procs="$installed/Contents"
    app_id=$id
    defaults delete "$id" > /dev/null 2>&1 || true
    forget_key

    # $released, installed from its DMG, signs in, and makes the item.
    from_dmg "$old_dmg" "$installed"
    released_as "$installed" old
    count_off "$kprofile"
    open_installed old "session?set"
    sent "session?set" none || fail "the old app didn't open the page that signs in"
    await_load
    shot old
    quit 30
    made=$(key_state) || fail "the old app made no \"$item\": is the login keychain locked in the VM's login session?"
    printf '%s\n' "$made" > "$kdir/key-old.txt"
    sealed=$(sqlite3 "$kprofile/Default/Cookies" \
      "select count(*) from cookies where host_key = '127.0.0.1' and name in ('h', 'n') and hex(substr(encrypted_value, 1, 3)) = '763130'")
    [ "$sealed" = 2 ] || fail "the old app's login cookies aren't encrypted with the Keychain's key (v10): $sealed of 2"

    # The update, in place: the old bundle out and the new one in at its path.
    from_dmg "$new_dmg" "$kdir/update/$app_name.app"
    released_as "$kdir/update/$app_name.app" new
    mv "$installed" "$kdir/update/old.app" && mv "$kdir/update/$app_name.app" "$installed" &&
      rm -rf "$kdir/update/old.app" || fail "the update couldn't replace the old app"
    asking=$(pgrep -x SecurityAgent | tr '\n' ' ')
    open_installed new session
    if ! sent session "h=$port; n=$port"; then
      now=$(pgrep -x SecurityAgent | tr '\n' ' ')
      prompt=
      [ "$now" = "$asking" ] || prompt=", and macOS started SecurityAgent ($now), a Keychain prompt"
      fail "the update didn't send the login cookies$prompt: $(tail -n "+$since" "$out/site.log" | grep '/session cookie' | tail -1)"
    fi
    # Its restored tab, the sign-in page, would sign in again: the first request it made has them.
    first=$(tail -n "+$since" "$out/site.log" | grep "^GET chromium 127.0.0.1:$port/" | head -1)
    [ "${first##* cookie }" = "h=$port; n=$port" ] ||
      fail "the update's first request was '$first', without the login cookies"
    await_load
    shot new
    [ "$(pgrep -x SecurityAgent | tr '\n' ' ')" = "$asking" ] ||
      fail "macOS started SecurityAgent while the update launched, a Keychain prompt"
    quit 30
    kept=$(key_state) || fail "\"$item\" is gone after the update"
    printf '%s\n' "$kept" > "$kdir/key-new.txt"
    remade="the one $released made"
    [ "$kept" = "$made" ] || remade="made again by the update ($(grep 'cookie key' "$out/move-keychain-new.log" | tr '\n' ' '))"
    forget_key
    procs=$procs_was
    app_id=$checked_app_id
    echo "ok: move's real-Keychain leg: $released signed in on the login keychain, its cookies encrypted with \"$item\"; the build, under the same requirement, replaced it in place and sent the login cookies on its first request with no Keychain prompt. The item is $remade. Captures: $out/move-keychain-*.png"
  fi

  dir="$PWD/$out/move"
  rm -rf "$dir"
  mkdir -p "$dir"
  curl -fsSL -o "$dir/old.dmg" \
    "https://github.com/MartinPTielemans/ilo/releases/download/$released/ilo-mac-arm64.dmg" ||
    fail "couldn't download $released's DMG"
  hdiutil attach -nobrowse -readonly -mountpoint "$dir/mount" "$dir/old.dmg" > /dev/null ||
    fail "couldn't mount $released's DMG"
  ditto "$dir/mount/ilo.app" "$dir/old.app" || fail "$released's DMG has no ilo.app"
  hdiutil detach "$dir/mount" > /dev/null || fail "couldn't eject $released's DMG"
  old_plist="$dir/old.app/Contents/Info.plist"
  old_id=$(plutil -extract CFBundleIdentifier raw "$old_plist")
  # The cookie key's Keychain item is named by the app's name, and the prod profile's folder by
  # CrProductDirName, which 0.3.0 predates: it named the folder by branding/name, its app's name.
  new_plist="$app/Contents/Info.plist"
  was=$(plutil -extract CFBundleName raw "$old_plist")
  now=$(plutil -extract CFBundleName raw "$new_plist")
  [ "$was" = "$now" ] ||
    fail "CFBundleName is '$now', not $released's '$was', so the update would find no cookie key"
  folder=$(plutil -extract CrProductDirName raw "$old_plist" 2> /dev/null) || folder=$was
  now=$(plutil -extract CrProductDirName raw "$new_plist")
  [ "$folder" = "$now" ] ||
    fail "CrProductDirName is '$now', not $released's folder '$folder', so the update would find no profile"
  [ "$(cat branding/id)" = "$old_id" ] ||
    fail "branding/id is '$(cat branding/id)', not $released's '$old_id', so the update wouldn't replace it"
  profile="$dir/profile"
  # The released copy on page $2 with the log $1.
  old() {
    log="$out/move-$1.log"
    step=0
    since
    BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$profile" BROWSER_URL="$site$2" \
      "$dir/old.app/Contents/MacOS/Browser" --use-mock-keychain < "$out/drive" > "$log" 2>&1 &
    pid=$!
    exec 3> "$out/drive"
  }

  # 0.3.0 signs in: the page's server sets h, HttpOnly as a login's is, and the page sets n.
  old old session?set
  sent "session?set" none || fail "$released didn't open the page that signs in"
  await_load
  # Set apart from the call, as /bin/sh keeps an assignment before a function after it.
  app_id=$old_id
  quit 30
  app_id=$checked_app_id
  [ -s "$profile/Spaces.json" ] || fail "$released kept no Spaces"
  # As 0.3.0 kept Codex once Settings › Other apps set it up: its file names no app.
  printf '%s' '{"agents":[{"client":"codex","token":"move-check"}]}' > "$profile/Agents"
  chmod 600 "$profile/Agents"

  # This build: the Space back, and the move's card on it.
  log="$out/move-new.log"
  step=0
  BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$profile" BROWSER_ONBOARDING=light "$browser" \
    < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: restored in ' || fail "this build didn't bring back $released's Space"
  await '^browser: onboarding started$' || fail "a profile $released last opened didn't start the move's card"
  steps=$(onboarding_steps)
  echo "$steps" | grep -Eq '^m1 (2 )?m3$' ||
    fail "the move's steps were '$steps', not the new name, Your assistants where it comes, and Other apps for the Codex $released set up"
  for each in $steps; do
    step_settled "$each" "the move's step $each didn't come"
    ../tools/window-screenshot.sh "$pid" "$out/move-$each.png" || fail "no window to capture"
    pass_step "$each" "the move: "
  done
  expect '^browser: onboarding done$' "the move's card didn't end after Other apps"
  expect '^browser: window on screen after first run$' "the browser's window didn't come on screen as the move ended"
  ! grep -q '^browser: command new-tab via onboarding$' "$log" ||
    fail "the move ended with the command bar, over the user's own tabs"
  grep -q '"move-check"' "$profile/Agents" ||
    fail "the move's card connected Codex, which only a press does"
  [ "$(cat "$profile/first-run" 2> /dev/null)" = moved ] ||
    fail "the move's card didn't mark the profile moved, so it would play again"
  ../tools/window-screenshot.sh "$pid" "$out/move-in.png" || fail "no window to capture"
  quit 30

  # Once: a launch after brings the Space back and plays nothing.
  log="$out/move-again.log"
  step=0
  BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$profile" BROWSER_ONBOARDING=light "$browser" \
    < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: restored in ' || fail "the launch after the move didn't bring the Space back"
  await '^browser: UI shown at ' || fail "the launch after the move didn't show its UI"
  ! grep -q '^browser: onboarding' "$log" || fail "the move's card played again"
  quit 30

  # The cookie 0.3.0 took is sent by this build.
  log="$out/move-signed-in.log"
  step=0
  since
  BROWSER_DRIVE=1 BROWSER_PROFILE_DIR="$profile" BROWSER_URL="${site}session" "$browser" \
    < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  sent session "h=$port; n=$port" ||
    fail "this build didn't send the cookies $released took, so the update signed the user out: $(tail -n "+$since" "$out/site.log" | grep '/session cookie' | tail -1)"
  await_load
  quit 30

  # And back: 0.3.0 opens the moved profile with its Space and its cookie.
  old back session
  await '^browser: restored in ' || fail "$released didn't bring the Space back after the move"
  sent session "h=$port; n=$port" ||
    fail "$released didn't send its cookies after the move: $(tail -n "+$since" "$out/site.log" | grep '/session cookie' | tail -1)"
  await_load
  app_id=$old_id
  quit 30
  app_id=$checked_app_id
  echo "ok: move: a profile $released last opened plays the move's card once, $steps, ends in its own tabs with no command bar, keeps its sign-in, connects nothing by itself, and opens in $released again. Captures: $out/move-*.png"
fi
