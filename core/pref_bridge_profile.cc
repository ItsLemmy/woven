#include "browser_core/pref_bridge_profile.h"

#include <memory>

#include "base/no_destructor.h"
#include "browser_core/pref_bridge.h"
#include "chrome/browser/profiles/profile_keyed_service_factory.h"
#include "components/keyed_service/core/keyed_service.h"

namespace browser_core::pref_bridge {

namespace {

class PrefsFactory : public ProfileKeyedServiceFactory {
 public:
  static PrefsFactory* GetInstance() {
    static base::NoDestructor<PrefsFactory> instance;
    return instance.get();
  }

  PrefsFactory() : ProfileKeyedServiceFactory("BrowserCorePrefBridge") {}

 private:
  std::unique_ptr<KeyedService> BuildServiceInstanceForBrowserContext(
      content::BrowserContext* context) const override {
    return nullptr;
  }

  void RegisterProfilePrefs(user_prefs::PrefRegistrySyncable* registry) override {
    pref_bridge::RegisterPrefs(registry);
  }
};

}

void RegisterProfilePrefs() {
  PrefsFactory::GetInstance();
}

}
