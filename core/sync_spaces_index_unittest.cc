#include "browser_core/sync_spaces_index.h"

#include <string>

#include "base/test/task_environment.h"
#include "base/uuid.h"
#include "browser_core/space.h"
#include "browser_core/sync_today_folders.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core::sync_spaces {
namespace {

using Entity = sync_spaces_pb::SpaceEntity;

class SyncSpacesIndexTest : public testing::Test {
 protected:
  void SetUp() override { work_ = Space::Create("Work"); }

  void TearDown() override {
    Space::Delete(work_->id());
    task_environment_.RunUntilIdle();
  }

  std::string KeyOf(bc_id row) const { return Key(work_->NodeOf(row)->id); }

  Entity Of(Entity::Kind kind, const std::string& node) const {
    Entity entity;
    const bool today = kind == Entity::TODAY || kind == Entity::TODAY_FOLDER;
    entity.set_id(today ? std::string(kTodayPrefix) + node : node);
    entity.set_kind(kind);
    entity.set_space(Key(work_->node().id));
    return entity;
  }

  static GURL Url(bc_id tab) { return GURL("https://example.com/" + std::to_string(tab)); }

  base::test::TaskEnvironment task_environment_;
  Space* work_ = nullptr;
};

TEST_F(SyncSpacesIndexTest, APinnedFolderThatBecomesTodaysTakesItsInnerFoldersOutOfTheIndex) {
  const bc_id trip = work_->AddFolder("Trip", 0, 0);
  work_->AddPinned(1, trip, 0, Url(1));
  const bc_id days = work_->AddFolder("Days", trip, 1);
  work_->AddPinned(2, days, 0, Url(2));
  Locals index = Index();
  const std::string inner = KeyOf(days);
  ASSERT_TRUE(index.contains(inner));

  Place(index, Of(Entity::TODAY_FOLDER, KeyOf(trip)), [&] {
    work_->MoveFolder(trip, false, 0, 0, &Url);
    return Local();
  });

  ASSERT_TRUE(work_->IsTodayFolder(trip));
  EXPECT_FALSE(index.contains(inner));
  EXPECT_EQ(index, Index());
}

TEST_F(SyncSpacesIndexTest, ATodayFolderEmptiedByItsLastTabLeavingIsOutOfTheIndex) {
  work_->AddAt(11, 0);
  work_->AddAt(12, 1);
  const bc_id trip = work_->AddTodayFolder("Trip", {11, 12});
  ASSERT_TRUE(trip);
  Locals index = Index();
  const std::string folder = KeyOf(trip);
  ASSERT_TRUE(index.contains(folder));

  for (const bc_id tab : {bc_id{11}, bc_id{12}}) {
    Place(index, Of(Entity::PIN, KeyOf(tab)), [&] {
      work_->Pin(tab, &Url);
      return Local{work_, tab};
    });
  }

  ASSERT_FALSE(work_->IsFolder(trip));
  EXPECT_FALSE(index.contains(folder));
  EXPECT_EQ(index, Index());
}

TEST_F(SyncSpacesIndexTest, ANewTodayTabIsInTheIndexWhereItWasPut) {
  work_->AddAt(11, 0);
  Locals index = Index();
  const base::Uuid node = base::Uuid::GenerateRandomV4();

  Place(index, Of(Entity::TODAY, Key(node)), [&] {
    work_->AddAt(12, 1);
    work_->RestoreNodes(work_->node(), {{12, {node, work_->NodeOf(12)->position}}});
    return Local{work_, 12};
  });

  EXPECT_EQ(index.at(Key(node)), (Local{work_, 12}));
  EXPECT_EQ(index, Index());
}

}
}
