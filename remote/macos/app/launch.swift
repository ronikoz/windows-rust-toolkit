// Launch only the extracted app and close only that new instance.
import AppKit

let bundle = URL(fileURLWithPath: CommandLine.arguments[1]).standardizedFileURL
let configuration = NSWorkspace.OpenConfiguration()
configuration.createsNewApplicationInstance = true
configuration.activates = false
NSWorkspace.shared.openApplication(at: bundle, configuration: configuration) { app, error in
    guard let app = app, app.bundleURL?.resolvingSymlinksInPath().path == bundle.resolvingSymlinksInPath().path else {
        fatalError("Launch Services did not open the extracted bundle: " + String(describing: error))
    }
    DispatchQueue.main.async {
        print("Launch Services returned a new instance")
        let deadline = Date().addingTimeInterval(15)
        Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { timer in
            guard !app.isTerminated, Date() < deadline else { fatalError("No application window") }
            let windows = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String: Any]]
            if app.isFinishedLaunching && windows?.contains(where: {
                ($0[kCGWindowOwnerPID as String] as? Int32) == app.processIdentifier &&
                ($0[kCGWindowLayer as String] as? Int) == 0
            }) == true {
                timer.invalidate()
                guard app.terminate() else { fatalError("Could not close test instance") }
                print("PASS: Launch Services opened the unpacked app window")
                exit(0)
            }
        }
    }
}
RunLoop.main.run()
