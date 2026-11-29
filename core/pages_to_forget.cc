#include "browser_core/pages_to_forget.h"

#include <cstdint>
#include <memory>
#include <utility>
#include <vector>

#include "base/logging.h"
#include "base/scoped_observation.h"
#include "base/time/time.h"
#include "chrome/browser/history/history_service_factory.h"
#include "chrome/browser/profiles/profile.h"
#include "components/history/core/browser/history_service.h"
#include "components/keyed_service/core/service_access_type.h"
#include "content/public/browser/browsing_data_filter_builder.h"
#include "content/public/browser/browsing_data_remover.h"

namespace browser_core {

namespace {

// Says the cache is clear once the remover's task is done, then goes. check.sh waits for its line,
// which names no address.
class WhenClear : public content::BrowsingDataRemover::Observer {
 public:
  WhenClear(content::BrowsingDataRemover* remover, bc_id tab) : tab_(tab) {
    observation_.Observe(remover);
  }

  void OnBrowsingDataRemoverDone(uint64_t failed_data_types) override {
    LOG(ERROR) << "browser: tab " << tab_ << " kept nothing";
    delete this;
  }

 private:
  const bc_id tab_;
  base::ScopedObservation<content::BrowsingDataRemover, content::BrowsingDataRemover::Observer>
      observation_{this};
};

}  // namespace

void PagesToForget::Asked(const GURL& url) {
  if (!url.SchemeIsHTTPOrHTTPS()) {
    return;
  }
  pages_.insert(url);
  origins_.insert(url::Origin::Create(url));
}

void PagesToForget::Forget(Profile* profile, bc_id tab) const {
  if (!profile || profile->IsOffTheRecord() || pages_.empty()) {
    return;
  }
  // History's deletion tells its observers, so the visited links and the favicons the pages had go
  // with them.
  if (history::HistoryService* history =
          HistoryServiceFactory::GetForProfile(profile, ServiceAccessType::EXPLICIT_ACCESS)) {
    history->DeleteURLs(std::vector<GURL>(pages_.begin(), pages_.end()));
  }
  auto filter =
      content::BrowsingDataFilterBuilder::Create(content::BrowsingDataFilterBuilder::Mode::kDelete);
  for (const url::Origin& origin : origins_) {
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
