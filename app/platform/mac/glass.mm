#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <objc/runtime.h>

#include "glass.h"

namespace {

char g_glass_key;

struct Shape {
  NSRect plate;
  double radius;
  NSSize size;
};
char g_shape_key;

bool SameShape(const Shape& a, const Shape& b) {
  return NSEqualRects(a.plate, b.plate) && a.radius == b.radius && NSEqualSizes(a.size, b.size);
}

}

bool host_set_glass(void* ui_view,
                    double left,
                    double top,
                    double width,
                    double height,
                    double radius,
                    double opacity,
                    bool light) {
  NSView* view = (__bridge NSView*)ui_view;
  NSView* holder = view.superview;
  const NSSize size = view.bounds.size;
  if (!holder || size.width <= 0 || size.height <= 0) {
    return false;
  }
  NSVisualEffectView* glass = objc_getAssociatedObject(view, &g_glass_key);
  if (!glass) {
    glass = [[NSVisualEffectView alloc] initWithFrame:view.frame];
    glass.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    glass.blendingMode = NSVisualEffectBlendingModeBehindWindow;
    glass.material = NSVisualEffectMaterialHUDWindow;
    glass.state = NSVisualEffectStateActive;
    [holder addSubview:glass positioned:NSWindowBelow relativeTo:view];
    objc_setAssociatedObject(view, &g_glass_key, glass, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
  }
  const NSRect plate = NSMakeRect(left, top, width, height);
  const Shape shape{plate, radius, size};
  NSValue* drawn = objc_getAssociatedObject(view, &g_shape_key);
  Shape was{};
  if (drawn) {
    [drawn getValue:&was size:sizeof(was)];
  }
  if (!drawn || !SameShape(was, shape)) {
    NSImage* mask = [NSImage imageWithSize:size
                                   flipped:YES
                            drawingHandler:^BOOL(NSRect) {
                              [NSColor.blackColor setFill];
                              [[NSBezierPath bezierPathWithRoundedRect:plate
                                                               xRadius:radius
                                                               yRadius:radius] fill];
                              return YES;
                            }];
    mask.resizingMode = NSImageResizingModeStretch;
    glass.maskImage = mask;
    objc_setAssociatedObject(view, &g_shape_key,
                             [NSValue valueWithBytes:&shape objCType:@encode(Shape)],
                             OBJC_ASSOCIATION_RETAIN_NONATOMIC);
  }
  glass.alphaValue = opacity;
  glass.appearance =
      [NSAppearance appearanceNamed:light ? NSAppearanceNameAqua : NSAppearanceNameDarkAqua];
  return true;
}

namespace {

char g_liquid_key;

NSRect FromTop(NSView* view, NSRect rect) {
  const NSRect frame = view.frame;
  return NSMakeRect(NSMinX(frame) + NSMinX(rect),
                    NSMaxY(frame) - NSMinY(rect) - NSHeight(rect), NSWidth(rect),
                    NSHeight(rect));
}

}

bool host_set_liquid_glass(void* ui_view,
                           double left,
                           double top,
                           double width,
                           double height,
                           double radius,
                           double opacity,
                           bool light) {
  NSView* view = (__bridge NSView*)ui_view;
  NSView* holder = view.superview;
  Class glass_class = NSClassFromString(@"NSGlassEffectView");
  if (!holder || !glass_class) {
    return false;
  }
  NSView* glass = objc_getAssociatedObject(view, &g_liquid_key);
  if (!glass) {
    glass = [[glass_class alloc] initWithFrame:NSZeroRect];
    [holder addSubview:glass positioned:NSWindowBelow relativeTo:view];
    objc_setAssociatedObject(view, &g_liquid_key, glass, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
  }
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  glass.frame = FromTop(view, NSMakeRect(left, top, width, height));
  if (getenv("WOVEN_GLASS_HOLE")) {
    const NSSize size = view.bounds.size;
    const NSRect plate = NSMakeRect(left, top, width, height);
    NSImage* mask = [NSImage imageWithSize:size
                                   flipped:YES
                            drawingHandler:^BOOL(NSRect) {
                              NSBezierPath* path = [NSBezierPath bezierPathWithRect:NSMakeRect(0, 0, size.width, size.height)];
                              [path appendBezierPath:[NSBezierPath bezierPathWithRoundedRect:plate
                                                                                     xRadius:radius
                                                                                     yRadius:radius]];
                              path.windingRule = NSWindingRuleEvenOdd;
                              [NSColor.blackColor setFill];
                              [path fill];
                              return YES;
                            }];
    for (NSView* sibling in holder.subviews) {
      if ([sibling isKindOfClass:NSVisualEffectView.class]) {
        ((NSVisualEffectView*)sibling).maskImage = mask;
      }
    }
  }
  [glass setValue:@(radius) forKey:@"cornerRadius"];
  glass.alphaValue = opacity;
  glass.hidden = width <= 0 || height <= 0 || opacity <= 0;
  glass.appearance =
      [NSAppearance appearanceNamed:light ? NSAppearanceNameAqua : NSAppearanceNameDarkAqua];
  [CATransaction commit];
  return true;
}

void host_preview_material(void* ui_view, bool light) {
  NSView* view = (__bridge NSView*)ui_view;
  NSWindow* window = view.window;
  NSView* holder = view.superview;
  if (!window || !holder) {
    return;
  }
  window.opaque = NO;
  window.backgroundColor = NSColor.clearColor;
  NSVisualEffectView* material = [[NSVisualEffectView alloc] initWithFrame:view.frame];
  material.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
  material.blendingMode = NSVisualEffectBlendingModeBehindWindow;
  material.state = NSVisualEffectStateActive;
  material.emphasized = YES;
  material.material = NSVisualEffectMaterialHUDWindow;
  material.appearance =
      [NSAppearance appearanceNamed:light ? NSAppearanceNameAqua : NSAppearanceNameDarkAqua];
  [holder addSubview:material positioned:NSWindowBelow relativeTo:view];
}

@interface PreviewBackdropView : NSView
@end

@implementation PreviewBackdropView
- (void)drawRect:(NSRect)dirty {
  const NSRect bounds = self.bounds;
  [[NSColor colorWithSRGBRed:0.96 green:0.93 blue:0.86 alpha:1] setFill];
  NSRectFill(bounds);
  NSArray<NSColor*>* colors = @[
    [NSColor colorWithSRGBRed:0.93 green:0.27 blue:0.22 alpha:1],
    [NSColor colorWithSRGBRed:0.13 green:0.45 blue:0.93 alpha:1],
    [NSColor colorWithSRGBRed:0.98 green:0.75 blue:0.10 alpha:1],
    [NSColor colorWithSRGBRed:0.10 green:0.65 blue:0.42 alpha:1],
    [NSColor colorWithSRGBRed:0.55 green:0.25 blue:0.80 alpha:1],
    [NSColor colorWithSRGBRed:0.05 green:0.05 blue:0.08 alpha:1],
  ];
  const CGFloat stripe = 22;
  for (int i = 0; NSMinX(bounds) + i * stripe < NSMaxX(bounds) + NSHeight(bounds); i++) {
    NSBezierPath* path = [NSBezierPath bezierPath];
    const CGFloat x = i * stripe * 2;
    [path moveToPoint:NSMakePoint(x, 0)];
    [path lineToPoint:NSMakePoint(x + stripe, 0)];
    [path lineToPoint:NSMakePoint(x + stripe - NSHeight(bounds), NSHeight(bounds))];
    [path lineToPoint:NSMakePoint(x - NSHeight(bounds), NSHeight(bounds))];
    [path closePath];
    [colors[i % colors.count] setFill];
    [path fill];
  }
  for (int i = 0; i < 14; i++) {
    const CGFloat size = 90 + (i * 37) % 120;
    const NSRect circle = NSMakeRect((i * 173) % (int)NSWidth(bounds),
                                     (i * 97) % (int)NSHeight(bounds), size, size);
    [[colors[(i + 2) % colors.count] colorWithAlphaComponent:0.9] setFill];
    [[NSBezierPath bezierPathWithOvalInRect:circle] fill];
  }
  NSDictionary* type = @{
    NSFontAttributeName : [NSFont boldSystemFontOfSize:30],
    NSForegroundColorAttributeName : NSColor.blackColor,
  };
  for (int row = 0; row * 44 < NSHeight(bounds); row++) {
    [@"backdrop BACKDROP backdrop BACKDROP backdrop BACKDROP" drawAtPoint:NSMakePoint(-row * 37 % 200, row * 44)
                                                           withAttributes:type];
  }
}
@end

void host_preview_backdrop(void* ui_view) {
  NSView* view = (__bridge NSView*)ui_view;
  NSView* holder = view.superview;
  if (!holder) {
    return;
  }
  NSView* lowest = nil;
  for (NSView* sibling in holder.subviews) {
    if ([sibling isKindOfClass:NSVisualEffectView.class]) {
      ((NSVisualEffectView*)sibling).blendingMode = NSVisualEffectBlendingModeWithinWindow;
      lowest = lowest ?: sibling;
    }
  }
  PreviewBackdropView* backdrop = [[PreviewBackdropView alloc] initWithFrame:view.frame];
  backdrop.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
  [holder addSubview:backdrop positioned:NSWindowBelow relativeTo:lowest ?: view];
}
