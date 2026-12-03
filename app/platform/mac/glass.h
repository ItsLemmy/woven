#pragma once

#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

bool host_set_glass(void* view,
                    double left,
                    double top,
                    double width,
                    double height,
                    double radius,
                    double opacity,
                    bool light);

bool host_set_liquid_glass(void* view,
                           double left,
                           double top,
                           double width,
                           double height,
                           double radius,
                           double opacity,
                           bool light);

void host_preview_material(void* view, bool light);

void host_preview_backdrop(void* view);

#ifdef __cplusplus
}
#endif
