import Foundation
import ImageIO
import ScreenCaptureKit
import UniformTypeIdentifiers

let pid = Int32(ProcessInfo.processInfo.environment["PID"]!)!
let out = URL(fileURLWithPath: ProcessInfo.processInfo.environment["OUT"]!)
let all = ProcessInfo.processInfo.environment["ALL"] == "all"
let screen = ProcessInfo.processInfo.environment["ALL"] == "screen"
let floating = ProcessInfo.processInfo.environment["ALL"] == "floating"

func fail(_ message: String) -> Never {
  FileHandle.standardError.write(Data((message + "\n").utf8))
  exit(1)
}

// What it's doing, for the limit to say.
final class Stage: @unchecked Sendable {
  private let lock = NSLock()
  private var now = "listing the windows on screen"
  var text: String {
    get {
      lock.lock()
      defer { lock.unlock() }
      return now
    }
    set {
      lock.lock()
      defer { lock.unlock() }
      now = newValue
    }
  }
}
let stage = Stage()
// With READY and GO, ready to capture: wait for the step to ask.
func whenAsked() {
  let env = ProcessInfo.processInfo.environment
  guard let ready = env["READY"], let go = env["GO"] else { return }
  stage.text = "waiting for \(go)"
  guard FileManager.default.createFile(atPath: ready, contents: nil)
  else { fail("can't make \(ready)") }
  while !FileManager.default.fileExists(atPath: go) { usleep(2000) }
}
DispatchQueue.global().asyncAfter(deadline: .now() + 60) {
  FileHandle.standardError.write(
    Data("The capture didn't finish in 60 s, while it was \(stage.text).\n".utf8))
  _exit(124)
}

let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
let windows = content.windows.filter { $0.owningApplication?.processID == pid }
func write(_ image: CGImage, to file: URL) {
  stage.text = "writing \(file.path)"
  guard let png = CGImageDestinationCreateWithURL(file as CFURL, UTType.png.identifier as CFString, 1, nil)
  else { fail("can't write \(file.path)") }
  CGImageDestinationAddImage(png, image, nil)
  guard CGImageDestinationFinalize(png) else { fail("can't write \(file.path)") }
}
let pictures = Int(ProcessInfo.processInfo.environment["PICTURES"] ?? "1") ?? 0
guard pictures >= 1 else { fail("PICTURES isn't a count") }
func capture(_ what: String, _ filter: SCContentFilter, _ config: SCStreamConfiguration) async throws -> Never {
  whenAsked()
  for n in 1...pictures {
    stage.text = "capturing \(what)" + (pictures > 1 ? ", picture \(n)" : "")
    let asked = Int(Date().timeIntervalSince1970 * 1000)
    let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
    let back = Int(Date().timeIntervalSince1970 * 1000)
    if n == 1 {
      write(image, to: out)
    } else {
      let name = out.deletingPathExtension().lastPathComponent + "-\(n)." + out.pathExtension
      write(image, to: out.deletingLastPathComponent().appendingPathComponent(name))
    }
    if pictures > 1 { print("picture \(n) asked \(asked) back \(back)") }
  }
  exit(0)
}
if floating {
  let at = (ProcessInfo.processInfo.environment["FRAME"] ?? "").split(separator: " ")
    .compactMap { Double($0) }
  guard at.count == 4 else { fail("FRAME isn't <x> <y> <width> <height>") }
  let wanted = CGRect(x: at[0], y: at[1], width: at[2], height: at[3])
  let floats = windows.filter { $0.windowLayer > 0 }
  guard let window = floats.first(where: { $0.frame.integral == wanted.integral })
  else { fail("process \(pid) has no floating window at \(wanted), only at \(floats.map { $0.frame })") }
  guard let display = content.displays.first(where: { $0.frame.intersects(window.frame) })
  else { fail("no display shows the floating window") }
  // A display's filter, as below: one for the window alone asserts in a script, which has no
  // window server session of its own.
  let filter = SCContentFilter(display: display, including: [window])
  let config = SCStreamConfiguration()
  config.sourceRect = window.frame.offsetBy(dx: -display.frame.minX, dy: -display.frame.minY)
  config.width = Int(window.frame.width * CGFloat(filter.pointPixelScale))
  config.height = Int(window.frame.height * CGFloat(filter.pointPixelScale))
  config.showsCursor = false
  try await capture("the floating window", filter, config)
}
// The largest normal window; a process can also own invisible helper windows.
guard let main = windows.filter({ $0.windowLayer == 0 })
  .max(by: { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height })
else { fail("process \(pid) has no window on screen") }
guard let display = content.displays.first(where: { $0.frame.intersects(main.frame) })
else { fail("no display shows the window") }

let frame = screen ? display.frame : all
  ? windows.filter { $0.windowLayer == 0 && $0.frame.intersects(display.frame) }
    .reduce(main.frame) { $0.union($1.frame) }.intersection(display.frame)
  : main.frame
let filter = SCContentFilter(display: display, including: windows)
let config = SCStreamConfiguration()
config.sourceRect = frame.offsetBy(dx: -display.frame.minX, dy: -display.frame.minY)
config.width = Int(frame.width * CGFloat(filter.pointPixelScale))
config.height = Int(frame.height * CGFloat(filter.pointPixelScale))
config.showsCursor = false
try await capture("the window", filter, config)
