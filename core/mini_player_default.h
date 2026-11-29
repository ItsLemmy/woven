// The default the Mini Player's switch in Settings gives Chrome's automatic Picture in Picture
// setting, apart so browser_core_unittests tests the rule alone (#3310).
#ifndef BROWSER_CORE_MINI_PLAYER_DEFAULT_H_
#define BROWSER_CORE_MINI_PLAYER_DEFAULT_H_

class HostContentSettingsMap;

namespace browser_core {

// On allows every site by default, as the switch is the user's answer, so Chrome never asks its
// question in the Mini Player, which grew the window to hold it (#3310). Off blocks them. Either
// way a site the user allowed or blocked in its Site Controls keeps its own.
void SetMiniPlayerDefault(HostContentSettingsMap& map, bool on);

}  // namespace browser_core

#endif  // BROWSER_CORE_MINI_PLAYER_DEFAULT_H_
