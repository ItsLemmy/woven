#include "browser_core/forget_pages.h"

#include <cstdint>
#include <memory>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/logging.h"
#include "base/scoped_observation.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "chrome/browser/history/history_service_factory.h"
#include "chrome/browser/profiles/profile.h"
#include "components/history/core/browser/history_service.h"
#include "components/keep_alive_registry/keep_alive_types.h"
#include "components/keep_alive_registry/scoped_keep_alive.h"
#include "components/keyed_service/core/service_access_type.h"
#include "content/public/browser/browsing_data_filter_builder.h"
#include "content/public/browser/browsing_data_remover.h"

namespace browser_core {

namespace {

// A quit waits this long at most for a cache to clear.
constexpr base::TimeDelta kClearLimit = base::Seconds(5);

// Says the cache is clear once the remover's task is done, then goes. check.sh waits for its line,
// which names no address. Until then, or kClearLimit, it holds the browser up, so a quit with the
// tab open ends only once its profile has let the pages go: the run loop goes on, and the profile
// stays, while it's held.
class WhenClear : public content::BrowsingDataRemover::Observer {
 public:
  WhenClear(content::BrowsingDataRemover* remover, bc_id tab)
      : tab_(tab),
        held_(KeepAliveOrigin::APP_CONTROLLER, KeepAliveRestartOption::DISABLED) {
    observation_.Observe(remover);
    limit_.Start(FROM_HERE, kClearLimit,
                 base::BindOnce(&WhenClear::RanOut, base::Unretained(this)));
  }

  void OnBrowsingDataRemoverDone(uint64_t failed_data_types) override {
    LOG(ERROR) << "browser: tab " << tab_ << " kept nothing";
    delete this;
  }

 private:
  // Goes with its observing, and the keep-alive, so a remover that never replies keeps no
  // observer to the profile's end; a late reply finds none, as the remover tells only the
  // observers it still has (BrowsingDataRemoverImpl::Notify's HasObserver test).
  void RanOut() {
    LOG(ERROR) << "browser: tab " << tab_ << " still clearing its cache";
    delete this;
  }

  const bc_id tab_;
  ScopedKeepAlive held_;
  base::OneShotTimer limit_;
  base::ScopedObservation<content::BrowsingDataRemover, content::BrowsingDataRemover::Observer>
      observation_{this};
};

}  // namespace

void ForgetPages(const PagesToForget& pages, Profile* profile, bc_id tab) {
  if (!profile || profile->IsOffTheRecord() || pages.pages().empty()) {
    return;
  }
  // History's deletion tells its observers, so the visited links and the favicons the pages had go
  // with them.
  if (history::HistoryService* history =
          HistoryServiceFactory::GetForProfile(profile, ServiceAccessType::EXPLICIT_ACCESS)) {
    history->DeleteURLs(std::vector<GURL>(pages.pages().begin(), pages.pages().end()));
  }
  auto filter =
      content::BrowsingDataFilterBuilder::Create(content::BrowsingDataFilterBuilder::Mode::kDelete);
  for (const url::Origin& origin : pages.origins()) {
    filter->AddOrigin(origin);
  }
  // The tab is gone, and the removal runs to its end without it.
  using Remover = content::BrowsingDataRemover;
  Remover* remover = profile->GetBrowsingDataRemover();
  remover->RemoveWithFilterAndReply(base::Time(), base::Time::Max(), Remover::DATA_TYPE_CACHE,
                                    Remover::ORIGIN_TYPE_UNPROTECTED_WEB, std::move(filter),
                                    new WhenClear(remover, tab));
}

}  // namespace browser_core
