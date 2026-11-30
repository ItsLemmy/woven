#include "browser_core/pref_bridge.h"

#include <optional>
#include <string>

#include "base/values.h"
#include "components/sync_preferences/testing_pref_service_syncable.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::pref_bridge {
namespace {

class PrefBridgeTest : public testing::Test {
 protected:
  void SetUp() override { RegisterPrefs(prefs_.registry()); }

  sync_preferences::TestingPrefServiceSyncable prefs_;
};

TEST_F(PrefBridgeTest, ASettingReadsBackAsItWasWritten) {
  ASSERT_TRUE(Set(prefs_, "sidebar.width", base::Value(240)));
  ASSERT_TRUE(Set(prefs_, "sidebar.shown", base::Value(true)));
  ASSERT_TRUE(Set(prefs_, "theme.name", base::Value("dusk")));
  ASSERT_TRUE(SetJson(prefs_, "command_bar.recent", R"(["a", {"b": 2}])"));

  EXPECT_EQ(Get(prefs_, "sidebar.width")->GetIfInt(), 240);
  EXPECT_EQ(Get(prefs_, "sidebar.shown")->GetIfBool(), true);
  EXPECT_EQ(*Get(prefs_, "theme.name")->GetIfString(), "dusk");
  EXPECT_EQ(GetJson(prefs_, "command_bar.recent"), R"(["a",{"b":2}])");
  EXPECT_EQ(GetJson(prefs_, "sidebar.width"), "240");
}

TEST_F(PrefBridgeTest, AnUnsetSettingIsAbsent) {
  EXPECT_FALSE(Get(prefs_, "sidebar.width"));
  EXPECT_EQ(GetJson(prefs_, "sidebar.width"), std::nullopt);
}

TEST_F(PrefBridgeTest, WritingAgainReplacesTheValueAndItsType) {
  ASSERT_TRUE(Set(prefs_, "sidebar.width", base::Value(240)));
  ASSERT_TRUE(SetJson(prefs_, "sidebar.width", R"("wide")"));
  EXPECT_EQ(GetJson(prefs_, "sidebar.width"), R"("wide")");
}

TEST_F(PrefBridgeTest, RemovingForgetsOnlyThatSetting) {
  ASSERT_TRUE(Set(prefs_, "sidebar.width", base::Value(240)));
  ASSERT_TRUE(Set(prefs_, "sidebar.shown", base::Value(true)));
  EXPECT_TRUE(Remove(prefs_, "sidebar.width"));
  EXPECT_FALSE(Get(prefs_, "sidebar.width"));
  EXPECT_TRUE(Get(prefs_, "sidebar.shown"));
  EXPECT_FALSE(Remove(prefs_, "sidebar.width"));
}

TEST_F(PrefBridgeTest, NamespacesDontShareSettings) {
  ASSERT_TRUE(Set(prefs_, "sidebar.width", base::Value(240)));
  ASSERT_TRUE(Set(prefs_, "library.width", base::Value(600)));
  EXPECT_EQ(Get(prefs_, "sidebar.width")->GetIfInt(), 240);
  EXPECT_EQ(Get(prefs_, "library.width")->GetIfInt(), 600);
  EXPECT_FALSE(Get(prefs_, "sidebar"));
  EXPECT_TRUE(Remove(prefs_, "library.width"));
  EXPECT_EQ(Get(prefs_, "sidebar.width")->GetIfInt(), 240);
}

TEST_F(PrefBridgeTest, ADottedKeyIsOneSettingNotAPath) {
  ASSERT_TRUE(Set(prefs_, "sidebar.width", base::Value(240)));
  ASSERT_TRUE(Set(prefs_, "sidebar.width.max", base::Value(400)));
  EXPECT_EQ(Get(prefs_, "sidebar.width")->GetIfInt(), 240);
  EXPECT_EQ(Get(prefs_, "sidebar.width.max")->GetIfInt(), 400);
}

TEST_F(PrefBridgeTest, ProfilesKeepTheirOwnSettings) {
  sync_preferences::TestingPrefServiceSyncable other;
  RegisterPrefs(other.registry());
  ASSERT_TRUE(Set(prefs_, "sidebar.width", base::Value(240)));
  EXPECT_FALSE(Get(other, "sidebar.width"));
}

TEST_F(PrefBridgeTest, OnlyNamespacedKeysAreTaken) {
  for (const char* key : {"", "width", ".width", "sidebar.", "sidebar..width", "Sidebar.width",
                          "sidebar.wi dth", "sidebar/width"}) {
    EXPECT_FALSE(IsKey(key)) << key;
    EXPECT_FALSE(Set(prefs_, key, base::Value(1))) << key;
  }
  EXPECT_FALSE(IsKey(std::string(kMaxKeyBytes, 'a') + ".b"));
  EXPECT_TRUE(IsKey("command_bar.recent-2"));
  EXPECT_TRUE(prefs_.GetDict(kPref).empty());
}

TEST_F(PrefBridgeTest, BrokenOrOversizedValuesAreRefused) {
  EXPECT_FALSE(SetJson(prefs_, "sidebar.width", "{"));
  EXPECT_FALSE(SetJson(prefs_, "sidebar.width", ""));
  EXPECT_FALSE(Set(prefs_, "sidebar.width", base::Value(std::string(kMaxValueBytes, 'a'))));
  EXPECT_TRUE(prefs_.GetDict(kPref).empty());
}

}
}
