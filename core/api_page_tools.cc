#include <algorithm>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "base/feature_list.h"
#include "base/functional/bind.h"
#include "base/unguessable_token.h"
#include "browser_core/agent_session.h"
#include "browser_core/api_internal.h"
#include "browser_core/page_tools.h"
#include "browser_core/space.h"
#include "browser_core/window.h"
// content::ModelContextUserData has no content/public face: it's the document's WebMCP host,
// which the core asks directly, as Chrome's own actor does, rather than through a DevTools session.
#include "content/browser/renderer_host/model_context_user_data.h"  // nogncheck
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "mojo/public/cpp/bindings/callback_helpers.h"
#include "services/network/public/mojom/permissions_policy/permissions_policy_feature.mojom.h"
#include "third_party/blink/public/common/features.h"
#include "url/origin.h"

namespace browser_core::api {

namespace {

// The top frame's WebMCP host, when |agent| may act in |tab| and its page registered a tool. The
// checks are the ones content makes before it takes a tool call, as missing one kills the page.
content::ModelContextUserData* TopFrameHost(const char* agent,
                                            bc_id tab,
                                            content::RenderFrameHost** top) {
  if (!agent || !*agent || !Space::AgentMayAct(agent, tab) || IsHeld(tab) ||
      !base::FeatureList::IsEnabled(blink::features::kWebMCP)) {
    return nullptr;
  }
  content::WebContents* contents = Window::PageOf(tab);
  content::RenderFrameHost* frame = contents ? contents->GetPrimaryMainFrame() : nullptr;
  if (!frame || frame->GetLastCommittedOrigin().opaque() ||
      !frame->IsFeatureEnabled(network::mojom::PermissionsPolicyFeature::kTools)) {
    return nullptr;
  }
  *top = frame;
  return content::ModelContextUserData::GetForCurrentDocument(frame);
}

}

size_t AgentPageTools(const char* agent, bc_id tab, char* out, size_t capacity) {
  content::RenderFrameHost* top = nullptr;
  content::ModelContextUserData* host = TopFrameHost(agent, tab, &top);
  if (!host) {
    return CopyString("[]", out, capacity);
  }
  std::vector<page_tools::Tool> tools;
  for (const blink::mojom::ScriptToolPtr& each : host->script_tools()) {
    tools.push_back({
        .name = each->name,
        .title = each->title.value_or(std::string()),
        .description = each->description,
        .input_schema = each->input_schema.value_or(std::string()),
        .read_only = each->annotations && each->annotations->read_only,
        .origin = each->origin.opaque() ? std::string() : each->origin.Serialize(),
    });
  }
  return CopyString(page_tools::Listed(tools, top->GetLastCommittedOrigin().Serialize()), out,
                    capacity);
}

bool AgentUsePageTool(const char* agent,
                      bc_id tab,
                      const char* name,
                      const char* input,
                      void (*done)(void* context, const char* answer),
                      void* context) {
  content::RenderFrameHost* top = nullptr;
  content::ModelContextUserData* host = TopFrameHost(agent, tab, &top);
  if (!host || !name || !*name || !done) {
    return false;
  }
  const url::Origin origin = top->GetLastCommittedOrigin();
  if (std::ranges::none_of(host->script_tools(), [&](const blink::mojom::ScriptToolPtr& each) {
        return each->name == name && each->origin == origin;
      })) {
    return false;
  }
  auto answered = base::BindOnce(
      [](void (*done)(void*, const char*), void* context, const std::optional<std::string>& result,
         bool success) {
        const std::string answer = result.value_or(std::string());
        done(context, success ? answer.c_str() : nullptr);
      },
      done, context);
  host->ExecuteRemoteScriptTool(
      base::UnguessableToken::Create(), top->GetFrameToken(), origin, name,
      input && *input ? input : "{}",
      mojo::WrapCallbackWithDefaultInvokeIfNotRun(std::move(answered), std::nullopt, false));
  return true;
}

}
