#include "browser_core/sync_spaces_host.h"

#include <utility>

#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "browser_core/auto_archive.h"
#include "browser_core/host.h"
#include "browser_core/profiles.h"
#include "browser_core/sync_hearing.h"
#include "browser_core/sync_other_tabs.h"
#include "browser_core/sync_records.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/sync/sync_service_factory.h"
#include "components/sync/base/data_type.h"
#include "components/sync/service/data_type_controller.h"
#include "components/sync/service/sync_service.h"

namespace browser_core::sync_spaces {
namespace {

void AskForSpaces() {
  Profile* start = StartProfile();
  if (syncer::SyncService* service = start ? SyncServiceFactory::GetForProfile(start) : nullptr) {
    service->TriggerRefresh(syncer::SyncService::TriggerRefreshSource::kUnknown,
                            {syncer::ILO_SPACE, syncer::DEVICE_INFO});
  }
}

Hearing& AccountHearing() {
  static base::NoDestructor<Hearing> hearing(base::BindRepeating(&ScheduleAutoArchive),
                                             base::BindRepeating(&AskForSpaces));
  return *hearing;
}

std::map<bc_id, base::Time>& Shown() {
  static base::NoDestructor<std::map<bc_id, base::Time>> shown;
  return *shown;
}

void Tell(bool shown) {
  if (Host().sync_spaces_changed) {
    Host().sync_spaces_changed(Host().context, shown);
  }
}

}

std::unique_ptr<syncer::DataTypeController> Controller(Profile* profile) {
  return sync_records::Controller(profile, BC_SYNC_RECORDS_SPACES);
}

void Changed() {
  Tell(false);
}

void Away() {
  AccountHearing().Away();
}

void Off() {
  AccountHearing().Off();
}

void SyncActive(bool active) {
  AccountHearing().Active(active);
}

void Downloaded(base::Time started, bool spaces, bool devices) {
  if (spaces) {
    AccountHearing().Downloaded(started);
  }
  if (devices) {
    sync_records::DevicesHeard(BC_SYNC_RECORDS_SPACES, started);
  }
}

bool Heard() {
  return sync_records::Off(BC_SYNC_RECORDS_SPACES) || AccountHearing().heard();
}

std::map<bc_id, base::Time> ShownElsewhere() {
  return Shown();
}

void ShownChanged() {
  Tell(true);
}

void StopShowing(base::OnceClosure done) {
  sync_records::Leave(BC_SYNC_RECORDS_SPACES, std::move(done));
}

bool NeedsUpdate() {
  return sync_records::Paused(BC_SYNC_RECORDS_SPACES);
}

}

void bc_sync_shown_elsewhere(const bc_sync_shown* tabs, size_t count) {
  std::map<bc_id, base::Time> shown;
  for (size_t at = 0; tabs && at < count; ++at) {
    shown[tabs[at].tab] = base::Time::FromTimeT(tabs[at].since);
  }
  browser_core::sync_spaces::Shown() = std::move(shown);
  browser_core::ScheduleAutoArchive();
}

void bc_sync_spaces_applied(void) {
  browser_core::RefreshOtherTabs();
}
