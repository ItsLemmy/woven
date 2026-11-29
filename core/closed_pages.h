#ifndef BROWSER_CORE_CLOSED_PAGES_H_
#define BROWSER_CORE_CLOSED_PAGES_H_

#include <set>

#include "base/memory/raw_ptr.h"
#include "base/scoped_observation.h"
#include "components/sessions/core/tab_restore_service.h"
#include "components/sessions/core/tab_restore_service_observer.h"

namespace browser_core {

// Takes the navigations of tabs that kept nothing out of the profile's recently closed tabs and
// windows, which Chromium's TabRestoreService records by itself as a window closes, with no flag a
// tab or window could set to keep it out. Each time the service's entries change it takes them out
// again, as a window that closes later, or with the quit, records them after the tab let them go;
// the service tells its observers of a new entry before it starts the timer that saves it, and
// rewrites its file after a deletion. Only these navigations go: a tab whose page is one of them
// goes whole, the rest of its window stays, and Chromium keeps a window left with one tab as that
// tab. The ids are in memory only: nothing logs or saves them.
class ClosedPages : public sessions::TabRestoreServiceObserver {
 public:
  explicit ClosedPages(sessions::TabRestoreService* service);
  ClosedPages(const ClosedPages&) = delete;
  ClosedPages& operator=(const ClosedPages&) = delete;
  ~ClosedPages() override;

  // Takes the navigations with these unique ids (NavigationEntry::GetUniqueID) out now and each
  // time the service's entries change after.
  void Forget(const std::set<int>& navigations);

  // sessions::TabRestoreServiceObserver:
  void TabRestoreServiceChanged(sessions::TabRestoreService* service) override;
  void TabRestoreServiceDestroyed(sessions::TabRestoreService* service) override;

 private:
  bool Forgets(const sessions::SerializedNavigationEntry& navigation) const;
  void TakeOut();

  raw_ptr<sessions::TabRestoreService> service_;
  std::set<int> navigations_;
  // The deletion tells the observers again, this one among them.
  bool taking_out_ = false;
  base::ScopedObservation<sessions::TabRestoreService, sessions::TabRestoreServiceObserver>
      observation_{this};
};

}  // namespace browser_core

#endif  // BROWSER_CORE_CLOSED_PAGES_H_
