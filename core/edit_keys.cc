#include "browser_core/edit_keys.h"

namespace browser_core {

EditKey MacEditKeyOf(const EditChord& chord) {
  if (!chord.command || chord.control || chord.option) {
    return EditKey::kNone;
  }
  switch (chord.key_code) {
    case 'Z':
      return chord.shift ? EditKey::kRedo : EditKey::kUndo;
    case 'V':
      return chord.shift ? EditKey::kPasteAndMatchStyle : EditKey::kPaste;
    case 'X':
      return chord.shift ? EditKey::kNone : EditKey::kCut;
    case 'C':
      return chord.shift ? EditKey::kNone : EditKey::kCopy;
    case 'A':
      return chord.shift ? EditKey::kNone : EditKey::kSelectAll;
    default:
      return EditKey::kNone;
  }
}

}
