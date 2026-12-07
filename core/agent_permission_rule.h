#ifndef BROWSER_CORE_AGENT_PERMISSION_RULE_H_
#define BROWSER_CORE_AGENT_PERMISSION_RULE_H_

#include <bitset>
#include <cstddef>
#include <string_view>

namespace browser_core::agent_permission_rule {

enum class Kind {
  kCamera,
  kCameraPanTiltZoom,
  kMicrophone,
  kLocation,
  kClipboardRead,
  kClipboardWrite,
  kScreenCapture,
  kNotifications,
  kFilePicker,
  kMidi,
  kLocalFonts,
  kWindowManagement,
  kIdleDetection,
  kSensors,
  kLocalNetwork,
  kCapturedSurfaceControl,
  kSpeakerSelection,
  kKeyboardLock,
  kPointerLock,
  kAutomaticFullscreen,
  kVr,
  kAr,
  kHandTracking,
  kWebAppInstallation,
  kNfc,
  kSmartCard,
  kWebPrinting,
  kFileHandle,
  kColorPicker,
  kPrint,
  kClientCertificate,
  kCast,
  kExtensionInstall,
  kFederatedSignIn,
  kShare,
  kAppInstall,
  kDigitalIdentity,
  kOther,
  kLeftAsToday,
};
inline constexpr size_t kKinds = static_cast<size_t>(Kind::kLeftAsToday) + 1;

inline constexpr char kEntryAction[] = "request_permission ";
inline constexpr char kEntryReason[] = "agent_space";
const char* CodeWord(Kind kind);

inline constexpr char kEntryReasonUsersHold[] = "agent_space_users_hold";

class EntriesMade {
 public:
  bool First(Kind kind, std::string_view reason = kEntryReason);

 private:
  std::bitset<kKinds> made_;
  std::bitset<kKinds> users_hold_made_;
};

enum class ShutField {
  kNone,
  kSelect,
  kDateOrTime,
  kColor,
};

struct Markup {
  std::string_view tag;
  std::string_view type;
  bool multiple = false;
  std::string_view size;
};

ShutField ShutFieldOf(const Markup& element);

std::string_view ShutWord(ShutField field);

}

#endif
