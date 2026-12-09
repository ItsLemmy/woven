#include "browser_core/app_scale.h"

#include <cmath>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

constexpr int kDpis[] = {96, 120, 144, 192};  // 100, 125, 150, 200 %
constexpr double kTexts[] = {1.0, 1.25, 1.5};

// Chromium's factor on Windows is the DPI scale times the Text size; the app's
// is the DPI scale.
double ChromiumScale(int dpi, double text) { return dpi / 96.0 * text; }

TEST(AppScaleTest, APointSpansTheTextScaleInDipsAtEveryDpi) {
  for (int dpi : kDpis) {
    for (double text : kTexts) {
      EXPECT_NEAR(PointsPerDip(ChromiumScale(dpi, text), dpi / 96.0), text, 1e-9)
          << dpi << " dpi, " << text << " text";
    }
  }
}

TEST(AppScaleTest, AtOneHundredPercentTextPointsAndDipsAreTheSame) {
  for (int dpi : kDpis) {
    EXPECT_DOUBLE_EQ(PointsPerDip(dpi / 96.0, dpi / 96.0), 1);
  }
}

TEST(AppScaleTest, APointAndADipRoundTripAtEveryDpiAndTextSize) {
  for (int dpi : kDpis) {
    for (double text : kTexts) {
      const double per_dip = PointsPerDip(ChromiumScale(dpi, text), dpi / 96.0);
      for (int points : {0, 1, 100, 480, 1000, 1920}) {
        const int dips = static_cast<int>(std::lround(points / per_dip));
        EXPECT_NEAR(dips * per_dip, points, per_dip / 2 + 1e-9)
            << points << " points at " << dpi << " dpi, " << text << " text";
      }
    }
  }
}

TEST(AppScaleTest, ADockedDevToolsEdgeLandsWhereChromiumPutsItAtOneTenTextSize) {
  // 400 DIPs of DevTools in a 1000-point pane at 110 % text: the edge is 440
  // points, not 400.
  const double per_dip = PointsPerDip(ChromiumScale(96, 1.1), 1.0);
  EXPECT_EQ(std::lround(400 * per_dip), 440);
}

TEST(AppScaleTest, ADegenerateScaleLeavesTheCoordinateAlone) {
  EXPECT_DOUBLE_EQ(PointsPerDip(0, 1), 1);
  EXPECT_DOUBLE_EQ(PointsPerDip(1.5, 0), 1);
}

}  // namespace
}  // namespace browser_core
