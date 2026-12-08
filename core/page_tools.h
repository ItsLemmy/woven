#ifndef BROWSER_CORE_PAGE_TOOLS_H_
#define BROWSER_CORE_PAGE_TOOLS_H_

#include <string>
#include <vector>

namespace browser_core::page_tools {

// A tool a page registered through document.modelContext (WebMCP), in the page's own words.
struct Tool {
  std::string name;
  std::string title;
  std::string description;
  // JSON, as the page gave it; it may not parse.
  std::string input_schema;
  // The page's own hint, which decides nothing.
  bool read_only = false;
  // The serialized origin of the frame that registered it.
  std::string origin;
};

// The tools of |top_origin|, the top frame's, as a JSON array of {name, title, description,
// input_schema, read_only}, in the order given. A tool of any other origin, as a frame's, is left
// out, and so is a schema that isn't a JSON object.
std::string Listed(const std::vector<Tool>& tools, const std::string& top_origin);

}

#endif
