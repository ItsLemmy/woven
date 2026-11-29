#include "browser_core/held_files_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

// A held tab's page whose chooser ended with files is the user's step done, which the app hears.
TEST(HeldFilesRuleTest, FilesChosenInAHeldTabAreTold) {
  EXPECT_TRUE(TellsHeldFilesChosen(/*held=*/true, /*any=*/true));
}

// A cancel leaves the user's step where it was.
TEST(HeldFilesRuleTest, ACancelInAHeldTabIsNotTold) {
  EXPECT_FALSE(TellsHeldFilesChosen(/*held=*/true, /*any=*/false));
}

// A tab nobody holds has no hand-off for the files to end: the user's own tabs, and an agent's,
// where the page's chooser is refused before it opens.
TEST(HeldFilesRuleTest, FilesChosenInATabNobodyHoldsAreNotTold) {
  EXPECT_FALSE(TellsHeldFilesChosen(/*held=*/false, /*any=*/true));
  EXPECT_FALSE(TellsHeldFilesChosen(/*held=*/false, /*any=*/false));
}

}  // namespace
}  // namespace browser_core
