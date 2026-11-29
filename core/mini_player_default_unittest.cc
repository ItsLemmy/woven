#include "browser_core/mini_player_default.h"

#include "base/memory/scoped_refptr.h"
#include "base/test/task_environment.h"
#include "components/content_settings/core/browser/host_content_settings_map.h"
#include "components/content_settings/core/common/content_settings.h"
#include "components/content_settings/core/common/content_settings_types.h"
#include "components/sync_preferences/testing_pref_service_syncable.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core {
namespace {

constexpr ContentSettingsType kAutoPip = ContentSettingsType::AUTO_PICTURE_IN_PICTURE;

class MiniPlayerDefaultTest : public testing::Test {
 protected:
  MiniPlayerDefaultTest() {
    HostContentSettingsMap::RegisterProfilePrefs(prefs_.registry());
    map_ = base::MakeRefCounted<HostContentSettingsMap>(
        &prefs_, /*is_off_the_record=*/false, /*store_last_modified=*/false,
        /*restore_session=*/false, /*should_record_metrics=*/false);
  }
  ~MiniPlayerDefaultTest() override { map_->ShutdownOnUIThread(); }

  ContentSetting For(const GURL& site) { return map_->GetContentSetting(site, site, kAutoPip); }

  base::test::TaskEnvironment task_environment_;
  sync_preferences::TestingPrefServiceSyncable prefs_;
  scoped_refptr<HostContentSettingsMap> map_;
};

// Chrome asks a new site in the Mini Player itself, growing it to hold the question; the switch on
// is the answer, so a new site floats with none (#3310).
TEST_F(MiniPlayerDefaultTest, OnANewSiteFloatsWithNoQuestion) {
  ASSERT_EQ(For(GURL("https://video.test/")), CONTENT_SETTING_ASK);
  SetMiniPlayerDefault(*map_, /*on=*/true);
  EXPECT_EQ(For(GURL("https://video.test/")), CONTENT_SETTING_ALLOW);
}

// A site the user blocked in its Site Controls, the way out for one site, stays blocked, and on
// again after off allows the rest again.
TEST_F(MiniPlayerDefaultTest, OnASiteTheUserBlockedStaysBlocked) {
  const GURL blocked("https://blocked.test/");
  map_->SetContentSettingDefaultScope(blocked, blocked, kAutoPip, CONTENT_SETTING_BLOCK);
  SetMiniPlayerDefault(*map_, /*on=*/false);
  SetMiniPlayerDefault(*map_, /*on=*/true);
  EXPECT_EQ(For(blocked), CONTENT_SETTING_BLOCK);
  EXPECT_EQ(For(GURL("https://video.test/")), CONTENT_SETTING_ALLOW);
}

// Off blocks every site but one the user allowed in its Site Controls.
TEST_F(MiniPlayerDefaultTest, OffBlocksAllButASiteTheUserAllowed) {
  const GURL allowed("https://allowed.test/");
  map_->SetContentSettingDefaultScope(allowed, allowed, kAutoPip, CONTENT_SETTING_ALLOW);
  SetMiniPlayerDefault(*map_, /*on=*/false);
  EXPECT_EQ(For(GURL("https://video.test/")), CONTENT_SETTING_BLOCK);
  EXPECT_EQ(For(allowed), CONTENT_SETTING_ALLOW);
}

}  // namespace
}  // namespace browser_core
