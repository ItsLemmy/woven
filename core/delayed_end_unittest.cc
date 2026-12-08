#include "browser_core/delayed_end.h"

#include <memory>

#include "base/functional/bind.h"
#include "base/test/task_environment.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

class DelayedEndTest : public testing::Test {
 protected:
  base::OnceClosure Count() {
    return base::BindOnce([](int* ends) { ++*ends; }, &ends_);
  }

  base::test::TaskEnvironment clock_{base::test::TaskEnvironment::TimeSource::MOCK_TIME};
  int ends_ = 0;
};

TEST_F(DelayedEndTest, ADialogJustOpenedWaitsForThePortalToRegisterItsRequest) {
  EXPECT_EQ(FileDialogEndDelay(base::TimeDelta()), base::Milliseconds(1000));
  EXPECT_EQ(FileDialogEndDelay(base::Milliseconds(250)), base::Milliseconds(750));
}

TEST_F(DelayedEndTest, ADialogThatHasBeenUpAWhileIsEndedAtOnce) {
  EXPECT_EQ(FileDialogEndDelay(base::Milliseconds(1000)), base::TimeDelta());
  EXPECT_EQ(FileDialogEndDelay(base::Minutes(5)), base::TimeDelta());
}

TEST_F(DelayedEndTest, AClockThatRanBackwardsIsNotALongerWait) {
  EXPECT_EQ(FileDialogEndDelay(base::Milliseconds(-50)), base::Milliseconds(1000));
}

TEST_F(DelayedEndTest, EndsOnceTheDelayHasPassedNotBefore) {
  auto end = std::make_unique<DelayedEnd>(base::Milliseconds(750), Count());
  clock_.FastForwardBy(base::Milliseconds(749));
  EXPECT_EQ(ends_, 0);
  clock_.FastForwardBy(base::Milliseconds(1));
  EXPECT_EQ(ends_, 1);
  clock_.FastForwardBy(base::Minutes(1));
  end.reset();
  EXPECT_EQ(ends_, 1);
}

TEST_F(DelayedEndTest, AFieldThatIsGoneBeforeItsDialogOpenedStillEndsItWhenDestroyed) {
  auto end = std::make_unique<DelayedEnd>(base::Milliseconds(750), Count());
  end.reset();
  EXPECT_EQ(ends_, 1);
  clock_.FastForwardBy(base::Minutes(1));
  EXPECT_EQ(ends_, 1);
}

TEST_F(DelayedEndTest, NoDelayEndsOnTheNextTask) {
  DelayedEnd end(base::TimeDelta(), Count());
  clock_.FastForwardBy(base::TimeDelta());
  EXPECT_EQ(ends_, 1);
}

}
}
