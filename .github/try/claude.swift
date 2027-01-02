// Stands in for an assistant's app: says which link opened it.
import AppKit
final class Asked: NSObject, NSApplicationDelegate {
  let window = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 500, height: 300), styleMask: [.titled, .closable], backing: .buffered, defer: false)
  func applicationDidFinishLaunching(_ notification: Notification) { window.title = "Claude"; window.makeKeyAndOrderFront(nil) }
  func application(_ application: NSApplication, open urls: [URL]) {
    let file = Bundle.main.bundleURL.deletingLastPathComponent().appendingPathComponent("asked.txt")
    try? urls.map { $0.absoluteString.removingPercentEncoding ?? "" }.joined(separator: "\n").write(to: file, atomically: true, encoding: .utf8)
  }
}
let asked = Asked()
NSApplication.shared.delegate = asked
NSApplication.shared.setActivationPolicy(.regular)
NSApplication.shared.run()
