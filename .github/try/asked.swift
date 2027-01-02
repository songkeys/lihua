// Says when a window of macOS's own questions comes up, to the tenth of a second.
import CoreGraphics
import Foundation
let clock = DateFormatter(); clock.dateFormat = "HH:mm:ss.SSS"
var open = Set<Int>()
while true {
  let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  let now = Set(all.filter { ($0[kCGWindowOwnerName as String] as? String) == "UserNotificationCenter" }.compactMap { $0[kCGWindowNumber as String] as? Int })
  for id in now.subtracting(open) { print("\(clock.string(from: Date())) a question comes up (\(id))"); fflush(stdout) }
  open = now
  usleep(100_000)
}
