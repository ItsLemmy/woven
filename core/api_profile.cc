#include <algorithm>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "base/files/file_path.h"
#include "base/functional/callback_helpers.h"
#include "base/strings/utf_string_conversions.h"
#include "base/time/time.h"
#include "browser_core/address_import.h"
#include "browser_core/api_internal.h"
#include "browser_core/auto_archive.h"
#include "browser_core/autofill_data.h"
#include "browser_core/history_import.h"
#include "browser_core/history_list.h"
#include "browser_core/notes.h"
#include "browser_core/passwords.h"
#include "browser_core/profile_reads.h"
#include "browser_core/profiles.h"
#include "browser_core/public/browser_core.h"
#include "browser_core/search.h"
#include "browser_core/secure_connections.h"
#include "build/build_config.h"
#include "chrome/browser/devtools/devtools_window.h"
#include "chrome/browser/download/download_prefs.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_commands.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/navigator/browser_navigator_params.h"
#include "chrome/browser/ui/navigator/browser_navigator_params_utils.h"
#include "components/autofill/core/common/autofill_prefs.h"
#include "components/password_manager/core/common/password_manager_pref_names.h"
#include "components/prefs/pref_service.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/navigation_handle.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "ui/base/clipboard/clipboard.h"
#include "ui/display/screen.h"
#include "ui/views/widget/widget.h"
#include "url/gurl.h"

using browser_core::api::CopyString;
using browser_core::api::LoadedProfile;

size_t bc_profiles(bc_id* profiles, size_t capacity) {
  const std::vector<bc_id> all = browser_core::Profiles();
  std::copy_n(all.begin(), std::min(capacity, all.size()), profiles);
  return all.size();
}

size_t bc_profile_name(bc_id profile, char* name, size_t capacity) {
  return CopyString(browser_core::ProfileName(profile), name, capacity);
}

bool bc_profile_rename(bc_id profile, const char* name) {
  return browser_core::RenameProfile(profile, name ? name : "");
}

bc_id bc_profile_create(const char* name) {
  return browser_core::CreateProfile(name ? name : "", base::DoNothing());
}

bool bc_profile_delete(bc_id profile) {
  return browser_core::DeleteProfile(profile);
}

size_t bc_profile_download_folder(bc_id profile_id, char* path, size_t capacity) {
  Profile* profile = browser_core::ProfileOrLoad(profile_id);
  return CopyString(
      profile ? DownloadPrefs::FromBrowserContext(profile)->DownloadPath().AsUTF8Unsafe() : "",
      path, capacity);
}

size_t bc_profile_dir(bc_id profile, char* path, size_t capacity) {
  return CopyString(browser_core::ProfileFolder(profile).AsUTF8Unsafe(), path, capacity);
}

bool bc_profile_set_download_folder(bc_id profile_id, const char* path) {
  Profile* profile = browser_core::ProfileOrLoad(profile_id);
  const base::FilePath folder = base::FilePath::FromUTF8Unsafe(path ? path : "");
  if (!profile || !folder.IsAbsolute()) {
    return false;
  }
  DownloadPrefs* prefs = DownloadPrefs::FromBrowserContext(profile);
  if (prefs->IsDownloadPathManaged()) {
    return false;
  }
  prefs->SetDownloadPath(folder);
  return true;
}

static const char* OfferPref(int what) {
  switch (what) {
    case BC_SAVE_PASSWORDS:
      return password_manager::prefs::kCredentialsEnableService;
    case BC_SAVE_ADDRESSES:
      return autofill::prefs::kAutofillProfileEnabled;
    case BC_SAVE_CARDS:
      return autofill::prefs::kAutofillCreditCardEnabled;
  }
  return nullptr;
}

bool bc_profile_offers_to_save(bc_id profile_id, int what, bool* offers) {
  Profile* profile = browser_core::ProfileOrLoad(profile_id);
  const char* pref = OfferPref(what);
  if (!profile || !pref || !offers) {
    return false;
  }
  *offers = profile->GetPrefs()->GetBoolean(pref);
  return true;
}

bool bc_profile_set_offers_to_save(bc_id profile_id, int what, bool offer) {
  Profile* profile = browser_core::ProfileOrLoad(profile_id);
  PrefService* prefs = profile ? profile->GetPrefs() : nullptr;
  const char* pref = OfferPref(what);
  if (!prefs || !pref || !prefs->IsUserModifiablePreference(pref)) {
    return false;
  }
  prefs->SetBoolean(pref, offer);
  return true;
}

bool bc_profile_secure_connections(bc_id profile, bool* on) {
  return browser_core::SecureConnections(browser_core::ProfileOrLoad(profile), on);
}

bool bc_profile_set_secure_connections(bc_id profile, bool on) {
  return browser_core::SetSecureConnections(browser_core::ProfileOrLoad(profile), on);
}

void bc_profile_read(bc_id profile,
                     uint64_t read,
                     const char* url,
                     size_t max_bytes,
                     int64_t timeout_ms) {
  browser_core::ReadOnProfile(profile, read, url ? GURL(url) : GURL(), max_bytes, timeout_ms);
}

size_t bc_profile_search_engines(bc_id profile, char* engines, size_t capacity) {
  return CopyString(browser_core::DefaultEngineChoices(browser_core::ProfileOrLoad(profile)),
                    engines, capacity);
}

size_t bc_profile_search_engine(bc_id profile, char* keyword, size_t capacity) {
  return CopyString(
      base::UTF16ToUTF8(browser_core::DefaultEngine(browser_core::ProfileOrLoad(profile))),
      keyword, capacity);
}

size_t bc_profile_search_url(bc_id profile_id, const char* text, char* url, size_t capacity) {
  Profile* profile = browser_core::ProfileOrLoad(profile_id);
  const GURL search =
      profile && text ? browser_core::SearchUrl(profile, std::u16string(), text) : GURL();
  return search.is_valid() ? CopyString(search.spec(), url, capacity) : 0;
}

bool bc_profile_set_search_engine(bc_id profile, const char* keyword) {
  return keyword && browser_core::SetDefaultEngine(browser_core::ProfileOrLoad(profile),
                                                   base::UTF8ToUTF16(keyword));
}

double bc_profile_archive_after(bc_id profile_id) {
  Profile* profile = browser_core::ProfileOrLoad(profile_id);
  if (!profile) {
    return 0;
  }
  const std::optional<base::TimeDelta> after = browser_core::ProfileArchiveAfter(profile);
  return after ? after->InSecondsF() : BC_ARCHIVE_NEVER;
}

bool bc_profile_set_archive_after(bc_id profile, double seconds) {
  if (seconds != BC_ARCHIVE_NEVER && !(seconds > 0)) {
    return false;
  }
  const std::optional<base::TimeDelta> after =
      seconds == BC_ARCHIVE_NEVER ? std::nullopt : std::optional(base::Seconds(seconds));
  return browser_core::SetProfileArchiveAfter(browser_core::ProfileOrLoad(profile), after);
}

bool bc_profile_sort_tabs(bc_id profile) {
  return browser_core::ProfileSortTabs(LoadedProfile(profile));
}

bool bc_profile_set_sort_tabs(bc_id profile, bool on) {
  return browser_core::SetProfileSortTabs(LoadedProfile(profile), on);
}

size_t bc_profile_notes_service(bc_id profile_id, char* service, size_t capacity) {
  Profile* profile = LoadedProfile(profile_id);
  return CopyString(profile ? browser_core::notes::Service(profile) : std::string(), service,
                    capacity);
}

void bc_profile_set_notes_service(bc_id profile_id, const char* service) {
  if (Profile* profile = LoadedProfile(profile_id); profile && service) {
    browser_core::notes::SetService(profile, service);
  }
}

bool bc_profile_add_history(bc_id profile, const bc_history_page* pages, size_t count) {
  return (pages || !count) &&
         browser_core::AddImportedHistory(LoadedProfile(profile), profile, pages, count);
}

bool bc_profile_list_history(bc_id profile,
                             uint64_t request,
                             int64_t before,
                             const char* text,
                             size_t max) {
  return browser_core::ListHistory(LoadedProfile(profile), profile, request, before, text, max);
}

void bc_profile_pick_for_site(const bc_id* profiles,
                              size_t count,
                              const char* url,
                              uint64_t request) {
  std::vector<std::pair<bc_id, Profile*>> given;
  given.reserve(profiles ? count : 0);
  for (size_t i = 0; profiles && i < count; ++i) {
    given.emplace_back(profiles[i], LoadedProfile(profiles[i]));
  }
  browser_core::PickProfileForSite(given, GURL(url ? url : ""), request);
}

bool bc_profile_add_addresses(bc_id profile, const bc_address* addresses, size_t count) {
  return (addresses || !count) &&
         browser_core::AddImportedAddresses(LoadedProfile(profile), profile, addresses, count);
}

void bc_profile_read_logins(bc_id profile) {
  browser_core::Passwords::Read(profile);
}

void bc_profile_remove_login(bc_id profile, const char* key, const char* username, bool never) {
  browser_core::Passwords::Remove(profile, key ? key : "", username ? username : "", never);
}

void bc_profile_read_autofill(bc_id profile) {
  browser_core::autofill_data::Read(profile);
}

void bc_profile_remove_autofill(bc_id profile, const char* key) {
  browser_core::autofill_data::Remove(profile, key ? key : "");
}

bool bc_profile_import_passwords(bc_id profile, const char* path) {
  return path && browser_core::Passwords::Import(profile, base::FilePath::FromUTF8Unsafe(path));
}
