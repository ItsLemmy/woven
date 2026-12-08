#import <Cocoa/Cocoa.h>

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

namespace {

void Say(NSString* line) {
  printf("%s\n", line.UTF8String);
  fflush(stdout);
}

// The display a full-screen window may take: the run's stage display, or the Mac's built-in one
// when the run is pinned to it. Never the main display, where the owner's menu bar is, and never
// one sharing its Space with the others, where full screen takes every display.
NSScreen* FullScreenOn(NSString** no) {
  if (!NSScreen.screensHaveSeparateSpaces) {
    *no = @"displays share one Space";
    return nil;
  }
  const char* stage = getenv("HEADLESS_STAGE_DISPLAY");
  const bool builtin = strcmp(getenv("BROWSER_DISPLAY") ?: "", "builtin") == 0;
  if (!stage && !builtin) {
    *no = @"the run is pinned to no display of its own";
    return nil;
  }
  const unsigned long wanted = stage ? strtoul(stage, nullptr, 10) : 0;
  NSScreen* found = nil;
  for (NSScreen* each in NSScreen.screens) {
    const CGDirectDisplayID number = [each.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
    if (stage ? number == wanted : CGDisplayIsBuiltin(number)) {
      found = each;
    }
  }
  if (!found) {
    *no = stage ? @"the stage display is gone" : @"no built-in display";
    return nil;
  }
  if (found == NSScreen.screens.firstObject) {
    *no = @"that display is the main one";
    return nil;
  }
  return found;
}

}

int main() {
  @autoreleasepool {
    NSApplication* app = NSApplication.sharedApplication;
    app.activationPolicy = NSApplicationActivationPolicyRegular;
    NSWindow* window = [[NSWindow alloc] initWithContentRect:NSMakeRect(20, 20, 240, 120)
                                                   styleMask:NSWindowStyleMaskTitled |
                                                            NSWindowStyleMaskResizable
                                                     backing:NSBackingStoreBuffered
                                                       defer:NO];
    window.title = @"Other app";
    window.releasedWhenClosed = NO;
    window.collectionBehavior |= NSWindowCollectionBehaviorFullScreenPrimary;
    [NSNotificationCenter.defaultCenter
        addObserverForName:NSApplicationDidBecomeActiveNotification
                    object:nil
                     queue:nil
                usingBlock:^(NSNotification*) {
                  [window makeKeyAndOrderFront:nil];
                  Say(@"active");
                }];
    [NSNotificationCenter.defaultCenter
        addObserverForName:NSApplicationDidFinishLaunchingNotification
                    object:nil
                     queue:nil
                usingBlock:^(NSNotification*) {
                  [window orderFront:nil];
                  Say([NSString stringWithFormat:@"ready %d", getpid()]);
                }];
    [NSNotificationCenter.defaultCenter
        addObserverForName:NSWindowDidEnterFullScreenNotification
                    object:window
                     queue:nil
                usingBlock:^(NSNotification*) {
                  Say(@"fullscreen");
                }];
    [NSNotificationCenter.defaultCenter
        addObserverForName:NSWindowDidExitFullScreenNotification
                    object:window
                     queue:nil
                usingBlock:^(NSNotification*) {
                  Say(@"windowed");
                }];
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
      char line[64];
      while (fgets(line, sizeof line, stdin)) {
        int pid = 0;
        if (sscanf(line, "back %d", &pid) == 1) {
          dispatch_async(dispatch_get_main_queue(), ^{
            NSRunningApplication* to =
                [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
            if (!to) {
              Say([NSString stringWithFormat:@"no app of process %d", pid]);
              return;
            }
            if (@available(macOS 14, *)) {
              [NSApp yieldActivationToApplication:to];
              [to activateFromApplication:NSRunningApplication.currentApplication options:0];
            }
            Say([NSString stringWithFormat:@"yielded to %d", pid]);
          });
        } else if (strcmp(line, "fullscreen\n") == 0) {
          dispatch_async(dispatch_get_main_queue(), ^{
            NSString* no = nil;
            NSScreen* screen = FullScreenOn(&no);
            if (!screen) {
              Say([NSString stringWithFormat:@"no fullscreen: %@", no]);
              return;
            }
            [window setFrameOrigin:NSMakePoint(screen.frame.origin.x + 20,
                                               screen.frame.origin.y + 20)];
            [window toggleFullScreen:nil];
          });
        } else if (strcmp(line, "windowed\n") == 0) {
          dispatch_async(dispatch_get_main_queue(), ^{
            [window toggleFullScreen:nil];
          });
        }
      }
      dispatch_async(dispatch_get_main_queue(), ^{
        [NSApp terminate:nil];
      });
    });
    [app run];
  }
  return 0;
}
