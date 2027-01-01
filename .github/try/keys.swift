// Types on a Mac on GitHub as a keyboard does, also through an input method, and tells what the field with the focus has.
import AppKit
import ApplicationServices
import Carbon

let letters: [Character: CGKeyCode] = [
  "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13, "e": 14, "r": 15,
  "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "5": 23, "6": 22, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38,
  "k": 40, "n": 45, "m": 46, ",": 43, ".": 47, "@": 19, " ": 49,
]
let named: [String: CGKeyCode] = ["return": 36, "tab": 48, "space": 49, "delete": 51, "escape": 53, "left": 123, "right": 124, "down": 125, "up": 126]
let source = CGEventSource(stateID: .hidSystemState)

func press(_ code: CGKeyCode, _ flags: CGEventFlags = []) {
  for down in [true, false] {
    let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)!
    event.flags = flags
    event.post(tap: .cghidEventTap)
    usleep(down ? 40_000 : 110_000)
  }
}

func sources(_ all: Bool) -> [TISInputSource] { TISCreateInputSourceList(nil, all).takeRetainedValue() as! [TISInputSource] }
func id(_ one: TISInputSource) -> String {
  Unmanaged<CFString>.fromOpaque(TISGetInputSourceProperty(one, kTISPropertyInputSourceID)).takeUnretainedValue() as String
}

let words = Array(CommandLine.arguments.dropFirst())
switch words.first {
case "source":
  for wanted in words.dropFirst() {
    guard let one = sources(true).first(where: { id($0) == wanted }) else { print("there is no \(wanted)"); continue }
    print("\(wanted): enabled \(TISEnableInputSource(one)), selected \(TISSelectInputSource(one))")
    usleep(500_000)
  }
  print("now: \(id(TISCopyCurrentKeyboardInputSource().takeRetainedValue()))")
case "type":
  for letter in words[1] { press(letters[letter]!, letter == "@" ? .maskShift : []) }
case "key":
  var flags: CGEventFlags = []
  if words.contains("cmd") { flags.insert(.maskCommand) }
  if words.contains("shift") { flags.insert(.maskShift) }
  press(named[words[1]] ?? letters[Character(words[1])]!, flags)
case "click":
  let point = CGPoint(x: Double(words[1])!, y: Double(words[2])!)
  for type in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
    CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: point, mouseButton: .left)!.post(tap: .cghidEventTap)
    usleep(150_000)
  }
case "field":
  var focused: AnyObject?, value: AnyObject?, role: AnyObject?
  AXUIElementCopyAttributeValue(AXUIElementCreateSystemWide(), kAXFocusedUIElementAttribute as CFString, &focused)
  guard let focused else { print("\(words.dropFirst().joined(separator: " ")): nothing has the focus"); break }
  AXUIElementCopyAttributeValue(focused as! AXUIElement, kAXValueAttribute as CFString, &value)
  AXUIElementCopyAttributeValue(focused as! AXUIElement, kAXRoleAttribute as CFString, &role)
  let text = (value as? String ?? "(no text)").unicodeScalars.map { $0.value > 126 && $0.value < 0x2E80 || $0.value < 32 ? "\\u{\(String($0.value, radix: 16))}" : String($0) }.joined()
  print("\(words.dropFirst().joined(separator: " ")): [\(text)] in \(role as? String ?? "?")")
default:
  print("source <id…> | type <letters> | key <name> [cmd] [shift] | click <x> <y> | field <when>"); exit(2)
}
