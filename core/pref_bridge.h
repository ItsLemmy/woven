#ifndef BROWSER_CORE_PREF_BRIDGE_H_
#define BROWSER_CORE_PREF_BRIDGE_H_

#include <cstddef>
#include <optional>
#include <string>
#include <string_view>

#include "base/values.h"

class PrefService;

namespace user_prefs {
class PrefRegistrySyncable;
}

namespace browser_core::pref_bridge {

inline constexpr char kPref[] = "browser_core.app_settings";
inline constexpr size_t kMaxKeyBytes = 128;
inline constexpr size_t kMaxValueBytes = 64 * 1024;

void RegisterPrefs(user_prefs::PrefRegistrySyncable* registry);

bool IsKey(std::string_view key);

const base::Value* Get(const PrefService& prefs, std::string_view key);
std::optional<std::string> GetJson(const PrefService& prefs, std::string_view key);

bool Set(PrefService& prefs, std::string_view key, base::Value value);
bool SetJson(PrefService& prefs, std::string_view key, std::string_view json);

bool Remove(PrefService& prefs, std::string_view key);

}

#endif
