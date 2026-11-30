import Foundation
import ScreenCaptureKit

let environment = ProcessInfo.processInfo.environment
let pid = Int32(environment["PID"]!)!
let seconds = Double(environment["SECONDS_LONG"]!)!
let out = URL(fileURLWithPath: environment["OUT"]!)

func fail(_ message: String) -> Never {
  FileHandle.standardError.write(Data((message + "\n").utf8))
  exit(1)
}

final class Finished: NSObject, SCRecordingOutputDelegate {
  var done: CheckedContinuation<Void, Never>?
  func recordingOutputDidFinishRecording(_ recordingOutput: SCRecordingOutput) {
    done?.resume()
  }
  func recordingOutput(_ recordingOutput: SCRecordingOutput, didFailWithError error: Error) {
    fail("recording failed: \(error)")
  }
}

final class Ended: NSObject, SCStreamDelegate {
  var began: Date?
  var planned = 0.0
  func stream(_ stream: SCStream, didStopWithError error: Error) {
    let when = began.map {
      String(format: "%.1f s into %.1f s", Date().timeIntervalSince($0), planned)
    } ?? "before its first frame"
    fail("the stream ended by itself \(when): \(error)")
  }
}

let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true)
let windows = content.windows.filter { $0.owningApplication?.processID == pid }
guard let main = windows.filter({ $0.windowLayer == 0 })
  .max(by: { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height })
else { fail("process \(pid) has no window on screen") }
guard let app = main.owningApplication else { fail("no app owns the window") }
guard let display = content.displays.first(where: { $0.frame.intersects(main.frame) })
else { fail("no display shows the window") }

let filter = SCContentFilter(display: display, including: [app], exceptingWindows: [])
let config = SCStreamConfiguration()
config.sourceRect = main.frame.offsetBy(dx: -display.frame.minX, dy: -display.frame.minY)
config.width = Int(main.frame.width * CGFloat(filter.pointPixelScale))
config.height = Int(main.frame.height * CGFloat(filter.pointPixelScale))
config.minimumFrameInterval = CMTime(value: 1, timescale: 60)
config.showsCursor = false

let recording = SCRecordingOutputConfiguration()
recording.outputURL = out
recording.outputFileType = .mp4
recording.videoCodecType = .h264
let finished = Finished()
let output = SCRecordingOutput(configuration: recording, delegate: finished)
let ended = Ended()
ended.planned = seconds
let stream = SCStream(filter: filter, configuration: config, delegate: ended)
try? FileManager.default.removeItem(at: out)
try stream.addRecordingOutput(output)
try await withCheckedThrowingContinuation { (started: CheckedContinuation<Void, Error>) in
  stream.startCapture { error in
    if let error { started.resume(throwing: error) } else { started.resume() }
  }
}
ended.began = Date()
print("recording")
fflush(stdout)
try await Task.sleep(for: .seconds(seconds))
do {
  let late = String(format: "no recordingOutputDidFinishRecording came in 5 s after stopCapture, "
    + "at the end of its %.1f s recording", seconds)
  DispatchQueue.global().asyncAfter(deadline: .now() + 5) { fail(late) }
}
await withCheckedContinuation { continuation in
  finished.done = continuation
  stream.stopCapture { error in
    if let error { fail("stopping failed: \(error)") }
  }
}
