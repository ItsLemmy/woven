#include "browser_core/agent_space_rule.h"

#include <memory>
#include <vector>

#include "base/functional/bind.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::agent_space_rule {
namespace {

constexpr Ask kAsks[] = {Ask::kPaste,       Ask::kCopy,
                         Ask::kFilePicker,  Ask::kDevice,
                         Ask::kLinkPreview, Ask::kPictureInPicture,
                         Ask::kAutoplay};

TEST(AgentSpaceRuleTest, ATabOfTheUsersIsRefusedNothing) {
  for (Ask ask : kAsks) {
    EXPECT_FALSE(Refuses(ask, {.agents = false, .held = false}));
    EXPECT_FALSE(Refuses(ask, {.agents = false, .held = true}));
  }
}

TEST(AgentSpaceRuleTest, APageInAnAgentsSpaceIsRefusedEachOfThem) {
  for (Ask ask : kAsks) {
    EXPECT_TRUE(Refuses(ask, {.agents = true, .held = false}));
  }
}

// At a step the user does themselves, what they paste is theirs to paste.
TEST(AgentSpaceRuleTest, AHeldTabTakesTheUsersPaste) {
  EXPECT_FALSE(Refuses(Ask::kPaste, {.agents = true, .held = true}));
}

// And what they copy there is theirs to copy.
TEST(AgentSpaceRuleTest, AHeldTabTakesTheUsersCopy) {
  EXPECT_FALSE(Refuses(Ask::kCopy, {.agents = true, .held = true}));
}

// A thread's page doesn't play media of its own accord, where a page of the user's does (#4530).
TEST(AgentSpaceRuleTest, AThreadsTabIsRefusedAutoplayWhereTheUsersIsNot) {
  EXPECT_TRUE(Refuses(Ask::kAutoplay, {.agents = true, .held = false}));
  EXPECT_FALSE(Refuses(Ask::kAutoplay, {.agents = false, .held = false}));
}

// While they hold it, the page is theirs, and plays as one of theirs does.
TEST(AgentSpaceRuleTest, AHeldTabAutoplaysAsTheUsersDoes) {
  EXPECT_FALSE(Refuses(Ask::kAutoplay, {.agents = true, .held = true}));
}

// A file picked while they hold the tab would stay the page's once the agent has it again.
TEST(AgentSpaceRuleTest, AHeldTabStillGetsNoFilePicker) {
  EXPECT_TRUE(Refuses(Ask::kFilePicker, {.agents = true, .held = true}));
}

// A device opened while they hold the tab would stay open once the agent has it again.
TEST(AgentSpaceRuleTest, AHeldTabStillGetsNoDevice) {
  EXPECT_TRUE(Refuses(Ask::kDevice, {.agents = true, .held = true}));
}

// A window opened while they hold the tab would stay on their screen once the agent has it again.
TEST(AgentSpaceRuleTest, AHeldTabStillGetsNoPictureInPicture) {
  EXPECT_TRUE(Refuses(Ask::kPictureInPicture, {.agents = true, .held = true}));
}

// A link the user clicks at a step they do themselves opens in a preview as in a tab of theirs.
TEST(AgentSpaceRuleTest, AHeldTabOpensTheUsersLinkPreview) {
  EXPECT_FALSE(Refuses(Ask::kLinkPreview, {.agents = true, .held = true}));
}

TEST(AgentSpaceRuleTest, ThePageMenuHasNoLinkPreviewRowInAnAgentsSpace) {
  EXPECT_FALSE(MenuHasLinkPreviewRow(/*web_link=*/true, {.agents = true, .held = false}));
}

TEST(AgentSpaceRuleTest, ThePageMenuHasTheLinkPreviewRowForAWebLinkWhereTheClickOpensOne) {
  EXPECT_TRUE(MenuHasLinkPreviewRow(/*web_link=*/true, {.agents = false, .held = false}));
  EXPECT_TRUE(MenuHasLinkPreviewRow(/*web_link=*/true, {.agents = true, .held = true}));
  EXPECT_FALSE(MenuHasLinkPreviewRow(/*web_link=*/false, {.agents = false, .held = false}));
}

TEST(AgentSpaceRuleTest, ATabMadeForASpaceIsListedThere) {
  // Wherever its opener is by then, and whichever Space the window shows.
  EXPECT_EQ(Listed::kInTheSpaceItWasMadeFor, ListedIn({.made_for_a_space = true,
                                                       .its_space_is_there = true,
                                                       .opener_in_users_space = true,
                                                       .window_shows_users_space = true,
                                                       .profile_has_users_space = true}));
}

TEST(AgentSpaceRuleTest, ATabWhoseSpaceIsGoneIsClosed) {
  EXPECT_EQ(Listed::kClosed, ListedIn({.made_for_a_space = true,
                                       .its_space_is_there = false,
                                       .opener_in_users_space = true,
                                       .window_shows_users_space = true,
                                       .profile_has_users_space = true}));
}

TEST(AgentSpaceRuleTest, ATabAUsersPageOpenedIsListedInItsOpenersSpace) {
  EXPECT_EQ(Listed::kInItsOpenersSpace, ListedIn({.opener_in_users_space = true,
                                                  .window_shows_users_space = false,
                                                  .profile_has_users_space = true}));
}

// One with no opener, or whose opener is in an agent's Space by now.
TEST(AgentSpaceRuleTest, ATabWithNoOpenerOfTheUsersIsListedInTheUsersSpaceTheWindowShows) {
  EXPECT_EQ(Listed::kInTheSpaceShown,
            ListedIn({.window_shows_users_space = true, .profile_has_users_space = true}));
}

// The window shows an agent's Space: the tab isn't the agent's for that.
TEST(AgentSpaceRuleTest, ATabOpenedWhileTheWindowShowsAnAgentsSpaceIsListedInTheUsersFirst) {
  EXPECT_EQ(Listed::kInTheUsersFirstSpace, ListedIn({.profile_has_users_space = true}));
}

TEST(AgentSpaceRuleTest, ATabWithNoSpaceOfTheUsersToGoToIsClosed) {
  EXPECT_EQ(Listed::kClosed, ListedIn({}));
}

TEST(AgentSpaceRuleTest, ATabWithNowhereElseGoesToASpaceOfTheUsersInItsProfile) {
  EXPECT_TRUE(TakesATabWithNowhereElse({.of_the_tabs_profile = true}));
}

TEST(AgentSpaceRuleTest, ATabWithNowhereElseNeverGoesToAnAgentsSpace) {
  EXPECT_FALSE(TakesATabWithNowhereElse({.agents = true, .of_the_tabs_profile = true}));
}

// A Little window's or a Blank Window's.
TEST(AgentSpaceRuleTest, ATabWithNowhereElseNeverGoesToAWindowsOwnSpace) {
  EXPECT_FALSE(TakesATabWithNowhereElse({.a_windows_own = true, .of_the_tabs_profile = true}));
}

TEST(AgentSpaceRuleTest, ATabWithNowhereElseNeverGoesToAnotherProfilesSpace) {
  EXPECT_FALSE(TakesATabWithNowhereElse({}));
}

// An agent has a Space in each profile it works in (#4376): a tab asked for in a profile goes to
// that profile's Space, never to another profile's, and another agent's Space is never its.
TEST(AgentSpaceRuleTest, AnAgentsTabGoesToItsSpaceInTheProfileAsked) {
  const std::vector<AgentSpace> spaces = {
      {.agent = "app", .profile = "Default"},
      {.agent = "other", .profile = "Profile 2"},
      {.agent = "app", .profile = "Profile 2"},
  };
  EXPECT_EQ(AgentSpaceIn(spaces, "app", "Default"), 0);
  EXPECT_EQ(AgentSpaceIn(spaces, "app", "Profile 2"), 2);
  EXPECT_EQ(AgentSpaceIn(spaces, "other", "Default"), -1);
  EXPECT_EQ(AgentSpaceIn(spaces, "app", "Profile 3"), -1);
  EXPECT_EQ(AgentSpaceIn(spaces, "", "Default"), -1);
}

// One Space a profile: the first made there is the agent's, so a second call finds it.
TEST(AgentSpaceRuleTest, TheFirstSpaceInAProfileIsTheAgents) {
  const std::vector<AgentSpace> spaces = {
      {.agent = "app", .profile = "Default"},
      {.agent = "app", .profile = "Default"},
  };
  EXPECT_EQ(AgentSpaceIn(spaces, "app", "Default"), 0);
}

// With no profile named, the agent's Space is found as before profiles were: the last made, which
// for a thread's agent is its one Space, in whatever profile it was made.
TEST(AgentSpaceRuleTest, NoProfileFindsTheLastMade) {
  const std::vector<AgentSpace> spaces = {
      {.agent = "task-1", .profile = "Profile 2"},
      {.agent = "app", .profile = "Default"},
  };
  EXPECT_EQ(AgentSpaceIn(spaces, "task-1", ""), 0);
  EXPECT_EQ(AgentSpaceIn(spaces, "app", ""), 1);
  EXPECT_EQ(AgentSpaceIn({}, "app", ""), -1);
}

// A Space's tab opens only in its own profile: never in the one Chrome gives while it hasn't
// loaded, whose sign-ins aren't the ones the user picked.
TEST(AgentSpaceRuleTest, ATabOpensOnlyInItsSpacesOwnProfile) {
  EXPECT_TRUE(OpensIn("Profile 2", "Profile 2"));
  EXPECT_FALSE(OpensIn("Profile 2", "Default"));
  EXPECT_FALSE(OpensIn("", ""));
}

// The pick goes to the profile that visited the site last (#4376).
TEST(AgentSpaceRuleTest, ThePickIsTheProfileThatVisitedTheSiteLast) {
  EXPECT_EQ(Picked({{.profile = 1, .order = 0, .loaded = true, .last_visit = 100},
                    {.profile = 2, .order = 1, .loaded = true, .last_visit = 300},
                    {.profile = 3, .order = 2, .loaded = true, .last_visit = 200}}),
            2u);
}

// A tie goes to the profile given first, whichever history answered first.
TEST(AgentSpaceRuleTest, ATieGoesToTheProfileGivenFirst) {
  EXPECT_EQ(Picked({{.profile = 3, .order = 1, .loaded = true, .last_visit = 100},
                    {.profile = 2, .order = 0, .loaded = true, .last_visit = 100}}),
            2u);
}

// No profile that visited the site is no pick, and the app's window decides.
TEST(AgentSpaceRuleTest, NoVisitIsNoPick) {
  EXPECT_EQ(Picked({}), 0u);
  EXPECT_EQ(Picked({{.profile = 1, .loaded = true, .last_visit = 0}}), 0u);
}

// A private session is never picked, however recent its visit, and neither is a profile whose
// history hasn't loaded: the pick never loads one to look.
TEST(AgentSpaceRuleTest, APrivateOrUnloadedProfileIsNeverPicked) {
  EXPECT_EQ(Picked({{.profile = 1, .order = 0, .loaded = true, .last_visit = 100},
                    {.profile = 2, .order = 1, .loaded = true, .private_session = true,
                     .last_visit = 900},
                    {.profile = 3, .order = 2, .loaded = false, .last_visit = 800}}),
            1u);
  EXPECT_EQ(Picked({{.profile = 2, .loaded = true, .private_session = true, .last_visit = 9}}),
            0u);
}

TEST(AgentSpaceRuleTest, APickReadsThePagesHostItsSiteAndTheSitesWwwHostOnce) {
  EXPECT_EQ(PickHosts("mail.example.com", "example.com"),
            (std::vector<std::string>{"mail.example.com", "example.com", "www.example.com"}));
  EXPECT_EQ(PickHosts("www.example.com", "example.com"),
            (std::vector<std::string>{"www.example.com", "example.com"}));
  EXPECT_EQ(PickHosts("localhost", "localhost"),
            (std::vector<std::string>{"localhost", "www.localhost"}));
  EXPECT_TRUE(PickHosts("", "").empty());
}

TEST(AgentSpaceRuleTest, AnAgentWithNoSpaceInAProfileGetsOneInTheSessionAsked) {
  EXPECT_EQ(MakingIn(Session::kNone, Session::kProfiles), Making::kMakes);
  EXPECT_EQ(MakingIn(Session::kNone, Session::kPrivate), Making::kMakes);
}

TEST(AgentSpaceRuleTest, AnAgentGetsTheSpaceItHasInTheSessionAsked) {
  EXPECT_EQ(MakingIn(Session::kProfiles, Session::kProfiles), Making::kGivesItsOwn);
  EXPECT_EQ(MakingIn(Session::kPrivate, Session::kPrivate), Making::kGivesItsOwn);
}

// A private window's thread never works in the profile's history and cookies, and no call for the
// profile's own Space hands out one whose pages are private (#4465).
TEST(AgentSpaceRuleTest, NoCallGivesAnAgentsSpaceOfTheProfilesOtherSession) {
  EXPECT_EQ(MakingIn(Session::kProfiles, Session::kPrivate), Making::kRefuses);
  EXPECT_EQ(MakingIn(Session::kPrivate, Session::kProfiles), Making::kRefuses);
}

TEST(AgentSpaceRuleTest, AnAgentsSpaceOfTheProfileIsHeldByAWindowOfTheUsersSpaces) {
  // The first window of the user's Spaces, as none shows the agent's.
  EXPECT_EQ(HostIn({{.private_window = true, .own = true, .of_the_profile = true},
                    {.of_the_profile = true},
                    {}},
                   Session::kProfiles),
            1);
  // The last that shows the agent's Space.
  EXPECT_EQ(
      HostIn({{}, {.shows_the_space = true}, {}, {.shows_the_space = true}}, Session::kProfiles),
      3);
  // Never a Little ilo window or a private one.
  EXPECT_EQ(HostIn({{.own = true}, {.private_window = true, .own = true}}, Session::kProfiles), -1);
}

TEST(AgentSpaceRuleTest, AnAgentsPrivateSpaceIsHeldByAPrivateWindowOfItsProfile) {
  EXPECT_EQ(HostIn({{.of_the_profile = true, .shows_the_space = true},
                    {.own = true, .of_the_profile = true},
                    {.private_window = true, .own = true},
                    {.private_window = true, .own = true, .closing = true, .of_the_profile = true},
                    {.private_window = true, .own = true, .of_the_profile = true},
                    {.private_window = true, .own = true, .of_the_profile = true}},
                   Session::kPrivate),
            4);
}

// With no private window of its profile open, its session has ended, and nothing holds its pages.
TEST(AgentSpaceRuleTest, AnAgentsPrivateSpaceIsHeldByNoOtherWindow) {
  EXPECT_EQ(HostIn({{.of_the_profile = true, .shows_the_space = true},
                    {.own = true, .of_the_profile = true},
                    {.private_window = true, .own = true},
                    {.private_window = true, .own = true, .closing = true, .of_the_profile = true}},
                   Session::kPrivate),
            -1);
  EXPECT_EQ(HostIn({}, Session::kPrivate), -1);
  EXPECT_EQ(HostIn({{.private_window = true, .own = true, .of_the_profile = true}}, Session::kNone),
            -1);
}

// The user keeps a private thread's page in a private window of its profile, its page as it is,
// as Chrome moves a tab between incognito windows (#4465).
TEST(AgentSpaceRuleTest, AnAgentsPrivatePageMovesToAPrivateWindowOfItsProfile) {
  EXPECT_TRUE(
      MovesOutOfPrivate({.to_private_window = true, .same_profile = true, .session_runs = true}));
}

// Where its page would read and write the profile's own history and cookies.
TEST(AgentSpaceRuleTest, AnAgentsPrivatePageNeverMovesToTheProfilesOwnSpaces) {
  EXPECT_FALSE(MovesOutOfPrivate({.same_profile = true, .session_runs = true}));
}

TEST(AgentSpaceRuleTest, AnAgentsPrivatePageNeverMovesToAnotherProfile) {
  EXPECT_FALSE(MovesOutOfPrivate({.to_private_window = true, .session_runs = true}));
  EXPECT_FALSE(MovesOutOfPrivate({.session_runs = true}));
}

// Its own or another's, whichever session that's in.
TEST(AgentSpaceRuleTest, AnAgentsPrivatePageNeverMovesToAnAgentsSpace) {
  EXPECT_FALSE(MovesOutOfPrivate({.to_agents = true, .same_profile = true, .session_runs = true}));
  EXPECT_FALSE(MovesOutOfPrivate(
      {.to_agents = true, .to_private_window = true, .same_profile = true, .session_runs = true}));
}

// Once the session has ended, or the window it would go to is closing, there's nowhere for its
// page to go as it is.
TEST(AgentSpaceRuleTest, AnAgentsPrivatePageNeverMovesOnceItsSessionHasEnded) {
  EXPECT_FALSE(MovesOutOfPrivate({.to_private_window = true, .same_profile = true}));
}

TEST(AgentSpaceRuleTest, AnAgentHasATabOnlyInItsOwnSpace) {
  EXPECT_TRUE(AgentHas("app", "app"));
  EXPECT_FALSE(AgentHas("app", "other"));
  EXPECT_FALSE(AgentHas("", ""));
}

// Kept, the tab is in a private window's Space, the user's: the agent lists it no longer and its
// calls on it are refused.
TEST(AgentSpaceRuleTest, AnAgentHasNoPageTheUserKeptFromItsPrivateSpace) {
  ASSERT_TRUE(
      MovesOutOfPrivate({.to_private_window = true, .same_profile = true, .session_runs = true}));
  EXPECT_FALSE(AgentHas("app", /*holder=*/""));
}

// The user gives a private thread's page they kept in a private window back to its thread, its page
// as it is, in the session it never left (#4465).
TEST(AgentSpaceRuleTest, APrivateWindowsTabMovesIntoAnAgentsSpaceOfItsSession) {
  EXPECT_TRUE(MovesIntoPrivate({.from_private_window = true,
                                .to_private_agents = true,
                                .same_profile = true,
                                .session_runs = true}));
}

// A tab of the profile's own, with its history and cookies, never reaches a private session's page.
TEST(AgentSpaceRuleTest, NoTabOfTheProfilesOwnMovesIntoAnAgentsPrivateSpace) {
  EXPECT_FALSE(
      MovesIntoPrivate({.to_private_agents = true, .same_profile = true, .session_runs = true}));
}

// Another profile's private session is another session, whose cookies the page doesn't have.
TEST(AgentSpaceRuleTest, NoTabOfAnotherPrivateSessionMovesIntoAnAgentsPrivateSpace) {
  EXPECT_FALSE(MovesIntoPrivate(
      {.from_private_window = true, .to_private_agents = true, .session_runs = true}));
}

// Once its window is closing, or the agent's Space is going, the session has nowhere to keep it.
TEST(AgentSpaceRuleTest, NoTabMovesIntoAnAgentsPrivateSpaceOnceItsSessionHasEnded) {
  EXPECT_FALSE(MovesIntoPrivate(
      {.from_private_window = true, .to_private_agents = true, .same_profile = true}));
}

// A private page goes nowhere it would read or write the profile's own history and cookies: not an
// agent's Space of the profile's own, nor the user's Spaces of it, whichever profile.
TEST(AgentSpaceRuleTest, APrivateWindowsTabNeverMovesIntoAProfilesOwnSpace) {
  EXPECT_FALSE(
      MovesIntoPrivate({.from_private_window = true, .same_profile = true, .session_runs = true}));
  EXPECT_FALSE(MovesIntoPrivate({.from_private_window = true, .session_runs = true}));
}

TEST(AgentSpaceRuleTest, AProfilesAnswerComesOnceWithTheVisitItRead) {
  std::vector<int64_t> heard;
  {
    PickAnswer answer(base::BindOnce([](std::vector<int64_t>* heard,
                                        int64_t last) { heard->push_back(last); },
                                     &heard));
    answer.Answer(42);
    answer.Answer(7);
  }
  EXPECT_EQ(heard, std::vector<int64_t>{42});
}

// A profile whose history shuts down mid-read drops its task unrun: the pick still ends.
TEST(AgentSpaceRuleTest, AReadDroppedUnansweredAnswersNone) {
  std::vector<int64_t> heard;
  auto answer = std::make_unique<PickAnswer>(base::BindOnce(
      [](std::vector<int64_t>* heard, int64_t last) { heard->push_back(last); }, &heard));
  answer.reset();
  EXPECT_EQ(heard, std::vector<int64_t>{0});
}

}  // namespace
}  // namespace browser_core::agent_space_rule
