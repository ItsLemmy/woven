#ifndef BROWSER_CORE_PAGES_TO_FORGET_H_
#define BROWSER_CORE_PAGES_TO_FORGET_H_

#include <set>

#include "browser_core/public/browser_core.h"
#include "url/gurl.h"
#include "url/origin.h"

class Profile;

namespace browser_core {

// The addresses a tab's page asked for since bc_tab_keep_nothing, each hop of their redirects
// among them, which the profile loses as the tab closes. In memory only: nothing logs or saves
// them.
class PagesToForget {
 public:
  // Notes |url|, as the tab's page asks for it or a redirect takes it there. Only http(s) ones,
  // the only ones history or the disk cache keeps.
  void Asked(const GURL& url);

  // Deletes every address noted from |profile|'s history, which takes their visits, their
  // visited-link and their favicon entries with them, and clears the disk cache for each of their
  // origins, cache alone: their cookies and storage stay, as a login the page made is the user's.
  // A private profile keeps neither. |tab|, the one that closed, names it in the log line that says
  // the cache is clear.
  void Forget(Profile* profile, bc_id tab) const;

  const std::set<GURL>& pages() const { return pages_; }
  const std::set<url::Origin>& origins() const { return origins_; }

 private:
  std::set<GURL> pages_;
  std::set<url::Origin> origins_;
};

}  // namespace browser_core

#endif  // BROWSER_CORE_PAGES_TO_FORGET_H_
