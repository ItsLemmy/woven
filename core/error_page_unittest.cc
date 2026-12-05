#include "browser_core/error_page.h"

#include <string>

#include "base/values.h"
#include "net/base/net_errors.h"
#include "net/cert/cert_status_flags.h"
#include "net/ssl/ssl_info.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

TEST(ErrorPageTest, EachCertificateErrorSaysWhatIsWrong) {
  net::SSLInfo info;
  EXPECT_EQ(CertificateErrorReason(net::ERR_CERT_DATE_INVALID, info), "has expired");
  EXPECT_EQ(CertificateErrorReason(net::ERR_CERT_AUTHORITY_INVALID, info),
            "isn’t from an authority Woven trusts");
  EXPECT_EQ(CertificateErrorReason(net::ERR_CERT_COMMON_NAME_INVALID, info),
            "belongs to a different site");
  EXPECT_EQ(CertificateErrorReason(net::ERR_CERT_WEAK_KEY, info), "isn’t valid");
}

TEST(ErrorPageTest, TheCertificatePageEscapesTheHostAndOffersNoWayPast) {
  net::SSLInfo info;
  info.cert_status = net::CERT_STATUS_DATE_INVALID;
  std::string html = CertificateErrorPageHtml(info, u"a<b>.example");
  EXPECT_NE(html.find("<b>a&lt;b&gt;.example</b> has expired."), std::string::npos);
  EXPECT_NE(html.find("dontProceed"), std::string::npos);
  EXPECT_NE(html.find("showCertificateViewer"), std::string::npos);
  EXPECT_EQ(html.find("proceed()"), std::string::npos);
  EXPECT_EQ(html.find("$"), std::string::npos);
}

TEST(ErrorPageTest, TheNetErrorPageCarriesChromiumsStringsAsData) {
  base::DictValue strings;
  strings.Set("title", "<script>");
  strings.Set("isOfflineError", true);
  std::string html = ErrorPageHtml(strings);
  EXPECT_NE(html.find("<title>&lt;script&gt;</title>"), std::string::npos);
  EXPECT_NE(html.find("\\u003cscript>"), std::string::npos);
  EXPECT_NE(html.find("mask=\"url(#woven-error-mark)\""), std::string::npos);
  EXPECT_EQ(html.find("Press Space"), std::string::npos);
}

}
}
