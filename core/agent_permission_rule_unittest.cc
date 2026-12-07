#include "browser_core/agent_permission_rule.h"

#include <cstdint>
#include <set>
#include <string>
#include <string_view>
#include <utility>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::agent_permission_rule {
namespace {

Kind KindAt(size_t at) {
  return static_cast<Kind>(at);
}

TEST(AgentPermissionRule, TheKindsTheAppHasASentenceForKeepTheirWords) {
  EXPECT_STREQ(CodeWord(Kind::kCamera), "camera");
  EXPECT_STREQ(CodeWord(Kind::kCameraPanTiltZoom), "camera_pan_tilt_zoom");
  EXPECT_STREQ(CodeWord(Kind::kMicrophone), "microphone");
  EXPECT_STREQ(CodeWord(Kind::kLocation), "location");
  EXPECT_STREQ(CodeWord(Kind::kClipboardRead), "clipboard_read");
  EXPECT_STREQ(CodeWord(Kind::kClipboardWrite), "clipboard_write");
  EXPECT_STREQ(CodeWord(Kind::kScreenCapture), "screen_capture");
  EXPECT_STREQ(CodeWord(Kind::kNotifications), "notifications");
  EXPECT_STREQ(CodeWord(Kind::kFilePicker), "file_picker");
  EXPECT_STREQ(kEntryAction, "request_permission ");
  EXPECT_STREQ(kEntryReason, "agent_space");
}

TEST(AgentPermissionRule, EveryRefusedKindHasACodeWordOfItsOwn) {
  std::set<std::string> words;
  for (size_t at = 0; at < kKinds; ++at) {
    if (KindAt(at) == Kind::kLeftAsToday) {
      continue;
    }
    const std::string word = CodeWord(KindAt(at));
    ASSERT_FALSE(word.empty()) << at;
    for (char letter : word) {
      EXPECT_TRUE((letter >= 'a' && letter <= 'z') || letter == '_') << word;
    }
    EXPECT_TRUE(words.insert(word).second) << word;
  }
}

TEST(AgentPermissionRule, ADocumentHasOneEntryPerKind) {
  EntriesMade made;
  EXPECT_TRUE(made.First(Kind::kCamera));
  EXPECT_FALSE(made.First(Kind::kCamera));
  EXPECT_TRUE(made.First(Kind::kMicrophone));
  EXPECT_FALSE(made.First(Kind::kCamera));
  EXPECT_FALSE(made.First(Kind::kMicrophone));
  EntriesMade next;
  EXPECT_TRUE(next.First(Kind::kCamera));
}

TEST(AgentPermissionRule, AnEntryForAQuestionCancelledInTheUsersHoldCountsApart) {
  EntriesMade made;
  EXPECT_TRUE(made.First(Kind::kCamera));
  EXPECT_TRUE(made.First(Kind::kCamera, kEntryReasonUsersHold));
  EXPECT_FALSE(made.First(Kind::kCamera, kEntryReasonUsersHold));
  EXPECT_FALSE(made.First(Kind::kCamera));
  EXPECT_FALSE(made.First(Kind::kCamera, kEntryReason));
  EXPECT_TRUE(made.First(Kind::kMicrophone, kEntryReasonUsersHold));
  EXPECT_TRUE(made.First(Kind::kMicrophone));
}

TEST(AgentPermissionRule, ASelectsListIsAShutField) {
  EXPECT_EQ(ShutFieldOf({.tag = "SELECT"}), ShutField::kSelect);
  EXPECT_EQ(ShutFieldOf({.tag = "SELECT", .size = "1"}), ShutField::kSelect);
  EXPECT_EQ(ShutFieldOf({.tag = "SELECT", .size = "none"}), ShutField::kSelect);
}

TEST(AgentPermissionRule, ADateOrTimeFieldIsAShutField) {
  for (std::string_view type : {"date", "datetime-local", "month", "week", "time", "DATE"}) {
    EXPECT_EQ(ShutFieldOf({.tag = "INPUT", .type = type}), ShutField::kDateOrTime) << type;
  }
}

TEST(AgentPermissionRule, AColorFieldIsAShutField) {
  EXPECT_EQ(ShutFieldOf({.tag = "INPUT", .type = "color"}), ShutField::kColor);
  EXPECT_EQ(ShutFieldOf({.tag = "INPUT", .type = "Color"}), ShutField::kColor);
}

TEST(AgentPermissionRule, ASelectThatDrawsItsListInThePageIsNoShutField) {
  EXPECT_EQ(ShutFieldOf({.tag = "SELECT", .multiple = true}), ShutField::kNone);
  for (std::string_view size : {"2", "10", " +4", "02", "3 lines"}) {
    EXPECT_EQ(ShutFieldOf({.tag = "SELECT", .size = size}), ShutField::kNone) << size;
  }
  for (std::string_view size : {"", "0", "1", "01", "-3", "+1"}) {
    EXPECT_EQ(ShutFieldOf({.tag = "SELECT", .size = size}), ShutField::kSelect) << size;
  }
}

TEST(AgentPermissionRule, AnyOtherElementIsNoShutField) {
  for (std::string_view type : {"", "text", "datetime", "range", "file", "dates", "colour"}) {
    EXPECT_EQ(ShutFieldOf({.tag = "INPUT", .type = type}), ShutField::kNone) << type;
  }
  EXPECT_EQ(ShutFieldOf({.tag = "DIV", .type = "date"}), ShutField::kNone);
  EXPECT_EQ(ShutFieldOf({.tag = "BUTTON", .type = "color"}), ShutField::kNone);
  EXPECT_EQ(ShutFieldOf({.tag = "select"}), ShutField::kNone);
  EXPECT_EQ(ShutFieldOf({.tag = ""}), ShutField::kNone);
}

TEST(AgentPermissionRule, EachShutFieldHasACodeWordOfItsOwn) {
  EXPECT_EQ(ShutWord(ShutField::kNone), "");
  EXPECT_EQ(ShutWord(ShutField::kSelect), "select");
  EXPECT_EQ(ShutWord(ShutField::kDateOrTime), "date_time");
  EXPECT_EQ(ShutWord(ShutField::kColor), "color");
}

TEST(AgentPermissionRule, EveryPairOfEntriesIsFirstOnlyForItsOwnKindAndReason) {
  const std::string_view reasons[] = {kEntryReason, kEntryReasonUsersHold};
  size_t pairs = 0;
  for (size_t first = 0; first < kKinds * 2; ++first) {
    for (size_t second = 0; second < kKinds * 2; ++second) {
      EntriesMade made;
      EXPECT_TRUE(made.First(KindAt(first / 2), reasons[first % 2])) << first;
      EXPECT_EQ(made.First(KindAt(second / 2), reasons[second % 2]), first != second)
          << first << " " << second;
      EXPECT_FALSE(made.First(KindAt(second / 2), reasons[second % 2])) << first << " " << second;
      ++pairs;
    }
  }
  EXPECT_EQ(pairs, kKinds * kKinds * 4);
}

TEST(AgentPermissionRule, ALongRunOfEntriesIsFirstOncePerKindAndReason) {
  const std::string_view reasons[] = {kEntryReason, kEntryReasonUsersHold, "elsewhere"};
  uint64_t seed = 0x5eed;
  const auto next = [&seed] {
    uint64_t z = (seed += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return z ^ (z >> 31);
  };
  for (int run = 0; run < 64; ++run) {
    EntriesMade made;
    std::set<std::pair<size_t, bool>> seen;
    size_t firsts = 0;
    for (int call = 0; call < 512; ++call) {
      const size_t at = next() % kKinds;
      const std::string_view reason = reasons[next() % 3];
      const bool apart = reason == kEntryReasonUsersHold;
      const bool first = made.First(KindAt(at), reason);
      EXPECT_EQ(first, seen.insert({at, apart}).second) << run << " " << call;
      firsts += first;
    }
    EXPECT_EQ(firsts, seen.size()) << run;
    EXPECT_LE(firsts, kKinds * 2) << run;
  }
}

}
}
