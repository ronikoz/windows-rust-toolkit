import AppKit
import Darwin

final class Terminal: NSTextView {
    var transmit: ((String) -> Void)?
    var focusChanged: (() -> Void)?

    override func becomeFirstResponder() -> Bool {
        let ok = super.becomeFirstResponder()
        focusChanged?()
        return ok
    }

    override func resignFirstResponder() -> Bool {
        let ok = super.resignFirstResponder()
        focusChanged?()
        return ok
    }

    override func keyDown(with event: NSEvent) {
        if event.modifierFlags.contains(.command) {
            super.keyDown(with: event)
            return
        }
        let keys: [UInt16: String] = [
            123: "\u{1b}[D", 124: "\u{1b}[C", 125: "\u{1b}[B", 126: "\u{1b}[A",
            115: "\u{1b}[H", 119: "\u{1b}[F", 117: "\u{1b}[3~",
            116: "\u{1b}[5~", 121: "\u{1b}[6~", 51: "\u{7f}", 36: "\r", 76: "\r"
        ]
        if let text = keys[event.keyCode] ?? event.characters, !text.isEmpty {
            transmit?(text)
        }
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if event.modifierFlags.intersection(.deviceIndependentFlagsMask) == .command,
           event.charactersIgnoringModifiers == "v",
           window?.firstResponder === self,
           let value = NSPasteboard.general.string(forType: .string) {
            guard value.utf8.count <= 8192, !value.contains(where: { $0.isNewline }),
                  !value.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) })
            else { NSSound.beep(); return true }
            transmit?(value)
            return true
        }
        return super.performKeyEquivalent(with: event)
    }
}

final class Pane: NSView {
    let terminal = Terminal(frame: .zero)
    let viewport = NSScrollView()
    let destination = NSTextField(labelWithString: "")
    let title = NSTextField(labelWithString: "")
    let status = NSTextField(labelWithString: "")
    let action = NSButton(title: "Connect", target: nil, action: nil)
    let host = NSTextField(), port = NSTextField(), user = NSTextField()
    let password = NSSecureTextField()
    let fingerprint = NSTextField()
    let accent: NSColor
    private let writer = DispatchQueue(label: "ssh.stdin")
    private var process: Process?
    private var input: FileHandle?
    private(set) var live = false
    private(set) var closing = false
    private(set) var cleanExit = false
    var observe: ((String) -> Void)?
    var fields: [NSTextField] { [host, port, user, password, fingerprint] }

    init(_ name: String, _ color: NSColor) {
        accent = color
        super.init(frame: .zero)
        wantsLayer = true
        layer?.cornerRadius = 14
        layer?.backgroundColor = NSColor(white: 0.125, alpha: 1).cgColor
        title.stringValue = name
        title.font = .systemFont(ofSize: 15, weight: .semibold)
        status.font = .systemFont(ofSize: 12, weight: .medium)
        status.alignment = .right
        action.bezelStyle = .rounded
        action.target = self
        action.action = #selector(toggle)
        for view in [title, status, action, viewport, destination] as [NSView] { addSubview(view) }
        for (field, label) in zip(fields, ["Host", "Port", "Username", "Password", "Verified SHA256:… host key fingerprint"]) {
            field.placeholderString = label
            field.setAccessibilityLabel("\(name) \(label)")
            field.bezelStyle = .roundedBezel
            field.usesSingleLineMode = true
            addSubview(field)
        }
        port.stringValue = "22"
        fingerprint.toolTip = "Verify the complete SHA256 fingerprint independently before connecting."
        destination.font = .monospacedSystemFont(ofSize: 13, weight: .medium)
        destination.textColor = .secondaryLabelColor
        destination.lineBreakMode = .byTruncatingMiddle
        viewport.hasHorizontalScroller = true
        viewport.hasVerticalScroller = true
        viewport.autohidesScrollers = true
        viewport.wantsLayer = true
        viewport.layer?.cornerRadius = 9
        viewport.documentView = terminal
        terminal.isVerticallyResizable = false
        terminal.isHorizontallyResizable = false
        terminal.textContainer?.widthTracksTextView = false
        terminal.isEditable = false
        terminal.isSelectable = true
        terminal.isRichText = false
        terminal.backgroundColor = NSColor(red: 0.045, green: 0.057, blue: 0.08, alpha: 1)
        terminal.textColor = NSColor(white: 0.92, alpha: 1)
        terminal.textContainerInset = NSSize(width: 12, height: 15)
        terminal.textContainer?.lineFragmentPadding = 0
        terminal.wantsLayer = true
        terminal.layer?.cornerRadius = 8
        terminal.setAccessibilityLabel("\(name) SSH terminal")
        terminal.transmit = { [weak self] text in
            guard let self = self, self.live else { return }
            self.send(["input": text])
        }
        terminal.focusChanged = { [weak self] in
            DispatchQueue.main.async { self?.highlight() }
        }
        update("Ready")
    }

    required init?(coder: NSCoder) { fatalError() }
    override var isFlipped: Bool { true }

    func highlight() {
        layer?.borderColor = accent.cgColor
        layer?.borderWidth = window?.firstResponder === terminal ? 2 : 0
    }

    override func layout() {
        super.layout()
        let w = bounds.width - 32
        title.frame = NSRect(x: 16, y: 17, width: 110, height: 22)
        status.frame = NSRect(x: 128, y: 19, width: w - 230, height: 20)
        action.frame = NSRect(x: w - 96, y: 10, width: 116, height: 32)
        host.frame = NSRect(x: 16, y: 53, width: w - 84, height: 24)
        port.frame = NSRect(x: w - 60, y: 53, width: 76, height: 24)
        user.frame = NSRect(x: 16, y: 85, width: w / 2 - 4, height: 24)
        password.frame = NSRect(x: 20 + w / 2, y: 85, width: w / 2 - 4, height: 24)
        fingerprint.frame = NSRect(x: 16, y: 117, width: w, height: 24)
        destination.frame = NSRect(x: 18, y: 51, width: w - 4, height: 22)
        let top: CGFloat = live ? 88 : 155
        viewport.frame = NSRect(x: 16, y: top, width: w, height: bounds.height - top - 16)
        let size = max(13, min(18, (w - 26) / 49, (viewport.bounds.height - 34) / 33))
        let area = NSSize(width: max(w, 50 * size + 26), height: max(viewport.bounds.height, 34 * size + 34))
        terminal.frame = NSRect(origin: .zero, size: area)
        terminal.textContainer?.containerSize = area
        let font = NSFont.monospacedSystemFont(ofSize: floor(size), weight: .regular)
        if terminal.font != font { terminal.font = font }
    }

    private func update(_ message: String) {
        status.stringValue = message
        status.textColor = live ? accent : .secondaryLabelColor
        action.title = process == nil ? "Connect" : "Disconnect"
        action.isEnabled = !closing
        for field in fields { field.isEnabled = process == nil; field.isHidden = live }
        destination.isHidden = !live
        destination.stringValue = host.stringValue == "Loopback" && CommandLine.arguments.contains("--self-test") ? "fixture @ localhost   /   Echo server" : "\(user.stringValue)@\(host.stringValue) : \(port.stringValue)"
        destination.toolTip = destination.stringValue
        needsLayout = true
    }

    @objc func toggle() {
        if process != nil { disconnect(); return }
        guard !host.stringValue.isEmpty, !user.stringValue.isEmpty, !password.stringValue.isEmpty,
              let number = Int(port.stringValue), (1...65535).contains(number),
              fingerprint.stringValue.hasPrefix("SHA256:"), fingerprint.stringValue.count > 7
        else { update("Check host, port, user and key"); return }
        let config: [String: Any] = ["host": host.stringValue, "port": number,
            "user": user.stringValue, "password": password.stringValue, "fingerprint": fingerprint.stringValue]
        password.stringValue = ""
        start(config)
    }

    func start(_ config: [String: Any]? = nil) {
        guard process == nil, let executable = Bundle.main.executableURL else { return }
        let child = Process(), incoming = Pipe(), outgoing = Pipe()
        child.executableURL = executable.deletingLastPathComponent().appendingPathComponent("remote-ssh")
        child.arguments = config == nil ? ["--loopback"] : []
        child.standardInput = incoming
        child.standardOutput = outgoing
        child.standardError = FileHandle.nullDevice
        do { try child.run() } catch { update("Cannot launch remote-ssh"); return }
        process = child
        input = incoming.fileHandleForWriting
        cleanExit = false
        terminal.string = ""
        update("Connecting…")
        if let config = config { send(config) }
        let reader = outgoing.fileHandleForReading
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            var buffer = Data()
            while true {
                let chunk = reader.availableData
                if chunk.isEmpty { break }
                buffer.append(chunk)
                while let end = buffer.firstIndex(of: 10) {
                    let line = Data(buffer[..<end])
                    buffer.removeSubrange(...end)
                    DispatchQueue.main.sync { self?.receive(line) }
                }
                if buffer.count > 262144 { child.terminate(); break }
            }
            child.waitUntilExit()
            DispatchQueue.main.async {
                guard let pane = self, pane.process === child else { return }
                pane.cleanExit = child.terminationStatus == 0 && pane.closing
                pane.live = false
                pane.closing = false
                pane.input = nil
                pane.process = nil
                pane.update(pane.cleanExit ? "Closed" : "Session ended unexpectedly")
            }
        }
    }

    private func send(_ object: [String: Any]) {
        guard let handle = input, var data = try? JSONSerialization.data(withJSONObject: object) else { return }
        data.append(10)
        let record = data
        writer.async { [weak self] in
            do { try handle.write(contentsOf: record) }
            catch {
                DispatchQueue.main.async {
                    if self?.input === handle { self?.disconnect() }
                }
            }
        }
    }

    private func receive(_ data: Data) {
        guard let json = try? JSONSerialization.jsonObject(with: data) as? [String: String] else {
            disconnect()
            return
        }
        if let screen = json["screen"] {
            terminal.string = screen
            observe?(screen)
        } else if json["status"] == "live", !closing {
            live = true
            update("●  Live")
            terminal.scrollToBeginningOfDocument(nil)
            // A background login must never steal keyboard focus.
        } else if json["status"] == "closed" {
            disconnect()
        }
    }

    func disconnect() {
        guard let child = process, !closing else { return }
        closing = true
        live = false
        update("Closing…")
        if let handle = input { writer.async { try? handle.close() } }
        input = nil
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
            if child.isRunning { child.terminate() }
        }
    }
}

final class Controller: NSObject, NSApplicationDelegate {
    let left = Pane("SSH  /  01", .systemTeal)
    let right = Pane("SSH  /  02", .systemBlue)
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1340, height: 660),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable],
                          backing: .buffered, defer: false)
    var stage = 0
    var deadline = Date()
    var leaked = false

    func applicationDidFinishLaunching(_ notification: Notification) {
        window.title = "Remote Manager   ·   SSH   /   80 × 24   ·   Made by Ron Kozach"
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = NSColor(white: 0.085, alpha: 1)
        window.contentMinSize = NSSize(width: 1020, height: 550)
        window.isReleasedWhenClosed = false
        let root = window.contentView!
        for pane in [left, right] {
            pane.translatesAutoresizingMaskIntoConstraints = false
            root.addSubview(pane)
            NSLayoutConstraint.activate([
                pane.topAnchor.constraint(equalTo: root.topAnchor, constant: 14),
                pane.bottomAnchor.constraint(equalTo: root.bottomAnchor, constant: -14)
            ])
        }
        NSLayoutConstraint.activate([
            left.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 14),
            left.widthAnchor.constraint(equalTo: right.widthAnchor),
            right.leadingAnchor.constraint(equalTo: left.trailingAnchor, constant: 12),
            right.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -14)
        ])
        let menu = NSMenu()
        let appMenu = NSMenu()
        menu.addItem(withTitle: "Remote Manager", action: nil, keyEquivalent: "").submenu = appMenu
        appMenu.addItem(withTitle: "Quit Remote Manager", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let edit = NSMenu(title: "Edit")
        menu.addItem(withTitle: "Edit", action: nil, keyEquivalent: "").submenu = edit
        for (name, key) in [("Cut","x"), ("Copy","c"), ("Paste","v"), ("Select All","a")] {
            edit.addItem(withTitle: name, action: NSSelectorFromString(key == "a" ? "selectAll:" : name.lowercased() + ":"), keyEquivalent: key)
        }
        NSApp.mainMenu = menu
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        window.makeFirstResponder(left.host)
        guard CommandLine.arguments.contains("--self-test") else { return }
        DispatchQueue.global().asyncAfter(deadline: .now() + 25) {
            fputs("Self-test watchdog timeout\n", stderr)
            _exit(1)
        }
        left.observe = { [weak self] text in
            if text.contains("RIGHT73") || text.contains("ALIVE") { self?.leaked = true }
        }
        right.observe = { [weak self] text in
            if text.contains("LEFT42") { self?.leaked = true }
        }
        for pane in [left, right] {
            pane.host.stringValue = "Loopback"
            pane.start()
        }
        deadline = Date().addingTimeInterval(20)
        Timer.scheduledTimer(timeInterval: 0.05, target: self, selector: #selector(check(_:)), userInfo: nil, repeats: true)
    }

    func typeMarker(_ text: String, into pane: Pane) {
        guard window.makeFirstResponder(pane.terminal), window.firstResponder === pane.terminal else {
            fail("focus")
        }
        let codes: [Character: UInt16] = ["L":37,"E":14,"F":3,"T":17,"4":21,"2":19,"R":15,"I":34,"G":5,"H":4,"7":26,"3":20,"A":0,"V":9]
        for character in text {
            guard let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [],
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, characters: String(character), charactersIgnoringModifiers: String(character),
                isARepeat: false, keyCode: codes[character]!) else { fail("event") }
            window.sendEvent(event)
        }
    }

    @objc func check(_ timer: Timer) {
        if stage == 1 && (!left.live || !right.live) { fail("early disconnect") }
        if leaked { fail("cross-pane echo") }
        if Date() > deadline {
            print("Terminal lengths", left.terminal.string.count, right.terminal.string.count)
            fflush(stdout)
            fail("timeout")
        }
        switch stage {
        case 0:
            guard left.live && right.live else { return }
            if left.terminal.string.contains("LEFT42") || right.terminal.string.contains("RIGHT73") { fail("initial screen") }
            typeMarker("LEFT42", into: left)
            typeMarker("RIGHT73", into: right)
        case 1:
            guard left.live && right.live, left.terminal.string.contains("LEFT42"),
                  right.terminal.string.contains("RIGHT73") else { return }
            capture()
            left.action.performClick(nil)
        case 2:
            guard left.cleanExit && right.live else { return }
            if right.terminal.string.contains("ALIVE") { fail("prior echo") }
            typeMarker("ALIVE", into: right)
        case 3:
            guard right.live && right.terminal.string.contains("ALIVE") else { return }
            right.disconnect()
        default:
            guard right.cleanExit else { return }
            print("PASS: isolated echoes, left closed, right echoed ALIVE, split.png")
            exit(0)
        }
        stage += 1
    }

    func capture() {
        guard let view = window.contentView else { fail("content view") }
        view.layoutSubtreeIfNeeded()
        window.display()
        guard let bitmap: NSBitmapImageRep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { fail("bitmap") }
        view.cacheDisplay(in: view.bounds, to: bitmap)
        guard let png = bitmap.representation(using: .png, properties: [:]) else { fail("PNG") }
        do { try png.write(to: URL(fileURLWithPath: "split.png"), options: .atomic) }
        catch { fail("write split.png") }
    }

    func fail(_ reason: String) -> Never {
        fputs("Self-test failed at stage \(stage): \(reason)\n", stderr)
        exit(1)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationWillTerminate(_ notification: Notification) {
        left.disconnect()
        right.disconnect()
        if CommandLine.arguments.contains("--self-test") { fail("interrupted") }
    }
}

signal(SIGPIPE, SIG_IGN)
let application = NSApplication.shared
application.setActivationPolicy(.regular)
let controller = Controller()
application.delegate = controller
application.run()

