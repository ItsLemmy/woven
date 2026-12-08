#include "browser_core/page_tools.h"

#include <optional>
#include <utility>

#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/values.h"

namespace browser_core::page_tools {

std::string Listed(const std::vector<Tool>& tools, const std::string& top_origin) {
  base::ListValue listed;
  for (const Tool& tool : tools) {
    if (tool.name.empty() || tool.origin.empty() || tool.origin != top_origin) {
      continue;
    }
    base::DictValue each;
    each.Set("name", tool.name);
    if (!tool.title.empty()) {
      each.Set("title", tool.title);
    }
    each.Set("description", tool.description);
    std::optional<base::Value> schema =
        base::JSONReader::Read(tool.input_schema, base::JSON_PARSE_RFC);
    if (schema && schema->is_dict()) {
      each.Set("input_schema", std::move(*schema));
    }
    each.Set("read_only", tool.read_only);
    listed.Append(std::move(each));
  }
  return base::WriteJson(listed).value_or("[]");
}

}
