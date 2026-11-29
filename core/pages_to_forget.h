#ifndef BROWSER_CORE_PAGES_TO_FORGET_H_
#define BROWSER_CORE_PAGES_TO_FORGET_H_

#include <set>

#include "url/gurl.h"
#include "url/origin.h"

namespace browser_core {

// The addresses a tab's page asked for since bc_tab_keep_nothing, each hop of their redirects
// among them, which the profile loses as the tab closes (ForgetPages). In memory only: nothing
// logs or saves them.
class PagesToForget {
 public:
  // Notes |url|, as the tab's page asks for it or a redirect takes it there. Only http(s) ones,
  // the only ones history or the disk cache keeps.
  void Asked(const GURL& url);

  // Notes the navigation entry with |unique_id| (NavigationEntry::GetUniqueID), as the tab's
  // history has it, which recently closed takes out (ClosedPages). 0 is no entry's.
  void Kept(int unique_id);

  const std::set<GURL>& pages() const { return pages_; }
  const std::set<url::Origin>& origins() const { return origins_; }
  const std::set<int>& navigations() const { return navigations_; }

 private:
  std::set<GURL> pages_;
  std::set<url::Origin> origins_;
  std::set<int> navigations_;
};

}  // namespace browser_core

#endif  // BROWSER_CORE_PAGES_TO_FORGET_H_
