#ifndef BROWSER_CORE_CDP_CLIENT_H_
#define BROWSER_CORE_CDP_CLIENT_H_

#include <cstddef>
#include <string>
#include <string_view>

#include "base/containers/flat_map.h"
#include "base/containers/span.h"
#include "base/functional/callback.h"
#include "base/memory/raw_ref.h"
#include "base/memory/scoped_refptr.h"
#include "base/values.h"
#include "browser_core/cdp_values.h"
#include "content/public/browser/devtools_agent_host_client.h"

namespace content {
class DevToolsAgentHost;
class WebContents;
}

namespace browser_core {

double PageZoom(content::WebContents& contents);

class CdpClient : public content::DevToolsAgentHostClient {
 public:
  using Reply = base::OnceCallback<void(const base::DictValue* result)>;
  using Response = base::OnceCallback<void(const base::DictValue* response)>;
  using Event = base::RepeatingCallback<
      void(const std::string& method, const base::DictValue& params, const std::string& session)>;

  explicit CdpClient(content::WebContents& contents);
  CdpClient(const CdpClient&) = delete;
  CdpClient& operator=(const CdpClient&) = delete;
  ~CdpClient() override;

  void SetEventCallback(Event event);
  void SetClosedCallback(base::RepeatingClosure closed);

  bool attached() const { return !!agent_host_; }
  size_t pending() const { return responses_.size(); }

  bool Attach();
  void Detach();
  void DropReplies();
  void FailAll();

  void Send(std::string_view method,
            base::DictValue params,
            Reply reply,
            std::string_view session = {});
  int Call(std::string_view method,
           base::DictValue params,
           Response response,
           std::string_view session = {});
  void FailSession(std::string_view session);

 private:
  struct Pending {
    std::string session;
    Response response;
  };

  void DispatchProtocolMessage(content::DevToolsAgentHost* agent_host,
                               base::span<const uint8_t> message) override;
  void AgentHostClosed(content::DevToolsAgentHost* agent_host) override;

  const raw_ref<content::WebContents> contents_;
  scoped_refptr<content::DevToolsAgentHost> agent_host_;
  int next_command_ = 1;
  base::flat_map<int, Pending> responses_;
  Event event_;
  base::RepeatingClosure closed_;
};

}

#endif
