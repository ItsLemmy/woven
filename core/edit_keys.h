#ifndef BROWSER_CORE_EDIT_KEYS_H_
#define BROWSER_CORE_EDIT_KEYS_H_

namespace browser_core {

enum class EditKey {
  kNone,
  kUndo,
  kRedo,
  kCut,
  kCopy,
  kPaste,
  kPasteAndMatchStyle,
  kSelectAll,
};

struct EditChord {
  bool command = false;
  bool shift = false;
  bool control = false;
  bool option = false;
  int key_code = 0;
};

EditKey MacEditKeyOf(const EditChord& chord);

}

#endif
