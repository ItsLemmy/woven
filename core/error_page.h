#ifndef BROWSER_CORE_ERROR_PAGE_H_
#define BROWSER_CORE_ERROR_PAGE_H_

#include <string>

#include "base/values.h"

namespace net {
class SSLInfo;
}

namespace browser_core {

std::string ErrorPageHtml(const base::DictValue& strings);

// Chromium's SSL interstitial, in this look (chromium-core-certificate-page.patch).
std::string CertificateErrorReason(int net_error, const net::SSLInfo& ssl_info);
std::string CertificateErrorPageHtml(const net::SSLInfo& ssl_info, const std::u16string& host);

}

#endif
