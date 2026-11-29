// What a page in an agent's Space is refused, and which Space lists a tab a page or the browser
// opened, apart so browser_core_unittests tests the rules alone. The answer is where the page is
// and nothing else: no page and no agent's call says which.

#ifndef BROWSER_CORE_AGENT_SPACE_RULE_H_
#define BROWSER_CORE_AGENT_SPACE_RULE_H_

#include <stddef.h>
#include <stdint.h>

#include <string>
#include <string_view>
#include <vector>

#include "base/functional/callback.h"

namespace browser_core::agent_space_rule {

// The tab a page is in when it asks.
struct Tab {
  // In an agent's Space: a page of the agent's own, or a tab of the user's handed to it.
  bool agents = false;
  // The user holds it from the agent, as at a handoff or once they take it over.
  bool held = false;
};

// What a page asks of the browser that is the user's to give.
enum class Ask {
  // The clipboard's content, by a paste.
  kPaste,
  // A write to the clipboard, by a copy.
  kCopy,
  // The picker for a file or a folder of the user's.
  kFilePicker,
  // A USB, HID, serial or Bluetooth device the user gave the page's site.
  kDevice,
  // A link of the page's opened in a preview over the user's window: by a click that leaves a
  // pinned tab's site, a click with ⇧, or the row of the page's menu.
  kLinkPreview,
  // Picture in Picture: a video's or a document's window floating on the user's screen, and the
  // video at the app's media card.
  kPictureInPicture,
  // Media playing of the page's own accord, heard or muted, and not from a click on the page just
  // before, as one on a play control is (#4530): it would wake the browser, and may land in the
  // site's history of what the user watched.
  kAutoplay,
};

// Whether the browser refuses |ask| from a page in |tab|. Nothing in a tab of the user's. In an
// agent's Space the picker, a device and Picture in Picture always, and a paste, a copy, a link
// preview and autoplay unless the user holds the tab, so their own paste, copy, click and page work
// at a step they do themselves.
bool Refuses(Ask ask, const Tab& tab);

// Whether the page's menu has its row that opens a link in a preview, for a link that could open
// in one (|web_link|): never where the click itself would open none.
bool MenuHasLinkPreviewRow(bool web_link, const Tab& tab);

// A tab a page or the browser opened, as its window comes to list it.
struct Opened {
  // It was made for a Space, which every tab a page in an agent's Space opens is for that Space
  // from its making, and that Space is still there.
  bool made_for_a_space = false;
  bool its_space_is_there = false;
  // Its opener is in a Space of the user's now.
  bool opener_in_users_space = false;
  // The window it opened in shows a Space of the user's.
  bool window_shows_users_space = false;
  // Its profile has a Space of the user's.
  bool profile_has_users_space = false;
};

// Where its window lists it.
enum class Listed {
  kInTheSpaceItWasMadeFor,
  kInItsOpenersSpace,
  kInTheSpaceShown,
  // The first Space of the user's in its profile.
  kInTheUsersFirstSpace,
  // Nowhere: it's closed.
  kClosed,
};

// A tab made for a Space is listed there, or closed once that Space is gone: where its opener is by
// then says nothing, so a tab an agent's page opened is never listed in a Space of the user's. Any
// other is listed in a Space of the user's, its opener's first, then the one the window shows, then
// its profile's first, and never in an agent's, whichever the window shows and wherever its opener
// has gone: closed if its profile has none.
Listed ListedIn(const Opened& opened);

// A Space, as a tab with nowhere else to be listed finds it.
struct Candidate {
  bool agents = false;
  // A window's own, as a Little window's or a Blank Window's: only that window's tabs are its.
  bool a_windows_own = false;
  bool of_the_tabs_profile = false;
};

// Whether such a tab may be listed in it: a Space of the user's, of the tab's own profile, that is
// no window's own. The first that may is the user's first Space (Listed::kInTheUsersFirstSpace).
bool TakesATabWithNowhereElse(const Candidate& space);

// An agent's Space as the core looks for the one a tab opens in: its agent's id and its profile's
// folder, in the order the Spaces were made.
struct AgentSpace {
  std::string_view agent;
  std::string_view profile;
};

// Which of |spaces| is the agent |agent|'s in the profile whose folder is |profile|, or -1 for
// none. An agent has one Space a profile, the first made there. An empty |profile| asks for the
// agent's Space as before profiles were named: the last made, wherever it is (#4376).
int AgentSpaceIn(const std::vector<AgentSpace>& spaces,
                 std::string_view agent,
                 std::string_view profile);

// Which session of its profile an agent's Space there is in, or none for no Space.
enum class Session {
  kNone,
  // The profile's own, which keeps its history, cookies and cache.
  kProfiles,
  // Its private session's, made from a private window's Space, which keeps nothing (#4465).
  kPrivate,
};

// What a call to make an agent's Space in a profile does.
enum class Making {
  kMakes,
  // Gives the Space the agent has there.
  kGivesItsOwn,
  kRefuses,
};

// An agent has one Space a profile, in one of its sessions, |has|. A call asking for a Space in
// the session |asked|, kProfiles or kPrivate, gets the one it has there or a new one, and none if
// it has the other: no call for the profile's own gives the private session's Space, nor the
// other way round.
Making MakingIn(Session has, Session asked);

// A window as the core looks for the one whose Browser holds an agent's tab's page.
struct HostWindow {
  // A private window: its pages in its profile's private session.
  bool private_window = false;
  // It shows a Space of its own alone: a private window, a Little ilo window or a Blank Window.
  bool own = false;
  bool closing = false;
  // It shows a Space of the agent's Space's profile.
  bool of_the_profile = false;
  // It shows the agent's Space.
  bool shows_the_space = false;
};

// Which of |windows|, the most recently active first, holds the pages of an agent's Space in the
// session |session|, or -1 for none. A private session's are held by the most recently active
// private window of its profile that isn't closing, as only a private window has a Browser in
// that session, which ends with the last of them. A profile's own are held by a window with no
// Space of its own: the last that shows the agent's Space, else the first.
int HostIn(const std::vector<HostWindow>& windows, Session session);

// A move the user asks of a tab in an agent's Space in a private session, to a Space |to|.
struct PrivateMove {
  // |to| is an agent's.
  bool to_agents = false;
  // |to| is a private window's, whose pages are in its profile's private session.
  bool to_private_window = false;
  // |to| is of the agent's Space's profile.
  bool same_profile = false;
  // The session runs, with the window whose Space |to| is open and not closing.
  bool session_runs = false;
};

// Whether the tab moves, which keeps it for the user (#4465): only into a private window's Space
// of its profile while the session runs, its page as it is, as Chrome moves a tab between
// incognito windows. Never into the profile's own Spaces, whose history and cookies its page would
// reach, nor another profile's, nor an agent's, nor once the session has ended.
bool MovesOutOfPrivate(const PrivateMove& move);

// Whether a tab is the agent |agent|'s to list (bc_agent_list_tabs) and act on (bc_agent_may_act),
// |holder| the agent's id of the Space it's in, empty for one of the user's: only while it's in
// that agent's Space. So a tab the user has kept, moved to a Space of theirs, is the agent's no
// longer.
bool AgentHas(std::string_view agent, std::string_view holder);

// A move the user asks of a tab into an agent's Space in a private session (#4465).
struct PrivateGiveBack {
  // The tab is in a private window's Space, the user's, whose pages are in its profile's private
  // session.
  bool from_private_window = false;
  // The Space it goes to is an agent's in a private session.
  bool to_private_agents = false;
  // Both are of one profile, so one private session.
  bool same_profile = false;
  // The session runs: the tab's window is open and not closing, and the agent's Space stays.
  bool session_runs = false;
};

// Whether the tab moves, which gives a private thread's page the user kept back to its thread:
// only from a private window's Space into an agent's Space of that profile's private session while
// it runs, its page as it is, as Chrome moves a tab between incognito windows. Never from the
// profile's own Spaces, whose history and cookies the page has, nor another profile's session, nor
// into an agent's Space of the profile's own, nor once the session has ended.
bool MovesIntoPrivate(const PrivateGiveBack& move);

// Whether a tab may open in a Space of the profile whose folder is |profile| when Chrome gives the
// profile whose folder is |given|: only that one. Chrome gives the first profile for one that
// hasn't loaded, and a page opened there would use another profile's sign-ins.
bool OpensIn(std::string_view profile, std::string_view given);

// A profile as the pick for an agent's tab weighs it (#4376, bc_profile_pick_for_site).
struct PickCandidate {
  uint64_t profile = 0;
  // Its place among the profiles the app gave, which breaks a tie.
  size_t order = 0;
  // Read only where its history has loaded, and never a private session's, which keeps none.
  bool loaded = false;
  bool private_session = false;
  // Its last visit to the URL's site, microseconds since 1970, or 0 for none.
  int64_t last_visit = 0;
};

// The profile whose history visited the site last, of those loaded and not private, the first
// given on a tie; or 0 for none.
uint64_t Picked(const std::vector<PickCandidate>& candidates);

// The hosts a pick for a page at |host| reads each profile's history for, by the history's own
// index of addresses rather than every row: the page's host, its site, and the site's www host,
// each once.
std::vector<std::string> PickHosts(std::string_view host, std::string_view site);

// One profile's answer to a pick, which comes exactly once: the newest visit it read, in
// microseconds, or 0 if it's dropped unanswered, as a read is when its profile's history shuts
// down first. So a pick always ends, whatever becomes of each profile's read.
class PickAnswer {
 public:
  explicit PickAnswer(base::OnceCallback<void(int64_t)> answer);
  ~PickAnswer();
  PickAnswer(const PickAnswer&) = delete;
  PickAnswer& operator=(const PickAnswer&) = delete;

  void Answer(int64_t last_visit);

 private:
  base::OnceCallback<void(int64_t)> answer_;
};

}  // namespace browser_core::agent_space_rule

#endif  // BROWSER_CORE_AGENT_SPACE_RULE_H_
