#ifndef BROWSER_CORE_APP_SCALE_H_
#define BROWSER_CORE_APP_SCALE_H_

namespace browser_core {

// The app lays out in points (physical pixels / the window's DPI scale); Chromium lays out in DIPs
// (physical pixels / its device scale factor). On Windows that factor is the DPI scale times
// Settings > Accessibility > Text size, so a DIP spans this many points: the text scale (1 at
// 100 %). Multiply a DIP length by it for points, divide a point length by it for DIPs.
inline double PointsPerDip(double device_scale_factor, double ui_scale) {
  return ui_scale > 0 && device_scale_factor > 0 ? device_scale_factor / ui_scale : 1;
}

}  // namespace browser_core

#endif  // BROWSER_CORE_APP_SCALE_H_
