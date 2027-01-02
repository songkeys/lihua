// What macOS itself shows at the top right of a screen: its questions and the notifications of apps. Tells what stands
// there, rests the mouse on it, and presses its buttons as VoiceOver does.
import AppKit
import ApplicationServices

func get(_ element: AXUIElement, _ attribute: String) -> AnyObject? {
  var value: AnyObject?
  return AXUIElementCopyAttributeValue(element, attribute as CFString, &value) == .success ? value : nil
}
func text(_ element: AXUIElement, _ attribute: String) -> String { get(element, attribute) as? String ?? "" }
func said(_ element: AXUIElement) -> String {
  [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].map { text(element, $0) }.filter { !$0.isEmpty }.joined(separator: " / ")
}
func actions(_ element: AXUIElement) -> [String] {
  var names: CFArray?
  return AXUIElementCopyActionNames(element, &names) == .success ? names as? [String] ?? [] : []
}
/// "Name:Done\nTarget:0x0\nSelector:(null)" is what an app's own button is called.
func short(_ action: String) -> String {
  guard action.hasPrefix("Name:") else { return action }
  return String(action.dropFirst(5).prefix { $0 != "\n" })
}
func frame(_ element: AXUIElement) -> CGRect? {
  var point = CGPoint.zero, size = CGSize.zero
  guard let position = get(element, kAXPositionAttribute), let extent = get(element, kAXSizeAttribute) else { return nil }
  AXValueGetValue(position as! AXValue, .cgPoint, &point)
  AXValueGetValue(extent as! AXValue, .cgSize, &size)
  return CGRect(origin: point, size: size)
}
@discardableResult
func walk(_ element: AXUIElement, _ depth: Int = 0, _ visit: (AXUIElement, Int) -> Bool) -> Bool {
  if visit(element, depth) { return true }
  guard depth < 30 else { return false }
  return (get(element, kAXChildrenAttribute) as? [AXUIElement] ?? []).contains { walk($0, depth + 1, visit) }
}
func center() -> AXUIElement? {
  NSWorkspace.shared.runningApplications.first { $0.bundleIdentifier == "com.apple.notificationcenterui" }
    .map { AXUIElementCreateApplication($0.processIdentifier) }
}
func first(_ seconds: Double, _ fits: (AXUIElement) -> Bool) -> AXUIElement? {
  let end = Date().addingTimeInterval(seconds)
  repeat {
    var found: AXUIElement?
    if let center = center() {
      walk(center) { element, _ in
        if fits(element) { found = element }
        return found != nil
      }
    }
    if let found { return found }
    usleep(150_000)
  } while Date() < end
  return nil
}
func move(_ to: CGPoint) {
  CGEvent(mouseEventSource: CGEventSource(stateID: .hidSystemState), mouseType: .mouseMoved, mouseCursorPosition: to, mouseButton: .left)!
    .post(tap: .cghidEventTap)
  usleep(300_000)
}
func click(_ at: CGPoint) {
  move(at)
  for type in [CGEventType.leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: CGEventSource(stateID: .hidSystemState), mouseType: type, mouseCursorPosition: at, mouseButton: .left)!
      .post(tap: .cghidEventTap)
    usleep(120_000)
  }
}

let words = Array(CommandLine.arguments.dropFirst())
switch words.first {
case "list":
  guard let center = center() else { print("no notification center"); exit(1) }
  walk(center) { element, depth in
    let own = actions(element).map(short).filter { !$0.hasPrefix("AX") }
    let what = said(element)
    guard !what.isEmpty || !own.isEmpty || !text(element, kAXSubroleAttribute).isEmpty else { return false }
    let at = frame(element).map { "\(Int($0.minX)),\(Int($0.minY)) \(Int($0.width))x\(Int($0.height))" } ?? ""
    print(String(repeating: " ", count: depth) + text(element, kAXRoleAttribute), text(element, kAXSubroleAttribute), "|", what.prefix(260), "|", at, own.isEmpty ? "" : "| does \(own)")
    return false
  }
case "wait":
  let began = Date()
  guard first(Double(words[2])!, { said($0).contains(words[1]) }) != nil else { print("nothing says '\(words[1])'"); exit(1) }
  print("it says '\(words[1])' after \(String(format: "%.1f", Date().timeIntervalSince(began))) s")
case "gone":
  let end = Date().addingTimeInterval(Double(words[2])!)
  while first(0, { said($0).contains(words[1]) }) != nil, Date() < end { usleep(200_000) }
  print(first(0, { said($0).contains(words[1]) }) == nil ? "'\(words[1])' is gone" : "'\(words[1])' is still there")
case "do":
  // One of its own buttons, without the mouse.
  guard let found = first(6, { actions($0).contains { short($0) == words[1] } || (text($0, kAXRoleAttribute) == kAXButtonRole && said($0) == words[1]) }) else {
    print("nothing offers '\(words[1])'"); exit(1)
  }
  let action = actions(found).first { short($0) == words[1] } ?? kAXPressAction
  print("did '\(words[1])': \(AXUIElementPerformAction(found, action as CFString).rawValue)")
case "over":
  // Rests the mouse on what says this, for its buttons to come up.
  guard let at = first(4, { said($0).contains(words[1]) }).flatMap(frame) else { print("nothing says '\(words[1])'"); exit(1) }
  move(CGPoint(x: at.midX - 20, y: at.midY)); move(CGPoint(x: at.midX, y: at.midY + 2)); usleep(900_000)
  print("over \(Int(at.minX)),\(Int(at.minY)) \(Int(at.width))x\(Int(at.height))")
case "click":
  guard let at = first(4, { said($0).contains(words[1]) }).flatMap(frame) else { print("nothing says '\(words[1])'"); exit(1) }
  click(CGPoint(x: at.midX, y: at.midY)); print("clicked at \(Int(at.midX)),\(Int(at.midY))")
default:
  print("list | wait <text> <seconds> | gone <text> <seconds> | over <text> | click <text> | do <button>"); exit(2)
}
