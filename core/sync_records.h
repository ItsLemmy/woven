#ifndef BROWSER_CORE_SYNC_RECORDS_H_
#define BROWSER_CORE_SYNC_RECORDS_H_

#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/functional/callback_forward.h"
#include "base/time/time.h"

class Profile;

namespace syncer {
class DataTypeController;
}

namespace browser_core::sync_records {

// Syncs the app's records of |kind| (BC_SYNC_RECORDS_*) for |profile|.
std::unique_ptr<syncer::DataTypeController> Controller(Profile* profile, int kind);

// The start profile's bridge for |kind| read its store once, and sync doesn't track it now.
bool Off(int kind);

// The app paused sending |kind| (bc_sync_records_pause): a newer version wrote its records.
bool Paused(int kind);

// A download that started at |started| heard all the account's devices.
void DevicesHeard(int kind, base::Time started);

// Asks the app for the deletions of |kind| it wants sent before signing out, and runs |done| once
// they're sent, or a few seconds on.
void Leave(int kind, base::OnceClosure done);

// This device's cache GUID for |kind|, whether |device| is this device's now or before, and the
// account's devices.
std::string Here(int kind);
bool Ours(int kind, const std::string& device);
std::vector<std::string> AccountDevices(int kind);

// The key a record's bytes carry as their field 1, or nothing if they carry none.
std::optional<std::string> KeyOf(std::string_view bytes);

}

#endif
