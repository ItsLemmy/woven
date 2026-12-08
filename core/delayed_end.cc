#include "browser_core/delayed_end.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"

namespace browser_core {

namespace {

constexpr base::TimeDelta kPortalSettles = base::Milliseconds(1000);

}

base::TimeDelta FileDialogEndDelay(base::TimeDelta open_for) {
  return std::max(base::TimeDelta(), kPortalSettles - std::max(base::TimeDelta(), open_for));
}

DelayedEnd::DelayedEnd(base::TimeDelta delay, base::OnceClosure end) : end_(std::move(end)) {
  timer_.Start(FROM_HERE, delay, base::BindOnce(&DelayedEnd::Run, base::Unretained(this)));
}

DelayedEnd::~DelayedEnd() {
  Run();
}

void DelayedEnd::Run() {
  timer_.Stop();
  if (end_) {
    std::move(end_).Run();
  }
}

}
