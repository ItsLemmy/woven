#ifndef BROWSER_CORE_NATIVE_AD_BLOCK_LISTS_H_
#define BROWSER_CORE_NATIVE_AD_BLOCK_LISTS_H_

#include <string>
#include <string_view>
#include <vector>

#include "base/files/file_path.h"
#include "base/functional/callback_forward.h"
#include "base/memory/scoped_refptr.h"
#include "base/time/time.h"
#include "url/gurl.h"

namespace network {
class SharedURLLoaderFactory;
}

namespace browser_core {

struct NativeAdBlockList {
  std::string key;
  std::vector<GURL> addresses;
  base::TimeDelta update_after;
  base::FilePath last_good;
};

inline constexpr std::string_view kCookieNoticeAdBlockLists[] = {"fanboy-cookiemonster",
                                                               "ublock-cookies-easylist"};

bool CookieNoticeAdBlockList(std::string_view key);

bool AdBlockListOnByDefault(std::string_view key, bool shipped_on, bool cookie_notices_hidden);

base::FilePath DownloadedAdBlockList(const std::string& key);

bool AnyNativeAdBlockListLongOutOfDate(const std::vector<NativeAdBlockList>& lists);

void UpdateNativeAdBlockLists(std::vector<NativeAdBlockList> lists,
                              scoped_refptr<network::SharedURLLoaderFactory> factory,
                              base::OnceCallback<void(std::vector<std::string>)> done);

}

#endif
