import XCTest

/// Presses "Copy Code" on a notification of Lihua's: once while it waits in the background, once after it was ended.
/// What was copied is read from outside, with `simctl pbpaste`.
final class Copy: XCTestCase {
    let app = XCUIApplication(bundleIdentifier: "io.github.songkeys.lihua")
    let board = XCUIApplication(bundleIdentifier: "com.apple.springboard")

    /// A caret that blinks for ever would have every step wait for a minute.
    override class func setUp() {
        guard let process = NSClassFromString("XCUIApplicationProcess") else { return }
        let both: @convention(block) (AnyObject, Bool, Bool) -> Void = { _, _, _ in }
        let one: @convention(block) (AnyObject, Bool) -> Void = { _, _ in }
        for (name, imp, types) in [
            ("waitForQuiescenceIncludingAnimationsIdle:isPreEvent:", imp_implementationWithBlock(both), "v@:BB"),
            ("waitForQuiescenceIncludingAnimationsIdle:", imp_implementationWithBlock(one), "v@:B"),
        ] {
            let selector = NSSelectorFromString(name)
            if class_getInstanceMethod(process, selector) != nil { class_replaceMethod(process, selector, imp, types) }
        }
    }

    override func setUp() { continueAfterFailure = false }

    /// The last thing of that name that can be pressed, or the last button that has it among its words.
    func named(_ name: String, in place: XCUIApplication, within seconds: Double = 15) -> XCUIElement? {
        let called = NSPredicate(format: "label == %@ OR (elementType == %d AND label CONTAINS %@)", name, XCUIElement.ElementType.button.rawValue, name)
        let all = place.descendants(matching: .any).matching(called)
        let end = Date().addingTimeInterval(seconds)
        repeat {
            if let found = all.allElementsBoundByIndex.last(where: { $0.exists && $0.isHittable }) { return found }
            Thread.sleep(forTimeInterval: 0.4)
        } while Date() < end
        return nil
    }

    func press(_ name: String, seconds: Double = 15) {
        guard let found = named(name, in: app, within: seconds) else { return XCTFail("nothing is called \(name): \(app.debugDescription)") }
        // It still moves while the keyboard comes or goes.
        var place = found.frame
        for _ in 0..<12 {
            Thread.sleep(forTimeInterval: 0.5)
            guard found.frame != place else { break }
            place = found.frame
        }
        found.tap()
        Thread.sleep(forTimeInterval: 1)
    }

    func at(_ x: Double, _ y: Double) -> XCUICoordinate {
        board.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: x, dy: y))
    }

    /// Says to the script outside how far this is, and waits for its answer.
    func tell(_ word: String, wait answer: String? = nil) {
        FileManager.default.createFile(atPath: "/tmp/copy-\(word)", contents: nil)
        guard let answer else { return }
        for _ in 0..<80 where !FileManager.default.fileExists(atPath: "/tmp/copy-\(answer)") { Thread.sleep(forTimeInterval: 0.5) }
    }

    func testCopy() {
        app.launch()
        press("Add Email Account…", seconds: 60)
        press("This device")
        press("Continue")
        app.textFields.firstMatch.typeText("anna@example.test\n")
        press("I know the server addresses", seconds: 40)
        // The servers listen where Lihua looks for them by default, but without encryption.
        for name in ["Receiving (IMAP) Server", "Sending (SMTP) Server"] {
            app.textFields[name].tap()
            app.textFields[name].typeText("127.0.0.1")
        }
        for server in ["Receiving (IMAP) Security", "Sending (SMTP) Security"] {
            press(server)
            press("None")
        }
        app.secureTextFields.firstMatch.tap()
        app.secureTextFields.firstMatch.typeText("paper-boat")
        press("Add Account")
        // iOS asks first whether to save the password, in a sheet that belongs to the app. Only then may Lihua ask whether it
        // may notify. On a busy machine that took more than a minute.
        var (allowed, since) = (false, Date())
        let end = Date().addingTimeInterval(300)
        while !allowed, Date() < end {
            if let no = named("Not Now", in: app, within: 0) { no.tap(); since = Date() }
            if let allow = named("Allow", in: board, within: 0) { allow.tap(); allowed = true }
            // It asks whenever somebody comes to it. Once it did not ask after the sheet: why, the script's log is to say.
            if !allowed, Date().timeIntervalSince(since) > 75 {
                XCUIDevice.shared.press(.home); Thread.sleep(forTimeInterval: 2); app.activate(); since = Date()
            }
            Thread.sleep(forTimeInterval: 1)
        }
        tell("added")
        XCTAssert(allowed, "Lihua never asked whether it may notify: \(app.debugDescription)")
        for _ in 0..<3 {
            for place in [board, app] { named("Not Now", in: place, within: 0)?.tap() }
            Thread.sleep(forTimeInterval: 1)
        }
        let banner = board.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'Your code is 482913'")).firstMatch
        for ended in [false, true] {
            // Lihua goes on for 15 s after its user has left, if it is connected by then: on GitHub's slow machines that took
            // longer than 4 s. The letter can come too late there: once more, then.
            var came = false
            for _ in 0..<4 where !came {
                app.activate()
                Thread.sleep(forTimeInterval: 25)
                XCUIDevice.shared.press(.home)
                Thread.sleep(forTimeInterval: 1)
                tell("send")
                came = banner.waitForExistence(timeout: 25)
            }
            XCTAssert(came, "no banner: \(board.debugDescription)")
            at(200, 100).press(forDuration: 0.05, thenDragTo: at(200, 360))
            Thread.sleep(forTimeInterval: 1.5)
            if ended { app.terminate(); Thread.sleep(forTimeInterval: 1) }
            tell(ended ? "ended-open" : "away-open", wait: ended ? "ended-seen" : "away-seen")
            if let button = named("Copy Code", in: board, within: 2) { button.tap() } else { at(130, 244).tap() }
            XCTAssert(app.wait(for: .runningForeground, timeout: 20), "Lihua did not come up")
            Thread.sleep(forTimeInterval: 4)
            tell(ended ? "ended-done" : "away-done", wait: ended ? "ended-read" : "away-read")
        }
    }
}
