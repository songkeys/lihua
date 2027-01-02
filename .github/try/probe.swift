// How macOS shows one letter in several ways, one after another: what is asked of it on the command line, `<name>` each.
import AppKit
import Intents
import UserNotifications

func log(_ words: String) { FileHandle.standardError.write(("probe: " + words + "\n").data(using: .utf8)!) }

let face: Data = {
  let size = NSSize(width: 256, height: 256)
  let image = NSImage(size: size, flipped: false) { all in
    NSColor.systemTeal.setFill(); all.fill()
    ("ML" as NSString).draw(at: NSPoint(x: 52, y: 70), withAttributes: [.font: NSFont.boldSystemFont(ofSize: 96), .foregroundColor: NSColor.white])
    return true
  }
  return NSBitmapImageRep(data: image.tiffRepresentation!)!.representation(using: .png, properties: [:])!
}()
let (title, subject, text) = ("Mei Lin", "Tea on the pier", "Shall we go up at three? I bring the tea, you bring the cake, as last time.")

func person(_ name: String, _ address: String, me: Bool, _ image: INImage?) -> INPerson {
  INPerson(personHandle: INPersonHandle(value: address, type: .emailAddress), nameComponents: nil, displayName: name, image: image,
           contactIdentifier: nil, customIdentifier: nil, isMe: me, suggestionType: .none)
}

func content(_ way: String) -> UNNotificationContent {
  let content = UNMutableNotificationContent()
  content.title = title; content.subtitle = subject; content.body = text; content.sound = .default
  content.categoryIdentifier = "letter"
  if way == "plain" { return content }
  if way == "picture" {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".png")
    try! face.write(to: file)
    content.attachments = [try! UNNotificationAttachment(identifier: "face", url: file, options: nil)]
    return content
  }
  let avatar = INImage(imageData: face)
  let sender = person(title, "mei@example.test", me: false, avatar)
  let group = way.hasPrefix("group") || way == "count" ? INSpeakableString(spokenPhrase: subject) : nil
  let intent = INSendMessageIntent(
    recipients: way.hasPrefix("group") ? [person("Me", "anna@example.test", me: true, nil), sender] : nil,
    outgoingMessageType: .outgoingMessageText, content: text, speakableGroupName: group,
    conversationIdentifier: "thr_\(way)", serviceName: nil, sender: sender, attachments: nil)
  if way == "count" {
    let more = INSendMessageIntentDonationMetadata(); more.recipientCount = 2; intent.donationMetadata = more
  }
  if way == "donated" || way == "group-donated" {
    let interaction = INInteraction(intent: intent, response: nil); interaction.direction = .incoming
    let done = DispatchSemaphore(value: 0)
    interaction.donate { error in log("donated: \(error.map { "\($0)" } ?? "fine")"); done.signal() }
    _ = done.wait(timeout: .now() + 5)
  }
  do {
    let made = try content.updating(from: intent)
    log("\(way): title '\(made.title)', subtitle '\(made.subtitle)', body '\(made.body.prefix(20))…', class \(type(of: made))")
    guard way.hasSuffix("again") else { return made }
    let again = made.mutableCopy() as! UNMutableNotificationContent; again.subtitle = subject
    log("again: subtitle '\(again.subtitle)'")
    return again
  } catch {
    log("\(way): refused: \(error)")
    return content
  }
}

final class Delegate: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
  func applicationDidFinishLaunching(_ notification: Notification) {
    let center = UNUserNotificationCenter.current()
    center.delegate = self
    center.setNotificationCategories([UNNotificationCategory(
      identifier: "letter", actions: [UNNotificationAction(identifier: "reply", title: "Reply", options: [.foreground]), UNNotificationAction(identifier: "done", title: "Done")],
      intentIdentifiers: [], options: [])])
    NSApp.activate(ignoringOtherApps: true)
    center.requestAuthorization(options: [.alert, .sound, .badge]) { given, error in
      log("leave: \(given) \(error.map { "\($0)" } ?? "")")
      let ways = Array(CommandLine.arguments.dropFirst())
      DispatchQueue.global().async {
        for way in ways {
          center.removeAllDeliveredNotifications(); sleep(2)
          center.add(UNNotificationRequest(identifier: way, content: content(way), trigger: nil)) { error in
            log("\(way): \(error.map { "\($0)" } ?? "added")")
          }
          sleep(2)
          let shot = Process(); shot.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
          shot.arguments = ["-x", ProcessInfo.processInfo.environment["OUT"]! + "/" + way + ".png"]
          try? shot.run(); shot.waitUntilExit()
          sleep(1)
        }
        DispatchQueue.main.async { NSApp.terminate(nil) }
      }
    }
  }
  func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                              withCompletionHandler done: @escaping (UNNotificationPresentationOptions) -> Void) { done([.banner, .list, .sound]) }
}
let delegate = Delegate()
NSApplication.shared.delegate = delegate
NSApplication.shared.setActivationPolicy(.regular)
NSApplication.shared.run()
