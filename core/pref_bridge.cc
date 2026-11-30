#include "browser_core/pref_bridge.h"

#include <utility>

#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/strings/string_util.h"
#include "components/pref_registry/pref_registry_syncable.h"
#include "components/prefs/pref_service.h"
#include "components/prefs/scoped_user_pref_update.h"

namespace browser_core::pref_bridge {

void RegisterPrefs(user_prefs::PrefRegistrySyncable* registry) {
  registry->RegisterDictionaryPref(kPref);
}

bool IsKey(std::string_view key) {
  if (key.empty() || key.size() > kMaxKeyBytes || key.front() == '.' || key.back() == '.' ||
      key.find('.') == std::string_view::npos || key.find("..") != std::string_view::npos) {
    return false;
  }
  for (char c : key) {
    if (!base::IsAsciiLower(c) && !base::IsAsciiDigit(c) && c != '.' && c != '_' && c != '-') {
      return false;
    }
  }
  return true;
}

const base::Value* Get(const PrefService& prefs, std::string_view key) {
  return IsKey(key) ? prefs.GetDict(kPref).Find(key) : nullptr;
}

std::optional<std::string> GetJson(const PrefService& prefs, std::string_view key) {
  const base::Value* value = Get(prefs, key);
  return value ? base::WriteJson(*value) : std::nullopt;
}

bool Set(PrefService& prefs, std::string_view key, base::Value value) {
  if (!IsKey(key)) {
    return false;
  }
  std::optional<std::string> json = base::WriteJson(value);
  if (!json || json->size() > kMaxValueBytes) {
    return false;
  }
  ScopedDictPrefUpdate(&prefs, kPref)->Set(key, std::move(value));
  return true;
}

bool SetJson(PrefService& prefs, std::string_view key, std::string_view json) {
  if (json.size() > kMaxValueBytes) {
    return false;
  }
  std::optional<base::Value> value = base::JSONReader::Read(json, base::JSON_PARSE_RFC);
  return value && Set(prefs, key, std::move(*value));
}

bool Remove(PrefService& prefs, std::string_view key) {
  if (!Get(prefs, key)) {
    return false;
  }
  return ScopedDictPrefUpdate(&prefs, kPref)->Remove(key);
}

}
