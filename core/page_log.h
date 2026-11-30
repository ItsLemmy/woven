#ifndef BROWSER_CORE_PAGE_LOG_H_
#define BROWSER_CORE_PAGE_LOG_H_

#include <stdint.h>

#include <map>
#include <optional>
#include <set>
#include <string>

#include "base/memory/weak_ptr.h"
#include "base/values.h"
#include "browser_core/cdp_client.h"
#include "browser_core/page_log_rule.h"
#include "browser_core/public/browser_core.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"

namespace browser_core {

class PageLog : public content::WebContentsObserver, public content::WebContentsUserData<PageLog> {
 public:
  PageLog(const PageLog&) = delete;
  PageLog& operator=(const PageLog&) = delete;
  ~PageLog() override;

  static void SpacesChanged();
  static void DeveloperModeChanged(content::WebContents* contents);
  static std::optional<std::string> For(const std::string& agent, bc_id tab, bool* developer_mode);

 private:
  friend WebContentsUserData;
  PageLog(content::WebContents* contents, std::string agent);

  bool DeveloperModeNow();
  void Follow(bool developer_mode);
  void Attach();
  void Detach();
  void Forget();
  void Body(std::string request, const base::DictValue* result);
  void Heard(const std::string& method, const base::DictValue& params, const std::string& session);

  void DidFinishNavigation(content::NavigationHandle* navigation) override;
  void ResourceLoadComplete(content::RenderFrameHost* frame,
                            const content::GlobalRequestID& request_id,
                            const GURL& original_url,
                            const blink::mojom::ResourceLoadInfo& info) override;
  void OnDidAddMessageToConsole(content::RenderFrameHost* frame,
                                blink::mojom::ConsoleMessageLevel level,
                                const std::u16string& message,
                                int32_t line,
                                const std::u16string& source,
                                const std::optional<std::u16string>& stack) override;

  const std::string agent_;
  bool kept_ = false;
  page_log::Log log_;
  CdpClient client_;
  std::map<std::string, page_log::Headers> starting_;
  std::set<std::string> bodies_;
  base::WeakPtrFactory<PageLog> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
