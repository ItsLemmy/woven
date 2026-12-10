#include "browser_core/page_tools.h"

#include <optional>

#include "base/json/json_reader.h"
#include "base/values.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::page_tools {
namespace {

constexpr char kTop[] = "https://shop.example";

base::ListValue Parsed(const std::string& json) {
  std::optional<base::Value> value = base::JSONReader::Read(json, base::JSON_PARSE_RFC);
  EXPECT_TRUE(value && value->is_list()) << json;
  return value && value->is_list() ? std::move(*value).TakeList() : base::ListValue();
}

TEST(PageToolsTest, NoToolsListAnEmptyArray) {
  EXPECT_EQ(Listed({}, kTop), "[]");
}

TEST(PageToolsTest, ATopFrameToolIsListedInThePagesOwnWords) {
  const base::ListValue listed = Parsed(Listed(
      {{"add_to_cart", "Add to cart", "Adds \"one\" item\nto the cart",
        R"({"type":"object","properties":{"sku":{"type":"string"}}})", false, kTop},
       {"search", "", "Searches the shop", "", true, kTop}},
      kTop));

  ASSERT_EQ(listed.size(), 2u);
  const base::DictValue& first = listed[0].GetDict();
  EXPECT_EQ(*first.FindString("name"), "add_to_cart");
  EXPECT_EQ(*first.FindString("title"), "Add to cart");
  EXPECT_EQ(*first.FindString("description"), "Adds \"one\" item\nto the cart");
  EXPECT_EQ(*first.FindStringByDottedPath("input_schema.properties.sku.type"), "string");
  EXPECT_EQ(first.FindBool("read_only"), false);
  const base::DictValue& second = listed[1].GetDict();
  EXPECT_EQ(*second.FindString("name"), "search");
  EXPECT_FALSE(second.Find("title"));
  EXPECT_FALSE(second.Find("input_schema"));
  EXPECT_EQ(second.FindBool("read_only"), true);
}

TEST(PageToolsTest, AToolOfAnotherOriginIsNotListed) {
  const base::ListValue listed =
      Parsed(Listed({{"pay", "", "Pays", "", false, "https://ads.example"},
                     {"opaque", "", "", "", false, ""},
                     {"", "", "Has no name", "", false, kTop},
                     {"cart", "", "Shows the cart", "", true, kTop}},
                    kTop));

  ASSERT_EQ(listed.size(), 1u);
  EXPECT_EQ(*listed[0].GetDict().FindString("name"), "cart");
}

TEST(PageToolsTest, ASchemaThatIsntAnObjectIsLeftOut) {
  for (const char* schema : {"not json", "[1,2]", "\"string\"", "{\"type\":"}) {
    const base::ListValue listed = Parsed(Listed({{"tool", "", "", schema, false, kTop}}, kTop));
    ASSERT_EQ(listed.size(), 1u) << schema;
    EXPECT_FALSE(listed[0].GetDict().Find("input_schema")) << schema;
  }
}

}
}
