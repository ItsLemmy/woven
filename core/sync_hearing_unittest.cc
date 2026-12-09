#include "browser_core/sync_hearing.h"

#include "base/test/bind.h"
#include "base/test/task_environment.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::sync_spaces {
namespace {

class HearingTest : public testing::Test {
 protected:
  base::test::TaskEnvironment task_environment_{
      base::test::TaskEnvironment::TimeSource::MOCK_TIME};
  int heard_ = 0;
  int asked_ = 0;
  Hearing hearing_{base::BindLambdaForTesting([this] { ++heard_; }),
                   base::BindLambdaForTesting([this] { ++asked_; })};
};

TEST_F(HearingTest, AComputerAsksForTheDownloadOnceSyncRuns) {
  hearing_.Away();
  EXPECT_EQ(asked_, 0);
  hearing_.Active(true);
  EXPECT_EQ(asked_, 1);
  hearing_.Active(true);
  EXPECT_EQ(asked_, 1);
  hearing_.Away();
  EXPECT_EQ(asked_, 2);
  hearing_.Downloaded(base::Time::Now());
  ASSERT_TRUE(hearing_.heard());
  hearing_.Active(false);
  hearing_.Active(true);
  EXPECT_EQ(asked_, 2);
}

TEST_F(HearingTest, AComputerWithSyncOffWaitsForNothingAndSetsNoTimer) {
  EXPECT_EQ(task_environment_.NextMainThreadPendingTaskDelay(), base::TimeDelta::Max());
  hearing_.Off();
  EXPECT_TRUE(hearing_.heard());
  EXPECT_EQ(task_environment_.NextMainThreadPendingTaskDelay(), base::TimeDelta::Max());
  hearing_.Away();
  EXPECT_FALSE(hearing_.heard());
  hearing_.Off();
  EXPECT_TRUE(hearing_.heard());
  EXPECT_EQ(heard_, 2);
  EXPECT_EQ(task_environment_.NextMainThreadPendingTaskDelay(), base::TimeDelta::Max());
  EXPECT_EQ(asked_, 0);
}

TEST_F(HearingTest, AComputerBackWaitsForADownloadThatStartedAfterIt) {
  const base::Time before = base::Time::Now();
  task_environment_.FastForwardBy(base::Seconds(1));
  hearing_.Away();
  EXPECT_FALSE(hearing_.heard());
  hearing_.Downloaded(before);
  EXPECT_FALSE(hearing_.heard());
  task_environment_.FastForwardBy(base::Seconds(5));
  hearing_.Downloaded(base::Time::Now());
  EXPECT_TRUE(hearing_.heard());
  EXPECT_EQ(heard_, 1);
  task_environment_.FastForwardBy(kUnheardAtMost * 2);
  EXPECT_EQ(heard_, 1);
}

TEST_F(HearingTest, AComputerThatHearsNothingArchivesAfterTwoMinutes) {
  hearing_.Away();
  task_environment_.FastForwardBy(kUnheardAtMost - base::Seconds(1));
  EXPECT_FALSE(hearing_.heard());
  task_environment_.FastForwardBy(base::Seconds(1));
  EXPECT_TRUE(hearing_.heard());
  EXPECT_EQ(heard_, 1);
}

TEST_F(HearingTest, WakingOrReconnectingWaitsAgainWithAFreshFallback) {
  hearing_.Away();
  hearing_.Downloaded(base::Time::Now());
  ASSERT_TRUE(hearing_.heard());
  task_environment_.FastForwardBy(base::Minutes(30));
  const base::Time asleep = base::Time::Now();
  hearing_.Away();
  EXPECT_FALSE(hearing_.heard());
  hearing_.Downloaded(asleep - base::Minutes(1));
  EXPECT_FALSE(hearing_.heard());
  task_environment_.FastForwardBy(kUnheardAtMost - base::Seconds(1));
  EXPECT_FALSE(hearing_.heard());
  hearing_.Away();
  task_environment_.FastForwardBy(kUnheardAtMost - base::Seconds(1));
  EXPECT_FALSE(hearing_.heard());
  task_environment_.FastForwardBy(base::Seconds(1));
  EXPECT_TRUE(hearing_.heard());
  EXPECT_EQ(heard_, 2);
}

}
}
