// Which entries of its history a tab the user handed an agent (handed.h) may be taken to, and one
// the user gave back to a private thread after keeping it (bc_tab_move_to_space, #4465). The
// history the tab had when it was handed is the user's: the thread may be on the entry it was
// handed on and on those made since, and nothing takes the tab to another, whoever asks: the
// agent's back and forward, the app's, the page's history.back(), forward() and go(), or its
// navigation.back(), forward() and traverseTo(). Chromium takes them all through one function,
// which asks here first and says whether a page asked (chromium-core-history-traversal.patch).

#ifndef BROWSER_CORE_HANDED_HISTORY_H_
#define BROWSER_CORE_HANDED_HISTORY_H_

#include <cstdint>
#include <map>
#include <set>
#include <vector>

namespace browser_core::handed_history {

class Bound {
 public:
  // The tab was handed, the user handed it back after holding it, or its page was made again: its
  // history is |entries|, each by the id Chromium gave it (NavigationEntry::GetUniqueID), and it's
  // on |current|. Every entry but that one is the user's from here. An entry made later has an id
  // none of these had, so it's the thread's, whichever it replaced or cut off.
  void Set(const std::vector<int>& entries, int current);

  // Whether the tab may be taken to |entry|. While the user holds the tab (|held|: they took it
  // over, or the agent handed it off), they drive it, and the history is theirs: the browser's own
  // back, forward and go to an entry pass. A page's own traversal (|from_page|) is never a step of
  // theirs: an agent can put the tab in the user's hands at will, and a page it steered to could
  // then go to an entry of the user's by itself, for the thread to read once it's handed back.
  bool MayGoTo(int entry, bool held, bool from_page) const;

 private:
  std::set<int> users_;
};

// Each bound tab's Bound, by its id (bc_id), from when it comes into the agent's hands from the
// user's until it leaves the agent's Space or closes. Apart from what's kept of a handed tab, as a
// page given back to a private thread has no way back to a Space of the user's, yet the agent's
// reach into its history is a given tab's.
class Bounds {
 public:
  // |tab|'s history is bound as Bound::Set has it, from here or again: none for a tab without its
  // page, whose entries are bound as its page is made.
  void Set(uint64_t tab, const std::vector<int>& entries, int current);

  // Whether |tab| is bound.
  bool Has(uint64_t tab) const;

  // Bound::MayGoTo for a bound tab. Any entry for one that isn't, whose history is all its own.
  bool MayGoTo(uint64_t tab, int entry, bool held, bool from_page) const;

  // |tab| left the agent's Space, or closed. Whether it was bound.
  bool Free(uint64_t tab);

 private:
  std::map<uint64_t, Bound> bound_;
};

}  // namespace browser_core::handed_history

#endif  // BROWSER_CORE_HANDED_HISTORY_H_
