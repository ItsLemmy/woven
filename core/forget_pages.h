#ifndef BROWSER_CORE_FORGET_PAGES_H_
#define BROWSER_CORE_FORGET_PAGES_H_

#include "browser_core/pages_to_forget.h"
#include "browser_core/public/browser_core.h"

class Profile;

namespace browser_core {

// Deletes every address |pages| noted from |profile|'s history, which takes their visits, their
// visited-link and their favicon entries with them, and clears the disk cache for each of their
// origins, cache alone: their cookies and storage stay, as a login the page made is the user's. A
// private profile keeps neither. Its navigations leave recently closed too, now and whenever a
// window records them later (ClosedPages). |tab|, the one that closed, names it in the log line
// that says the cache is clear.
void ForgetPages(const PagesToForget& pages, Profile* profile, bc_id tab);

}  // namespace browser_core

#endif  // BROWSER_CORE_FORGET_PAGES_H_
