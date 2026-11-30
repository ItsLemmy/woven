#include "browser_core/page_log.h"

#include <set>
#include <string_view>
#include <utility>

#include "base/functional/bind.h"
#include "base/functional/callback_helpers.h"
#include "base/no_destructor.h"
#include "base/strings/utf_string_conversions.h"
#include "base/values.h"
#include "browser_core/developer_mode.h"
#include "browser_core/space.h"
#include "browser_core/tab.h"
#include "chrome/browser/profiles/profile.h"
#include "content/public/browser/navigation_handle.h"
#include "content/public/browser/page.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "net/base/net_errors.h"
#include "net/http/http_request_headers.h"
#include "net/http/http_response_headers.h"
#include "services/network/public/mojom/fetch_api.mojom-shared.h"
#include "third_party/blink/public/mojom/loader/resource_load_info.mojom.h"

namespace browser_core {

void PageLogsSpacesChanged() {
  PageLog::SpacesChanged();
}

namespace {

std::set<content::WebContents*>& Logged() {
  static base::NoDestructor<std::set<content::WebContents*>> logged;
  return *logged;
}

const char* LevelName(blink::mojom::ConsoleMessageLevel level) {
  switch (level) {
    case blink::mojom::ConsoleMessageLevel::kVerbose:
      return "verbose";
    case blink::mojom::ConsoleMessageLevel::kInfo:
      return "info";
    case blink::mojom::ConsoleMessageLevel::kWarning:
      return "warning";
    case blink::mojom::ConsoleMessageLevel::kError:
      return "error";
  }
  return "info";
}

page_log::Headers HeadersOf(const base::DictValue* headers) {
  page_log::Headers kept;
  if (!headers) {
    return kept;
  }
  for (const auto [name, value] : *headers) {
    if (value.is_string() && page_log::Kept(name)) {
      kept[name] = value.GetString();
    }
  }
  return kept;
}

bool Primary(content::RenderFrameHost* frame) {
  return frame && frame->GetPage().IsPrimary();
}

}

PageLog::PageLog(content::WebContents* contents, std::string agent)
    : content::WebContentsObserver(contents),
      content::WebContentsUserData<PageLog>(*contents),
      agent_(std::move(agent)),
      client_(*contents) {
  client_.SetEventCallback(base::BindRepeating(&PageLog::Heard, base::Unretained(this)));
  client_.SetClosedCallback(base::BindRepeating(&PageLog::Forget, base::Unretained(this)));
  Logged().insert(contents);
  const GURL url = contents->GetLastCommittedURL();
  Profile* profile = Profile::FromBrowserContext(contents->GetBrowserContext());
  kept_ = url.SchemeIsHTTPOrHTTPS() && !profile->IsOffTheRecord();
  log_.NewPage(false);
  Follow(DeveloperModeNow());
}

PageLog::~PageLog() {
  Detach();
  Logged().erase(&GetWebContents());
}

void PageLog::SpacesChanged() {
  std::map<content::WebContents*, std::string> owned;
  for (const Space* space : Space::All()) {
    if (!space->agent()) {
      continue;
    }
    std::vector<bc_id> tabs = space->pinned();
    tabs.insert(tabs.end(), space->today().begin(), space->today().end());
    for (bc_id id : tabs) {
      if (Tab* tab = Tab::Get(id); tab && tab->web_contents()) {
        owned[tab->web_contents()] = space->agent()->id;
      }
    }
  }
  for (content::WebContents* contents : std::set<content::WebContents*>(Logged())) {
    PageLog* log = FromWebContents(contents);
    auto it = owned.find(contents);
    if (log && (it == owned.end() || it->second != log->agent_)) {
      contents->RemoveUserData(UserDataKey());
    }
  }
  for (const auto& [contents, agent] : owned) {
    if (!FromWebContents(contents)) {
      CreateForWebContents(contents, agent);
    }
  }
}

void PageLog::DeveloperModeChanged(content::WebContents* contents) {
  if (PageLog* log = contents ? FromWebContents(contents) : nullptr) {
    log->Follow(log->DeveloperModeNow());
  }
}

std::optional<std::string> PageLog::For(const std::string& agent,
                                        bc_id tab_id,
                                        bool* developer_mode) {
  Tab* tab = Tab::Get(tab_id);
  if (!tab || !tab->web_contents() || !Space::AgentMayAct(agent, tab_id)) {
    return std::nullopt;
  }
  PageLog* log = FromWebContents(tab->web_contents());
  if (!log || log->agent_ != agent || !log->kept_) {
    return std::nullopt;
  }
  if (developer_mode) {
    *developer_mode = log->log_.developer_mode();
  }
  return log->log_.Json();
}

bool PageLog::DeveloperModeNow() {
  Profile* profile = Profile::FromBrowserContext(GetWebContents().GetBrowserContext());
  return kept_ && developer_mode::On(profile, GetWebContents().GetLastCommittedURL());
}

void PageLog::Follow(bool developer_mode) {
  log_.SetDeveloperMode(developer_mode);
  if (log_.WantsSession()) {
    Attach();
  } else {
    Detach();
  }
}

void PageLog::Attach() {
  if (client_.attached() || !client_.Attach()) {
    return;
  }
  client_.Send("Network.enable", base::DictValue(), base::DoNothing());
}

void PageLog::Detach() {
  Forget();
  client_.Detach();
}

void PageLog::Forget() {
  starting_.clear();
  bodies_.clear();
}

void PageLog::DidFinishNavigation(content::NavigationHandle* navigation) {
  if (!navigation->IsInPrimaryMainFrame() || !navigation->HasCommitted() ||
      navigation->IsSameDocument()) {
    return;
  }
  Profile* profile = Profile::FromBrowserContext(GetWebContents().GetBrowserContext());
  kept_ = navigation->GetURL().SchemeIsHTTPOrHTTPS() && !profile->IsOffTheRecord();
  starting_.clear();
  bodies_.clear();
  log_.NewPage(false);
  Follow(DeveloperModeNow());
  if (!kept_) {
    return;
  }
  const net::HttpResponseHeaders* response = navigation->GetResponseHeaders();
  const int status = response ? response->response_code() : 0;
  const int net_error = navigation->GetNetErrorCode();
  if (!page_log::Failed(net_error, status)) {
    return;
  }
  log_.Add(page_log::Request{.method = navigation->IsPost() ? "POST" : "GET",
                             .url = navigation->GetURL(),
                             .status = status,
                             .net_error = net_error,
                             .error = net_error ? net::ErrorToString(net_error) : ""});
  if (!log_.developer_mode()) {
    return;
  }
  page_log::Detail detail{.url = navigation->GetURL(), .status = status};
  for (const auto& header : navigation->GetRequestHeaders().GetHeaderVector()) {
    detail.request_headers[header.key] = header.value;
  }
  if (response) {
    size_t at = 0;
    std::string name;
    std::string value;
    while (response->EnumerateHeaderLines(&at, &name, &value)) {
      std::string& kept = detail.response_headers[name];
      kept = kept.empty() ? value : kept + "\n" + value;
    }
  }
  log_.Add("navigation", std::move(detail));
}

void PageLog::ResourceLoadComplete(content::RenderFrameHost* frame,
                                   const content::GlobalRequestID& request_id,
                                   const GURL& original_url,
                                   const blink::mojom::ResourceLoadInfo& info) {
  if (!kept_ || !Primary(frame) || !page_log::Failed(info.net_error, info.http_status_code)) {
    return;
  }
  if (frame->IsInPrimaryMainFrame() &&
      info.request_destination == network::mojom::RequestDestination::kDocument) {
    return;
  }
  log_.Add(page_log::Request{.method = info.method,
                             .url = info.final_url,
                             .status = info.http_status_code,
                             .net_error = info.net_error,
                             .error = info.net_error ? net::ErrorToString(info.net_error) : ""});
}

void PageLog::OnDidAddMessageToConsole(content::RenderFrameHost* frame,
                                       blink::mojom::ConsoleMessageLevel level,
                                       const std::u16string& message,
                                       int32_t line,
                                       const std::u16string& source,
                                       const std::optional<std::u16string>& stack) {
  if (!kept_ || !log_.developer_mode() || !Primary(frame)) {
    return;
  }
  log_.Add(page_log::Message{.level = LevelName(level),
                             .text = base::UTF16ToUTF8(message),
                             .source = base::UTF16ToUTF8(source),
                             .line = line});
}

void PageLog::Body(std::string request, const base::DictValue* result) {
  if (!bodies_.erase(request)) {
    return;
  }
  const std::string* body = result ? result->FindString("body") : nullptr;
  if (body && log_.developer_mode()) {
    log_.Body(request, *body, result->FindBool("base64Encoded").value_or(false));
  }
}

void PageLog::Heard(const std::string& method,
                    const base::DictValue& params,
                    const std::string& session) {
  const std::string* request = params.FindString("requestId");
  if (!request || !log_.developer_mode()) {
    return;
  }
  if (method == "Network.requestWillBeSent") {
    if (starting_.size() < page_log::kMostRequests) {
      starting_[*request] = HeadersOf(params.FindDictByDottedPath("request.headers"));
    }
  } else if (method == "Network.responseReceived") {
    auto started = starting_.find(*request);
    page_log::Headers sent =
        started == starting_.end() ? page_log::Headers() : std::move(started->second);
    if (started != starting_.end()) {
      starting_.erase(started);
    }
    const base::DictValue* response = params.FindDict("response");
    const int status = response ? response->FindInt("status").value_or(0) : 0;
    const std::string* url = response ? response->FindString("url") : nullptr;
    if (!url || !page_log::Failed(0, status)) {
      return;
    }
    log_.Add(*request,
             page_log::Detail{.url = GURL(*url),
                              .status = status,
                              .request_headers = std::move(sent),
                              .response_headers = HeadersOf(response->FindDict("headers"))});
  } else if (method == "Network.loadingFinished") {
    if (log_.HasDetail(*request) && !bodies_.contains(*request)) {
      bodies_.insert(*request);
      client_.Send("Network.getResponseBody", base::DictValue().Set("requestId", *request),
                   base::BindOnce(&PageLog::Body, weak_factory_.GetWeakPtr(), *request));
    }
  } else if (method == "Network.loadingFailed") {
    starting_.erase(*request);
  }
}

WEB_CONTENTS_USER_DATA_KEY_IMPL(PageLog);

}
