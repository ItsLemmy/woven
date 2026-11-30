#ifndef BROWSER_CORE_CDP_PIPE_H_
#define BROWSER_CORE_CDP_PIPE_H_

#include <cstdint>
#include <string>
#include <string_view>

#include "base/functional/callback.h"
#include "base/values.h"
#include "browser_core/cdp_client.h"
#include "content/public/browser/web_contents_user_data.h"

namespace browser_core {

class CdpPipe : public content::WebContentsUserData<CdpPipe> {
 public:
  using ReplyCallback =
      base::OnceCallback<void(uint64_t request_id, bool ok, const std::string& json)>;
  using EventCallback = base::RepeatingCallback<void(content::WebContents* contents,
                                                     const std::string& method,
                                                     const std::string& params_json,
                                                     const std::string& session)>;

  CdpPipe(const CdpPipe&) = delete;
  CdpPipe& operator=(const CdpPipe&) = delete;
  ~CdpPipe() override;

  static void Send(content::WebContents* contents,
                   uint64_t request_id,
                   std::string_view method,
                   std::string_view params_json,
                   ReplyCallback reply);
  static void SetEventCallback(EventCallback event);
  static void Detach(content::WebContents* contents);

 private:
  friend class content::WebContentsUserData<CdpPipe>;

  explicit CdpPipe(content::WebContents* contents);

  static bool Refused(content::WebContents* contents, std::string* why);

  void Heard(const std::string& method, const base::DictValue& params, const std::string& session);

  CdpClient client_;

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
