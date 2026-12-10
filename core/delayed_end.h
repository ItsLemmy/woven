#ifndef BROWSER_CORE_DELAYED_END_H_
#define BROWSER_CORE_DELAYED_END_H_

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "base/timer/timer.h"

namespace browser_core {

// How long a file dialog that opened `open_for` ago is left before it is told its listener is gone.
// The desktop portal registers a request some time after the call that asked for it, and a Close
// that reaches it first is dropped, so the dialog opens anyway as an orphan (#4044). A dialog that
// has been up longer than this is closed at once.
base::TimeDelta FileDialogEndDelay(base::TimeDelta open_for);

// Runs `end` once, after `delay`, or when destroyed if that comes first.
class DelayedEnd {
 public:
  DelayedEnd(base::TimeDelta delay, base::OnceClosure end);
  DelayedEnd(const DelayedEnd&) = delete;
  DelayedEnd& operator=(const DelayedEnd&) = delete;
  ~DelayedEnd();

 private:
  void Run();

  base::OnceClosure end_;
  base::OneShotTimer timer_;
};

}

#endif
