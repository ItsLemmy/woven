#include "browser_core/platform/file_dialog.h"

#include <utility>

#include "base/functional/bind.h"
#include "base/logging.h"
#include "base/memory/scoped_refptr.h"
#include "build/build_config.h"
#include "browser_core/delayed_end.h"

namespace browser_core::platform {

namespace {

#if BUILDFLAG(IS_LINUX)
// The portal opens a dialog some time after it is asked, and a close that comes before it knows
// the request is dropped, so a dialog still opening is told its listener is gone only once the
// portal has had that time (#4044).
class Closer : public FileDialogCloser {
 public:
  Closer(scoped_refptr<ui::SelectFileDialog> dialog,
         bc_id field,
         base::TimeDelta delay,
         base::OnceClosure ended)
      : end_(delay,
             base::BindOnce(
                 [](scoped_refptr<ui::SelectFileDialog> dialog, bc_id field,
                    base::OnceClosure ended) {
                   LOG(ERROR) << "browser: file field " << field << " dialog told it is gone";
                   dialog->ListenerDestroyed();
                   std::move(ended).Run();
                 },
                 std::move(dialog), field, std::move(ended))) {}

 private:
  DelayedEnd end_;
};
#endif

}

std::unique_ptr<FileDialogCloser> EndFileDialog(ui::SelectFileDialog& dialog,
                                                gfx::NativeWindow owner,
                                                bc_id field,
                                                base::TimeDelta open_for,
                                                base::OnceClosure ended) {
#if BUILDFLAG(IS_LINUX)
  const base::TimeDelta delay = FileDialogEndDelay(open_for);
  if (!delay.is_zero()) {
    LOG(ERROR) << "browser: file field " << field << " dialog ends in " << delay;
    return std::make_unique<Closer>(base::WrapRefCounted(&dialog), field, delay,
                                    std::move(ended));
  }
#endif
  dialog.ListenerDestroyed();
  return nullptr;
}

}
