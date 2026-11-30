#include "browser_core/cdp_pipe.h"

#include <optional>
#include <utility>

#include "base/functional/bind.h"
#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/location.h"
#include "base/no_destructor.h"
#include "base/task/sequenced_task_runner.h"
#include "browser_core/cdp_values.h"
#include "browser_core/tab.h"
#include "content/public/browser/web_contents.h"

namespace browser_core {

namespace {

CdpPipe::EventCallback& Events() {
  static base::NoDestructor<CdpPipe::EventCallback> events;
  return *events;
}

void Answer(CdpPipe::ReplyCallback reply, uint64_t request_id, CdpOutcome outcome) {
  base::OnceClosure answer =
      base::BindOnce(std::move(reply), request_id, outcome.ok, std::move(outcome.json));
  if (!base::SequencedTaskRunner::HasCurrentDefault()) {
    std::move(answer).Run();
    return;
  }
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(FROM_HERE, std::move(answer));
}

CdpOutcome Refusal(std::string_view why) {
  return {false, base::WriteJson(base::DictValue().Set("message", why)).value_or("{}")};
}

}

CdpPipe::CdpPipe(content::WebContents* contents)
    : content::WebContentsUserData<CdpPipe>(*contents), client_(*contents) {
  client_.SetEventCallback(base::BindRepeating(&CdpPipe::Heard, base::Unretained(this)));
}

CdpPipe::~CdpPipe() {
  client_.FailAll();
}

void CdpPipe::Send(content::WebContents* contents,
                   uint64_t request_id,
                   std::string_view method,
                   std::string_view params_json,
                   ReplyCallback reply) {
  std::string why;
  if (Refused(contents, &why)) {
    Detach(contents);
    Answer(std::move(reply), request_id, Refusal(why));
    return;
  }
  std::optional<base::DictValue> params =
      params_json.empty() ? std::optional<base::DictValue>(base::DictValue())
                          : base::JSONReader::ReadDict(params_json, base::JSON_PARSE_RFC);
  if (!params) {
    Answer(std::move(reply), request_id, Refusal("The command's params aren't a JSON object."));
    return;
  }
  if (method.empty()) {
    Answer(std::move(reply), request_id, Refusal("The command has no method."));
    return;
  }
  CreateForWebContents(contents);
  FromWebContents(contents)->client_.Call(
      method, std::move(*params),
      base::BindOnce(
          [](ReplyCallback reply, uint64_t request_id, const base::DictValue* response) {
            Answer(std::move(reply), request_id, CdpOutcomeOf(response));
          },
          std::move(reply), request_id));
}

void CdpPipe::SetEventCallback(EventCallback event) {
  Events() = std::move(event);
}

void CdpPipe::Detach(content::WebContents* contents) {
  if (contents) {
    contents->RemoveUserData(UserDataKey());
  }
}

bool CdpPipe::Refused(content::WebContents* contents, std::string* why) {
  Tab* tab = contents ? Tab::FromWebContents(contents) : nullptr;
  if (!tab) {
    *why = "The pipe drives only the browser's own tabs.";
    return true;
  }
  if (tab->system_page()) {
    *why = "The tab runs in the system engine, which has no DevTools protocol.";
    return true;
  }
  return false;
}

void CdpPipe::Heard(const std::string& method,
                    const base::DictValue& params,
                    const std::string& session) {
  if (!Events()) {
    return;
  }
  std::optional<std::string> json = base::WriteJson(params);
  if (json) {
    Events().Run(&GetWebContents(), method, *json, session);
  }
}

WEB_CONTENTS_USER_DATA_KEY_IMPL(CdpPipe);

}
