#ifndef BROWSER_CORE_PLATFORM_FILE_DIALOG_H_
#define BROWSER_CORE_PLATFORM_FILE_DIALOG_H_

#include <memory>

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "browser_core/public/browser_core.h"
#include "ui/gfx/native_ui_types.h"
#include "ui/shell_dialogs/select_file_dialog.h"

namespace browser_core::platform {

class FileDialogCloser {
 public:
  virtual ~FileDialogCloser() = default;
};

// Ends a field's dialog. Null means it is ended; otherwise the dialog is still going and the
// closer is kept until it answers or `ended` runs, which on a platform whose dialog never answers
// once its listener is gone is when it has been told so. `open_for` is how long ago it opened.
std::unique_ptr<FileDialogCloser> EndFileDialog(ui::SelectFileDialog& dialog,
                                                gfx::NativeWindow owner,
                                                bc_id field,
                                                base::TimeDelta open_for,
                                                base::OnceClosure ended);

}

#endif
