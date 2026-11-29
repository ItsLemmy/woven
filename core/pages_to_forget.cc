#include "browser_core/pages_to_forget.h"

#include <memory>
#include <utility>
#include <vector>

#include "base/time/time.h"
#include "chrome/browser/history/history_service_factory.h"
#include "chrome/browser/profiles/profile.h"
#include "components/history/core/browser/history_service.h"
#include "components/keyed_service/core/service_access_type.h"
#include "content/public/browser/browsing_data_filter_builder.h"
#include "content/public/browser/browsing_data_remover.h"

namespace browser_core {

void PagesToForget::Asked(const GURL& url) {
  if (!url.SchemeIsHTTPOrHTTPS()) {
    return;
  }
  pages_.insert(url);
  origins_.insert(url::Origin::Create(url));
}

void PagesToForget::Forget(Profile* profile) const {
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
  // Nothing waits on it: the tab is gone, and the removal runs to its end without it.
  using Remover = content::BrowsingDataRemover;
  profile->GetBrowsingDataRemover()->RemoveWithFilter(
      base::Time(), base::Time::Max(), Remover::DATA_TYPE_CACHE,
      Remover::ORIGIN_TYPE_UNPROTECTED_WEB, std::move(filter));
}

}  // namespace browser_core
