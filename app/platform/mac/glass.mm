#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <objc/runtime.h>

#include <algorithm>

#include "../host.h"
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

@interface TopDownView : NSView
@end

@implementation TopDownView
- (BOOL)isFlipped {
  return YES;
}
- (NSView*)hitTest:(NSPoint)point {
  return nil;
}
@end

@interface LiquidGlass : NSObject
@property(nonatomic, strong) NSMutableArray<NSView*>* clips;
@property(nonatomic, strong) CALayer* mask;
@property(nonatomic, strong) CAShapeLayer* around;
@property(nonatomic, strong) NSMutableArray<CAShapeLayer*>* insides;
@property(nonatomic, strong) NSColor* background;
@property(nonatomic) BOOL cleared;
@end

@implementation LiquidGlass
@end

namespace {

char g_liquid_key;
constexpr size_t kPlateValues = 16;

bool Checked() {
  static const bool checked = getenv("BROWSER_DRIVE") || getenv("BROWSER_CHECK");
  return checked;
}

NSDictionary* Still() {
  return @{
    @"path" : NSNull.null,
    @"fillColor" : NSNull.null,
    @"position" : NSNull.null,
    @"bounds" : NSNull.null,
    @"frame" : NSNull.null,
    @"contentsScale" : NSNull.null,
    @"hidden" : NSNull.null,
  };
}

CAShapeLayer* StillShape() {
  CAShapeLayer* shape = [CAShapeLayer layer];
  shape.actions = Still();
  return shape;
}

NSRect InHolder(NSView* view, NSRect rect) {
  const NSRect frame = view.frame;
  const CGFloat y = view.superview.isFlipped ? NSMinY(frame) + NSMinY(rect)
                                             : NSMaxY(frame) - NSMaxY(rect);
  return NSMakeRect(NSMinX(frame) + NSMinX(rect), y, NSWidth(rect), NSHeight(rect));
}

API_AVAILABLE(macos(26.0))
CGPathRef CopySeen(NSRect plate, double radius, NSRect clip) {
  const CGFloat round = std::max<CGFloat>(
      0, std::min<CGFloat>(radius, std::min(NSWidth(plate), NSHeight(plate)) / 2));
  CGPathRef rounded = CGPathCreateWithRoundedRect(NSRectToCGRect(plate), round, round, nullptr);
  CGPathRef area = CGPathCreateWithRect(NSRectToCGRect(clip), nullptr);
  CGPathRef seen = CGPathCreateCopyByIntersectingPath(rounded, area, false);
  CGPathRelease(rounded);
  CGPathRelease(area);
  return seen;
}

NSVisualEffectView* WindowMaterialBeside(NSView* view) {
  for (NSView* sibling in view.superview.subviews) {
    if ([sibling.identifier isEqualToString:kWindowMaterial]) {
      return (NSVisualEffectView*)sibling;
    }
  }
  return nil;
}

void ClearWindow(LiquidGlass* liquid, NSWindow* window) {
  if (!window.opaque) {
    return;
  }
  if (!liquid.cleared) {
    liquid.background = window.backgroundColor;
    liquid.cleared = YES;
  }
  window.opaque = NO;
  window.backgroundColor = NSColor.clearColor;
  [window invalidateShadow];
  if (Checked()) {
    fprintf(stderr, "browser: window clear under the glass\n");
  }
}

void RestoreWindow(LiquidGlass* liquid, NSWindow* window) {
  if (!liquid.cleared) {
    return;
  }
  liquid.cleared = NO;
  window.opaque = YES;
  window.backgroundColor = liquid.background ?: NSColor.windowBackgroundColor;
  liquid.background = nil;
  [window invalidateShadow];
  if (Checked()) {
    fprintf(stderr, "browser: window opaque again\n");
  }
}

void Uncut(LiquidGlass* liquid, NSView* view) {
  CALayer* layer = WindowMaterialBeside(view).layer;
  if (liquid.mask && layer.mask == liquid.mask) {
    layer.mask = nil;
  }
  RestoreWindow(liquid, view.window);
}

API_AVAILABLE(macos(26.0))
void CutMaterial(LiquidGlass* liquid, NSView* view, CALayer* layer, const double* plates,
                 size_t count) {
  if (!liquid.mask) {
    liquid.mask = [CALayer layer];
    liquid.mask.actions = Still();
    liquid.mask.geometryFlipped = YES;
    liquid.around = StillShape();
    liquid.around.fillRule = kCAFillRuleEvenOdd;
    liquid.around.fillColor = NSColor.blackColor.CGColor;
    [liquid.mask addSublayer:liquid.around];
    liquid.insides = [NSMutableArray array];
  }
  NSVisualEffectView* material = WindowMaterialBeside(view);
  const CGFloat scale = view.window.backingScaleFactor ?: 2;
  const NSRect frame = view.frame;
  const NSRect under = material.frame;
  const CGFloat dx = NSMinX(frame) - NSMinX(under);
  const CGFloat dy = view.superview.isFlipped ? NSMinY(frame) - NSMinY(under)
                                              : NSMaxY(under) - NSMaxY(frame);
  liquid.mask.frame = layer.bounds;
  liquid.mask.contentsScale = scale;
  CGMutablePathRef around = CGPathCreateMutable();
  CGPathAddRect(around, nullptr, CGRectMake(-1e5, -1e5, 2e5, 2e5));
  for (size_t index = 0; index < count; index++) {
    const double* at = &plates[kPlateValues * index];
    const NSRect plate = NSOffsetRect(NSMakeRect(at[0], at[1], at[2], at[3]), dx, dy);
    const NSRect clip = NSOffsetRect(NSMakeRect(at[7], at[8], at[9], at[10]), dx, dy);
    CGPathRef seen = CopySeen(plate, at[4], clip);
    if (seen) {
      CGPathAddPath(around, nullptr, seen);
    }
    if (index == liquid.insides.count) {
      CAShapeLayer* inside = StillShape();
      [liquid.mask addSublayer:inside];
      [liquid.insides addObject:inside];
    }
    CAShapeLayer* inside = liquid.insides[index];
    inside.path = seen;
    inside.fillColor = [NSColor colorWithWhite:0 alpha:1 - at[5] * at[15]].CGColor;
    inside.contentsScale = scale;
    inside.hidden = seen == nullptr;
    CGPathRelease(seen);
  }
  for (size_t index = count; index < liquid.insides.count; index++) {
    liquid.insides[index].hidden = YES;
  }
  liquid.around.path = around;
  liquid.around.contentsScale = scale;
  CGPathRelease(around);
  if (layer.mask != liquid.mask) {
    layer.mask = liquid.mask;
  }
  ClearWindow(liquid, view.window);
}

}

bool host_has_liquid_glass(void) {
  if (@available(macOS 26.0, *)) {
    return true;
  }
  return false;
}

bool host_liquid_glass_shown(void) {
  NSWorkspace* workspace = NSWorkspace.sharedWorkspace;
  return !workspace.accessibilityDisplayShouldReduceTransparency &&
         !workspace.accessibilityDisplayShouldIncreaseContrast;
}

bool host_set_liquid_glass(void* ui_view, const double* plates, size_t count) {
  if (@available(macOS 26.0, *)) {
    NSView* view = (__bridge NSView*)ui_view;
    NSView* holder = view.superview;
    LiquidGlass* liquid = objc_getAssociatedObject(view, &g_liquid_key);
    if (count == 0) {
      for (NSView* clipper in liquid.clips) {
        clipper.hidden = YES;
      }
      if (liquid) {
        Uncut(liquid, view);
      }
      return true;
    }
    NSVisualEffectView* material = WindowMaterialBeside(view);
    if (!holder || !view.window || !material) {
      return false;
    }
    material.wantsLayer = YES;
    CALayer* layer = material.layer;
    if (!layer) {
      return false;
    }
    if (!liquid) {
      liquid = [LiquidGlass new];
      liquid.clips = [NSMutableArray array];
      objc_setAssociatedObject(view, &g_liquid_key, liquid, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    }
    for (size_t index = 0; index < count; index++) {
      const double* at = &plates[kPlateValues * index];
      const NSRect plate = NSMakeRect(at[0], at[1], at[2], at[3]);
      const NSRect clip = NSMakeRect(at[7], at[8], at[9], at[10]);
      if (index == liquid.clips.count) {
        TopDownView* clipper = [[TopDownView alloc] initWithFrame:NSZeroRect];
        clipper.wantsLayer = YES;
        clipper.layer.masksToBounds = YES;
        [clipper addSubview:[[NSGlassEffectView alloc] initWithFrame:NSZeroRect]];
        [holder addSubview:clipper positioned:NSWindowBelow relativeTo:view];
        [liquid.clips addObject:clipper];
      }
      NSView* clipper = liquid.clips[index];
      NSGlassEffectView* glass = clipper.subviews.firstObject;
      clipper.frame = InHolder(view, clip);
      glass.frame = NSOffsetRect(plate, -NSMinX(clip), -NSMinY(clip));
      glass.cornerRadius = at[4];
      glass.alphaValue = at[5];
      glass.appearance =
          [NSAppearance appearanceNamed:at[6] != 0 ? NSAppearanceNameAqua : NSAppearanceNameDarkAqua];
      glass.tintColor = [NSColor colorWithSRGBRed:at[11] green:at[12] blue:at[13] alpha:at[14]];
      clipper.hidden = NO;
    }
    for (size_t index = count; index < liquid.clips.count; index++) {
      liquid.clips[index].hidden = YES;
    }
    if (view.window.styleMask & NSWindowStyleMaskFullScreen) {
      Uncut(liquid, view);
    } else {
      CutMaterial(liquid, view, layer, plates, count);
    }
    return true;
  }
  return false;
}

static void ForgetLiquidGlassOf(NSView* view, LiquidGlass* liquid) {
  for (NSView* clipper in liquid.clips) {
    [clipper removeFromSuperview];
  }
  [liquid.clips removeAllObjects];
  Uncut(liquid, view);
  objc_setAssociatedObject(view, &g_liquid_key, nil, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
}

void ForgetLiquidGlass(void* ui_view) {
  NSView* holder = (__bridge NSView*)ui_view;
  for (NSView* view in [@[ holder ] arrayByAddingObjectsFromArray:holder.subviews]) {
    LiquidGlass* liquid = objc_getAssociatedObject(view, &g_liquid_key);
    if (liquid) {
      ForgetLiquidGlassOf(view, liquid);
    }
  }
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
  material.identifier = kWindowMaterial;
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
    [@"backdrop BACKDROP backdrop BACKDROP backdrop BACKDROP"
           drawAtPoint:NSMakePoint(-row * 37 % 200, row * 44)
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
  NSVisualEffectView* material = WindowMaterialBeside(view);
  material.blendingMode = NSVisualEffectBlendingModeWithinWindow;
  PreviewBackdropView* backdrop = [[PreviewBackdropView alloc] initWithFrame:view.frame];
  backdrop.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
  [holder addSubview:backdrop positioned:NSWindowBelow relativeTo:material ?: view];
}
