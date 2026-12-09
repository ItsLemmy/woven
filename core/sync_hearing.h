#ifndef BROWSER_CORE_SYNC_HEARING_H_
#define BROWSER_CORE_SYNC_HEARING_H_

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "base/timer/timer.h"

namespace browser_core::sync_spaces {

inline constexpr base::TimeDelta kUnheardAtMost = base::Minutes(2);

// Whether this computer heard the account since it was away: a download that started after, or
// two minutes on.
class Hearing {
 public:
  Hearing(base::RepeatingClosure heard, base::RepeatingClosure ask);
  Hearing(const Hearing&) = delete;
  Hearing& operator=(const Hearing&) = delete;
  ~Hearing();

  bool heard() const { return heard_; }

  void Away();
  void Off();
  void Active(bool active);
  void Downloaded(base::Time started);

 private:
  void Heard();

  base::RepeatingClosure on_heard_;
  base::RepeatingClosure ask_;
  bool heard_ = false;
  bool active_ = false;
  base::Time since_;
  base::OneShotTimer fallback_;
};

}

#endif
