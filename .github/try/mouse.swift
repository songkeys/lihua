// Works the screen of a Mac on GitHub (the newer of two, see ../try/mouse.swift): finds things by the names VoiceOver reads, presses and drags them.
import AppKit
import ApplicationServices

func get(_ element: AXUIElement, _ attribute: String) -> AnyObject? {
  var value: AnyObject?
  return AXUIElementCopyAttributeValue(element, attribute as CFString, &value) == .success ? value : nil
}

func name(_ element: AXUIElement) -> String {
  for attribute in [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute] {
    if let text = get(element, attribute) as? String, !text.isEmpty { return text }
  }
  return ""
}

func role(_ element: AXUIElement) -> String { get(element, kAXRoleAttribute) as? String ?? "" }

func centre(_ element: AXUIElement) -> CGPoint? {
  var point = CGPoint.zero, size = CGSize.zero
  guard let position = get(element, kAXPositionAttribute), let extent = get(element, kAXSizeAttribute) else { return nil }
  AXValueGetValue(position as! AXValue, .cgPoint, &point)
  AXValueGetValue(extent as! AXValue, .cgSize, &size)
  return CGPoint(x: point.x + size.width / 2, y: point.y + size.height / 2)
}

@discardableResult
func walk(_ element: AXUIElement, _ depth: Int = 0, _ visit: (AXUIElement, Int) -> Bool) -> Bool {
  if visit(element, depth) { return true }
  guard depth < 40 else { return false }
  return (get(element, kAXChildrenAttribute) as? [AXUIElement] ?? []).contains { walk($0, depth + 1, visit) }
}

func app(_ called: String) -> AXUIElement? {
  NSWorkspace.shared.runningApplications
    .first { $0.bundleIdentifier == called || $0.localizedName == called || $0.executableURL?.lastPathComponent == called }
    .map { AXUIElementCreateApplication($0.processIdentifier) }
}

func find(_ called: String, _ wanted: String, roles: [String], seconds: Double) -> AXUIElement? {
  let end = Date().addingTimeInterval(seconds)
  repeat {
    var found: AXUIElement?
    if let app = app(called) {
      walk(app) { element, _ in
        if roles.contains(role(element)), name(element) == wanted { found = element }
        return found != nil
      }
    }
    if let found { return found }
    RunLoop.current.run(until: Date().addingTimeInterval(0.5))
  } while Date() < end
  return nil
}

func post(_ type: CGEventType, _ point: CGPoint, after: useconds_t) {
  CGEvent(mouseEventSource: CGEventSource(stateID: .hidSystemState), mouseType: type, mouseCursorPosition: point, mouseButton: .left)!
    .post(tap: .cghidEventTap)
  usleep(after)
}

let words = Array(CommandLine.arguments.dropFirst())
switch words.first {
case "names":
  guard let app = app(words[1]) else { print("\(words[1]) does not run"); exit(1) }
  walk(app) { element, depth in
    if !name(element).isEmpty, role(element) != "AXMenuItem", role(element) != "AXMenu" {
      print(String(repeating: " ", count: depth) + role(element), "|", name(element).prefix(160))
    }
    return false
  }
case "windows":
  // Asks the window server alone, so an app that hangs cannot keep it waiting.
  let all = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
  for window in all where window[kCGWindowOwnerName as String] as? String == words[1] {
    let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
    print("window layer \(window[kCGWindowLayer as String] ?? 0) shown \(window[kCGWindowIsOnscreen as String] ?? false) at \(Int(bounds["X"] ?? 0)),\(Int(bounds["Y"] ?? 0)) \(Int(bounds["Width"] ?? 0))x\(Int(bounds["Height"] ?? 0))")
  }
case "order":
  // What lies on the screen from the front to the back, and which window of the app has the keyboard.
  let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
  let seen = all.compactMap { window -> String? in
    let owner = window[kCGWindowOwnerName as String] as? String ?? "", layer = window[kCGWindowLayer as String] as? Int ?? 0
    guard !["Dock", "Window Server", "Control Center", "Spotlight", "SystemUIServer"].contains(owner), layer == 0 || owner == words[1] else { return nil }
    let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
    return "\(owner)\(layer == 0 ? "" : "(\(layer))") \(Int(bounds["X"] ?? 0)),\(Int(bounds["Y"] ?? 0)) \(Int(bounds["Width"] ?? 0))x\(Int(bounds["Height"] ?? 0))"
  }
  let focused = app(words[1]).flatMap { get($0, kAXFocusedWindowAttribute) }.map { name($0 as! AXUIElement) }
  print("in front \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "nobody"), its keyboard '\(focused ?? "none")':", seen.joined(separator: " | "))
case "close":
  guard let app = app(words[1]), let window = (get(app, kAXWindowsAttribute) as? [AXUIElement])?.first(where: { name($0).hasPrefix(words[2]) }),
    let button = get(window, kAXCloseButtonAttribute) else { print("no window '\(words[2])'"); exit(1) }
  print("closed '\(words[2])': \(AXUIElementPerformAction(button as! AXUIElement, kAXPressAction as CFString).rawValue)")
case "click":
  // Like "windows" it asks no app anything: it waits for a window of the size of a question and presses the mouse there.
  let end = Date().addingTimeInterval(Double(words[4])!)
  repeat {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    for window in all where window[kCGWindowOwnerName as String] as? String == words[1] {
      let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
      guard bounds["Height"] ?? 0 > 100 else { continue }
      usleep(2_000_000)
      let point = CGPoint(x: bounds["X"]! + Double(words[2])!, y: bounds["Y"]! + Double(words[3])!)
      post(.mouseMoved, point, after: 300_000)
      post(.leftMouseDown, point, after: 120_000)
      post(.leftMouseUp, point, after: 100_000)
      print("clicked at \(point) in a window of \(Int(bounds["Width"]!))x\(Int(bounds["Height"]!))"); exit(0)
    }
    usleep(500_000)
  } while Date() < end
  print("\(words[1]) shows no window"); exit(1)
case "front":
  print(NSWorkspace.shared.frontmostApplication?.localizedName ?? "nobody")
case "at":
  let at = CGPoint(x: Double(words[1])!, y: Double(words[2])!)
  post(.mouseMoved, at, after: 300_000)
  post(.leftMouseDown, at, after: 120_000)
  post(.leftMouseUp, at, after: 100_000)
case "move":
  post(.mouseMoved, CGPoint(x: Double(words[1])!, y: Double(words[2])!), after: 300_000)
case "where", "do", "touch":
  // Anything by how its name begins: where it is, pressed as VoiceOver does, or with the mouse.
  let end = Date().addingTimeInterval(Double(words.count > 3 ? words[3] : "10")!)
  var found: AXUIElement?
  repeat {
    if let app = app(words[1]) {
      walk(app) { element, _ in
        if role(element) != "AXStaticText", role(element) != "AXWindow", role(element) != "AXMenuItem", name(element).hasPrefix(words[2]) { found = element }
        return found != nil
      }
    }
    if found != nil { break }
    RunLoop.current.run(until: Date().addingTimeInterval(0.2))
  } while Date() < end
  guard let found, let at = centre(found) else { print("\(words[1]) has nothing called '\(words[2])'"); exit(1) }
  if words[0] == "do" {
    print("did '\(name(found))': \(AXUIElementPerformAction(found, kAXPressAction as CFString).rawValue)")
  } else {
    if words[0] == "touch" {
      post(.mouseMoved, at, after: 300_000)
      post(.leftMouseDown, at, after: 120_000)
      post(.leftMouseUp, at, after: 100_000)
    }
    print("\(words[0]) \(role(found)) '\(name(found))' at \(Int(at.x)),\(Int(at.y))")
  }
case "text":
  // What stands in the first field of an app, and where its caret is.
  var said = "no field"
  if let app = app(words[1]) {
    walk(app) { element, _ in
      guard role(element) == "AXTextArea" else { return false }
      var range = CFRange()
      if let at = get(element, kAXSelectedTextRangeAttribute) { AXValueGetValue(at as! AXValue, .cfRange, &range) }
      said = "'\((get(element, kAXValueAttribute) as? String ?? "").suffix(60))' caret \(range.location)"
      return true
    }
  }
  print(said)
case "full":
  // The first window of an app on a space of its own, or back.
  guard let app = app(words[1]), let window = (get(app, kAXWindowsAttribute) as? [AXUIElement])?.first else { print("no window"); exit(1) }
  print("full screen: \(AXUIElementSetAttributeValue(window, "AXFullScreen" as CFString, (words[2] == "on") as CFBoolean).rawValue)")
case "press":
  guard let button = find(words[1], words[2], roles: ["AXButton"], seconds: Double(words.count > 3 ? words[3] : "20")!) else {
    print("\(words[1]) has no button '\(words[2])'"); exit(1)
  }
  let answer = AXUIElementPerformAction(button, kAXPressAction as CFString)
  print("pressed '\(words[2])': \(answer.rawValue)")
case "hit":
  // With the mouse, which may take the focus from where it is. "press" is what VoiceOver does, which leaves it there.
  guard let at = find(words[1], words[2], roles: ["AXButton"], seconds: 20).flatMap(centre) else {
    print("\(words[1]) has no button '\(words[2])'"); exit(1)
  }
  post(.mouseMoved, at, after: 300_000)
  post(.leftMouseDown, at, after: 120_000)
  post(.leftMouseUp, at, after: 100_000)
  print("hit '\(words[2])' at \(at)")
case "drag":
  guard let from = find(words[1], words[2], roles: ["AXImage"], seconds: 20).flatMap(centre),
    let to = find(words[1], words[3], roles: ["AXImage"], seconds: 20).flatMap(centre)
  else { print("they are not both in a window of \(words[1])"); exit(1) }
  post(.mouseMoved, from, after: 300_000)
  post(.leftMouseDown, from, after: 600_000)
  for step in 1...60 {
    let part = CGFloat(step) / 60
    post(.leftMouseDragged, CGPoint(x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part), after: 15_000)
  }
  usleep(900_000)
  post(.leftMouseUp, to, after: 100_000)
  print("dragged '\(words[2])' from \(from) to '\(words[3])' at \(to)")
default:
  print("names <app> | windows <app> | press <app> <button> [seconds] | hit <app> <button> | click <app> <right> <down> <seconds> | drag <app> <icon> <icon>"); exit(2)
}
