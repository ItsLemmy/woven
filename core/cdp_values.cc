#include "browser_core/cdp_values.h"

#include <algorithm>
#include <utility>

#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/strings/string_util.h"

namespace browser_core {

namespace {

template <typename Same>
std::optional<std::string> FindAttribute(const base::DictValue& node,
                                         std::string_view name,
                                         Same same) {
  const base::ListValue* attributes = node.FindList("attributes");
  for (size_t i = 0; attributes && i + 1 < attributes->size(); i += 2) {
    const std::string* each = (*attributes)[i].GetIfString();
    const std::string* value = (*attributes)[i + 1].GetIfString();
    if (each && value && same(*each, name)) {
      return *value;
    }
  }
  return std::nullopt;
}

std::string ErrorJson(std::string_view message) {
  return base::WriteJson(base::DictValue().Set("message", message)).value_or("{}");
}

}

std::optional<std::string> CdpCommand(int id,
                                      std::string_view method,
                                      base::DictValue params,
                                      std::string_view session) {
  base::DictValue command =
      base::DictValue().Set("id", id).Set("method", method).Set("params", std::move(params));
  if (!session.empty()) {
    command.Set("sessionId", session);
  }
  return base::WriteJson(command);
}

std::optional<base::DictValue> CdpParse(base::span<const uint8_t> message) {
  return base::JSONReader::ReadDict(
      std::string_view(reinterpret_cast<const char*>(message.data()), message.size()),
      base::JSON_PARSE_RFC);
}

std::optional<std::string> CdpAttribute(const base::DictValue& node, std::string_view name) {
  return FindAttribute(node, name, [](std::string_view a, std::string_view b) { return a == b; });
}

std::optional<std::string> CdpAttributeAnyCase(const base::DictValue& node, std::string_view name) {
  return FindAttribute(node, name, [](std::string_view a, std::string_view b) {
    return base::EqualsCaseInsensitiveASCII(a, b);
  });
}

std::optional<gfx::RectF> CdpQuadBounds(const base::ListValue& quad) {
  if (quad.size() < 8) {
    return std::nullopt;
  }
  double xs[4];
  double ys[4];
  for (size_t corner = 0; corner < 4; ++corner) {
    xs[corner] = quad[2 * corner].GetIfDouble().value_or(0);
    ys[corner] = quad[2 * corner + 1].GetIfDouble().value_or(0);
  }
  const auto [left, right] = std::ranges::minmax(xs);
  const auto [top, bottom] = std::ranges::minmax(ys);
  return gfx::RectF(static_cast<float>(left), static_cast<float>(top),
                    static_cast<float>(right - left), static_cast<float>(bottom - top));
}

CdpOutcome CdpOutcomeOf(const base::DictValue* response) {
  if (!response) {
    return {false, ErrorJson("The tab's page closed or detached before it answered.")};
  }
  if (const base::DictValue* error = response->FindDict("error")) {
    return {false, base::WriteJson(*error).value_or(ErrorJson("The page's error can't be read."))};
  }
  const base::DictValue* result = response->FindDict("result");
  return {true, result ? base::WriteJson(*result).value_or("{}") : "{}"};
}

}
