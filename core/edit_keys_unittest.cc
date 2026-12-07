#include "browser_core/edit_keys.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

EditKey Command(int key_code, bool shift = false) {
  return MacEditKeyOf({.command = true, .shift = shift, .key_code = key_code});
}

TEST(EditKeysTest, CommandChordsAskForTheEditMenusCommands) {
  EXPECT_EQ(Command('V'), EditKey::kPaste);
  EXPECT_EQ(Command('C'), EditKey::kCopy);
  EXPECT_EQ(Command('X'), EditKey::kCut);
  EXPECT_EQ(Command('A'), EditKey::kSelectAll);
  EXPECT_EQ(Command('Z'), EditKey::kUndo);
  EXPECT_EQ(Command('Z', true), EditKey::kRedo);
  EXPECT_EQ(Command('V', true), EditKey::kPasteAndMatchStyle);
}

TEST(EditKeysTest, OtherChordsAreLeftToTheApp) {
  EXPECT_EQ(MacEditKeyOf({.key_code = 'V'}), EditKey::kNone);
  EXPECT_EQ(MacEditKeyOf({.command = true, .control = true, .key_code = 'V'}), EditKey::kNone);
  EXPECT_EQ(MacEditKeyOf({.command = true, .option = true, .key_code = 'C'}), EditKey::kNone);
  EXPECT_EQ(Command('C', true), EditKey::kNone);
  EXPECT_EQ(Command('A', true), EditKey::kNone);
  EXPECT_EQ(Command('T'), EditKey::kNone);
  EXPECT_EQ(Command('W'), EditKey::kNone);
}

}
}
