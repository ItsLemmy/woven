#include "browser_core/sync_hearing.h"

#include <utility>

#include "base/functional/bind.h"

namespace browser_core::sync_spaces {

Hearing::Hearing(base::RepeatingClosure heard, base::RepeatingClosure ask)
    : on_heard_(std::move(heard)), ask_(std::move(ask)) {}

Hearing::~Hearing() = default;

void Hearing::Away() {
  heard_ = false;
  since_ = base::Time::Now();
  fallback_.Start(FROM_HERE, kUnheardAtMost,
                  base::BindOnce(&Hearing::Heard, base::Unretained(this)));
  if (active_) {
    ask_.Run();
  }
}

void Hearing::Off() {
  Heard();
}

void Hearing::Active(bool active) {
  const bool started = active && !active_;
  active_ = active;
  if (started && !heard_) {
    ask_.Run();
  }
}

void Hearing::Downloaded(base::Time started) {
  if (!heard_ && started >= since_) {
    Heard();
  }
}

void Hearing::Heard() {
  fallback_.Stop();
  if (!heard_) {
    heard_ = true;
    on_heard_.Run();
  }
}

}
