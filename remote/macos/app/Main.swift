import AppKit
import Darwin

final class SessionWindow: NSWindow {
    var refreshFocus: (() -> Void)?

    override func makeFirstResponder(_ responder: NSResponder?) -> Bool {
        let accepted = super.makeFirstResponder(responder)
        refreshFocus?()
        return accepted
    }

    override func becomeKey() { super.becomeKey(); refreshFocus?() }
    override func resignKey() { super.resignKey(); refreshFocus?() }
}

final class Terminal: NSTextView {
    var transmit: ((String) -> Void)?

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

private struct SavedEndpoint: Codable, Equatable {
    let host: String
    let port: Int
    let user: String
    var label: String { "\(user)@\(host) · \(port)" }
}

private struct ConnectionBook: Codable {
    var folders: [String: [SavedEndpoint]] = ["General": []]

    static let directory: URL? = {
        let files = FileManager.default
        if CommandLine.arguments.contains("--self-test") {
            return files.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        }
        return files.urls(for: .applicationSupportDirectory, in: .userDomainMask)
            .first?.appendingPathComponent("Remote Manager")
    }()

    static func file() throws -> URL {
        guard let directory = directory else { throw CocoaError(.fileNoSuchFile) }
        return directory.appendingPathComponent("connections.json")
    }

    static func load() throws -> Self {
        do {
            let book = try JSONDecoder().decode(Self.self, from: Data(contentsOf: try file()))
            guard book.folders["General"] != nil else { throw CocoaError(.fileReadCorruptFile) }
            return book
        } catch CocoaError.fileReadNoSuchFile {
            return Self()
        }
    }

    func save() throws {
        let url = try Self.file()
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(),
            withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        try JSONEncoder().encode(self).write(to: url, options: .atomic)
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
    private let shortcut = NSTextField(labelWithString: "")
    private let heading = NSTextField(labelWithString: "Connect to a server")
    private let guidance = NSTextField(labelWithString: "Verify the SHA256 fingerprint independently.")
    private let feedback = NSTextField(labelWithString: "")
    private let labels = ["Host", "Port", "Username", "Password", "Host key fingerprint"].map {
        NSTextField(labelWithString: $0)
    }
    let accent: NSColor
    private let writer = DispatchQueue(label: "ssh.stdin")
    private var process: Process?
    private var input: FileHandle?
    private(set) var live = false
    private(set) var closing = false
    private(set) var cleanExit = false
    var observe: ((String) -> Void)?
    var fields: [NSTextField] { [host, port, user, password, fingerprint] }

    private let folder = NSPopUpButton(frame: .zero, pullsDown: false)
    private let saved = NSPopUpButton(frame: .zero, pullsDown: false)
    private let addFolder = NSButton(title: "+ Folder", target: nil, action: nil)
    private let save = NSButton(title: "Save", target: nil, action: nil)
    private var libraryControls: [NSControl] { [folder, addFolder, saved, save] }
    private var book = ConnectionBook()
    private var displayed: [SavedEndpoint] = []
    private var group: String { folder.titleOfSelectedItem ?? "General" }
    var libraryChanged: (() -> Void)?

    func reloadLibrary() {
        do {
            let current = group
            let index = saved.indexOfSelectedItem - 1
            let previous = displayed.indices.contains(index) ? displayed[index] : nil
            book = try ConnectionBook.load()
            folder.removeAllItems()
            folder.addItems(withTitles: book.folders.keys.sorted {
                $0.localizedStandardCompare($1) == .orderedAscending
            })
            folder.selectItem(withTitle: current)
            refreshEndpoints(selecting: current == group ? previous : nil)
        } catch {
            update("Library unavailable", issue: "Cannot read saved connections.")
        }
    }

    private func refreshEndpoints(selecting selection: SavedEndpoint? = nil) {
        // The other pane can insert an earlier row. Keep selection by value.
        displayed = (book.folders[group] ?? []).sorted {
            $0.label.localizedStandardCompare($1.label) == .orderedAscending
        }
        saved.removeAllItems()
        saved.addItem(withTitle: "New connection")
        for endpoint in displayed {
            saved.addItem(withTitle: endpoint.label)
            saved.lastItem?.toolTip = endpoint.label
        }
        folder.toolTip = group
        if let selection, let index = displayed.firstIndex(of: selection) {
            saved.selectItem(at: index + 1)
        } else {
            saved.selectItem(at: 0)
        }
        saved.toolTip = saved.titleOfSelectedItem
    }

    @objc private func switchGroup() {
        refreshEndpoints()
        selectEndpoint()
    }

    @objc private func selectEndpoint() {
        guard process == nil else { return }
        window?.makeFirstResponder(nil)
        password.stringValue = ""
        fingerprint.stringValue = ""
        let index = saved.indexOfSelectedItem - 1
        saved.toolTip = saved.titleOfSelectedItem
        let entries = displayed
        let entry = entries.indices.contains(index) ? entries[index] : nil
        host.stringValue = entry?.host ?? ""
        port.stringValue = String(entry?.port ?? 22)
        user.stringValue = entry?.user ?? ""
        update("Ready")
        window?.makeFirstResponder(entry == nil ? host : password)
    }

    @objc private func promptFolder() {
        let alert = NSAlert()
        alert.messageText = "New connection folder"
        let name = NSTextField(frame: NSRect(x: 0, y: 0, width: 280, height: 24))
        name.placeholderString = "Folder name"
        name.setAccessibilityLabel("Folder name")
        alert.accessoryView = name
        alert.addButton(withTitle: "Create")
        alert.addButton(withTitle: "Cancel")
        alert.window.initialFirstResponder = name
        if alert.runModal() == .alertFirstButtonReturn { createFolder(name.stringValue) }
    }

    private func createFolder(_ input: String) {
        let name = input.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, name.count <= 64, !name.contains(where: { $0.isNewline }) else {
            update("Check folder", issue: "Use a name of 1–64 characters."); return
        }
        do {
            var next = try ConnectionBook.load()
            guard !next.folders.keys.contains(where: { $0.caseInsensitiveCompare(name) == .orderedSame }) else {
                update("Check folder", issue: "Folder already exists."); return
            }
            next.folders[name] = []
            try next.save()
            reloadLibrary()
            folder.selectItem(withTitle: name)
            refreshEndpoints()
            password.stringValue = ""
            fingerprint.stringValue = ""
            update("Folder created")
            libraryChanged?()
        } catch { update("Save failed", issue: "Cannot create folder.") }
    }

    @objc private func saveEndpoint() {
        let address = host.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        let account = user.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !address.isEmpty, !address.contains("@"), !address.contains("/"),
              !account.isEmpty, let number = Int(port.stringValue), (1...65535).contains(number) else {
            update("Check login", issue: "Enter a host, valid port and username."); return
        }
        let entry = SavedEndpoint(host: address, port: number, user: account)
        do {
            var next = try ConnectionBook.load()
            guard var entries = next.folders[group] else { reloadLibrary(); return }
            if !entries.contains(entry) {
                entries.append(entry)
                next.folders[group] = entries
                try next.save()
                libraryChanged?()
            }
            book = next
            refreshEndpoints(selecting: entry)
            update("Saved locally")
        } catch { update("Save failed", issue: "Cannot save connection.") }
    }

    func testLibrary(with other: Pane) throws -> Bool {
        defer {
            if let url = ConnectionBook.directory { try? FileManager.default.removeItem(at: url) }
        }
        createFolder("Lab")
        guard group == "Lab", other.folder.itemTitles.contains("Lab") else { return false }
        host.stringValue = "example.invalid"
        port.stringValue = "2222"
        user.stringValue = "fixture"
        password.stringValue = "secret-marker"
        fingerprint.stringValue = "SHA256:test-marker"
        saveEndpoint()
        let disk = try ConnectionBook.load()
        let json = try String(contentsOf: ConnectionBook.file(), encoding: .utf8)
        guard disk.folders["General"] == [], disk.folders["Lab"] == [
            SavedEndpoint(host: "example.invalid", port: 2222, user: "fixture")
        ], !json.contains("marker") else { return false }
        other.reloadLibrary()
        other.folder.selectItem(withTitle: "Lab")
        other.switchGroup()
        guard other.saved.numberOfItems == 2 else { return false }
        other.password.stringValue = "old"
        other.fingerprint.stringValue = "old"
        other.saved.selectItem(at: 1)
        other.selectEndpoint()
        let ok = other.host.stringValue == "example.invalid" && other.port.stringValue == "2222"
            && other.user.stringValue == "fixture" && other.password.stringValue.isEmpty
            && other.fingerprint.stringValue.isEmpty && password.stringValue == "secret-marker"
            && process == nil && other.process == nil
        user.stringValue = "alpha"
        saveEndpoint()
        guard saved.indexOfSelectedItem == 1, other.saved.indexOfSelectedItem == 2,
              other.user.stringValue == "fixture", other.host.stringValue == "example.invalid"
        else { return false }
        saveEndpoint()
        guard saved.numberOfItems == 3, other.saved.indexOfSelectedItem == 2 else { return false }
        other.saved.selectItem(at: 1)
        other.selectEndpoint()
        guard other.user.stringValue == "alpha", other.saved.toolTip == other.saved.titleOfSelectedItem
        else { return false }
        other.saved.selectItem(at: 0)
        other.selectEndpoint()
        guard other.host.stringValue.isEmpty, other.user.stringValue.isEmpty,
              other.port.stringValue == "22" else { return false }
        for pane in [self, other] {
            pane.folder.selectItem(withTitle: "General")
            pane.switchGroup()
        }
        return ok && password.stringValue.isEmpty && fingerprint.stringValue.isEmpty
    }

    init(_ name: String, key: String, _ color: NSColor) {
        accent = color
        super.init(frame: .zero)
        wantsLayer = true
        layer?.cornerRadius = 11
        layer?.backgroundColor = NSColor(red: 0.11, green: 0.13, blue: 0.16, alpha: 1).cgColor
        title.stringValue = name
        title.font = .systemFont(ofSize: 15, weight: .semibold)
        status.font = .systemFont(ofSize: 12, weight: .medium)
        status.alignment = .right
        action.bezelStyle = .rounded
        action.target = self
        action.action = #selector(toggle)
        for view in [title, status, action, viewport, destination] as [NSView] { addSubview(view) }
        shortcut.stringValue = "⌘" + key
        shortcut.toolTip = "Focus this terminal or its login form"
        shortcut.font = .systemFont(ofSize: 12, weight: .medium)
        heading.font = .systemFont(ofSize: 20, weight: .semibold)
        guidance.font = .systemFont(ofSize: 12)
        guidance.textColor = .secondaryLabelColor
        feedback.font = .systemFont(ofSize: 13, weight: .medium)
        feedback.textColor = .systemOrange
        for item in labels + [heading, guidance, feedback, shortcut] { addSubview(item) }
        for (index, field) in fields.enumerated() {
            let caption = labels[index]
            let label = caption.stringValue
            caption.font = .systemFont(ofSize: 12, weight: .medium)
            caption.textColor = .secondaryLabelColor
            field.font = .systemFont(ofSize: 14)
            field.placeholderString = ["Hostname or IP address", "22", "Remote account", "Required", "SHA256:…"][index]
            field.setAccessibilityLabel("\(name) \(label)")
            field.bezelStyle = .roundedBezel
            field.usesSingleLineMode = true
            addSubview(field)
        }
        fingerprint.font = .monospacedSystemFont(ofSize: 13, weight: .regular)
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
        update("Ready")
        for control in libraryControls {
            control.target = self
            control.controlSize = .small
            addSubview(control)
        }
        folder.setAccessibilityLabel("\(name) Folder")
        saved.setAccessibilityLabel("\(name) Saved connection")
        addFolder.setAccessibilityLabel("\(name) Create folder")
        save.setAccessibilityLabel("\(name) Save connection")
        saved.setAccessibilityHelp("Loads host, port and username. Clears password and fingerprint.")
        folder.setAccessibilityHelp("Changing folders resets the login form.")
        shortcut.setAccessibilityLabel("Focus \(name) with Command \(key)")
        status.lineBreakMode = .byTruncatingTail
        feedback.lineBreakMode = .byTruncatingTail
        folder.action = #selector(switchGroup)
        saved.action = #selector(selectEndpoint)
        addFolder.action = #selector(promptFolder)
        save.action = #selector(saveEndpoint)
        save.toolTip = "Save only the host, port and username in this folder"
        save.setAccessibilityHelp(save.toolTip)
        reloadLibrary()
    }

    required init?(coder: NSCoder) { fatalError() }
    override var isFlipped: Bool { true }

    func highlight() {
        let responder = window?.firstResponder
        let typing = live && responder === terminal
        let editing = !live && responder != nil && fields.contains {
            responder === $0 || responder === $0.currentEditor()
        }
        let browsing = libraryControls.contains { responder === $0 }
        let active = window?.isKeyWindow == true && (typing || editing || browsing || responder === action)
        layer?.borderColor = active ? accent.cgColor : NSColor(white: 0.23, alpha: 1).cgColor
        layer?.borderWidth = active ? 2 : 1
        shortcut.textColor = active ? accent : .secondaryLabelColor
        if live { status.stringValue = active && typing ? "●  Live · Input" : "●  Live" }
    }

    func testLayout() -> Bool {
        let controls: [NSView] = [title, shortcut, status, action, folder, addFolder, saved, save,
                                  heading, guidance, feedback, destination, viewport]
        let visible = (controls + fields + labels).filter { !$0.isHidden }
        for (index, view) in visible.enumerated() {
            guard !view.frame.isEmpty, bounds.contains(view.frame),
                  !visible.dropFirst(index + 1).contains(where: { view.frame.intersects($0.frame) })
            else { return false }
        }
        return action.accessibilityLabel() == "\(title.stringValue) \(action.title)"
            && libraryControls.allSatisfy { $0.accessibilityLabel()?.hasPrefix(title.stringValue) == true }
    }

    override func layout() {
        super.layout()
        let w = bounds.width - 32
        title.frame = NSRect(x: 18, y: 16, width: 84, height: 22)
        shortcut.frame = NSRect(x: 104, y: 18, width: 36, height: 18)
        status.frame = NSRect(x: 142, y: 18, width: max(0, w - (live ? 242 : 142)), height: 20)
        destination.frame = NSRect(x: 18, y: 49, width: max(0, w - 4), height: 22)

        // AppKit points keep controls at native size on both standard and Retina displays.
        let width = max(0, min(480, floor(w)))
        let x = floor((bounds.width - width) / 2)
        let compact = bounds.height < 570 || !viewport.isHidden
        let gap: CGFloat = compact ? 56 : 66
        let row: CGFloat = viewport.isHidden ? max(46, floor((bounds.height - 380) / 2)) : 46
        heading.frame = NSRect(x: x, y: row, width: width, height: 28)
        // Separate rows leave room for long account and server names in either pane.
        let pickerWidth = max(0, width - 88)
        folder.frame = NSRect(x: x, y: row + 32, width: pickerWidth, height: 26)
        addFolder.frame = NSRect(x: x + pickerWidth + 6, y: row + 32, width: 82, height: 26)
        saved.frame = folder.frame.offsetBy(dx: 0, dy: 30)
        save.frame = addFolder.frame.offsetBy(dx: 0, dy: 30)
        let y = row + 112
        let half = floor((width - 14) / 2)
        host.frame = NSRect(x: x, y: y, width: max(0, width - 94), height: 28)
        port.frame = NSRect(x: x + width - 80, y: y, width: 80, height: 28)
        user.frame = NSRect(x: x, y: y + gap, width: max(0, half), height: 28)
        password.frame = user.frame.offsetBy(dx: half + 14, dy: 0)
        fingerprint.frame = NSRect(x: x, y: y + 2 * gap, width: width, height: 28)
        for (label, field) in zip(labels, fields) {
            label.frame = NSRect(x: field.frame.minX, y: field.frame.minY - 21, width: field.frame.width, height: 18)
        }
        let footer = fingerprint.frame.maxY + 4
        guidance.frame = NSRect(x: x, y: footer, width: width, height: 18)
        feedback.frame = NSRect(x: x, y: footer + 21, width: width, height: 20)
        action.frame = live ? NSRect(x: w - 96, y: 10, width: 116, height: 32)
                            : NSRect(x: x + width - 116, y: footer + 42, width: 116, height: 34)
        guard !viewport.isHidden else { return }
        let top: CGFloat = live ? 80 : action.frame.maxY + 8
        viewport.frame = NSRect(x: 16, y: top, width: max(0, w), height: max(0, bounds.height - top - 16))
        let size = max(13, min(18, (w - 26) / 49, (viewport.bounds.height - 34) / 33))
        let area = NSSize(width: max(w, 50 * size + 26), height: max(viewport.bounds.height, 34 * size + 34))
        terminal.frame = NSRect(origin: .zero, size: area)
        terminal.textContainer?.containerSize = area
        let font = NSFont.monospacedSystemFont(ofSize: floor(size), weight: .regular)
        if terminal.font != font { terminal.font = font }
    }

    private func update(_ message: String, issue: String = "") {
        feedback.stringValue = issue
        status.stringValue = message
        viewport.isHidden = !live && terminal.string.isEmpty
        for item in labels + [heading, guidance, feedback] { item.isHidden = live }
        highlight()
        status.textColor = live ? accent : .secondaryLabelColor
        action.title = process == nil ? "Connect" : "Disconnect"
        action.setAccessibilityLabel("\(title.stringValue) \(action.title)")
        feedback.toolTip = issue.isEmpty ? nil : issue
        action.isEnabled = !closing
        for field in fields { field.isEnabled = process == nil; field.isHidden = live }
        for control in libraryControls { control.isHidden = live; control.isEnabled = process == nil }
        destination.isHidden = !live
        destination.stringValue = host.stringValue == "127.0.0.1" && CommandLine.arguments.contains("--self-test") ? "fixture @ localhost   /   Echo server" : "\(user.stringValue)@\(host.stringValue) : \(port.stringValue)"
        destination.toolTip = destination.stringValue
        needsLayout = true
        if !issue.isEmpty, let window {
            NSAccessibility.post(element: window, notification: .announcementRequested, userInfo: [
                .announcement: "\(title.stringValue) \(issue)",
                .priority: NSAccessibilityPriorityLevel.high.rawValue
            ])
        }
    }

    @objc func toggle() {
        if process != nil { disconnect(); return }
        guard !host.stringValue.isEmpty else { update("Check login", issue: "Enter a host."); return }
        guard let number = Int(port.stringValue), (1...65535).contains(number) else {
            update("Check login", issue: "Use a port from 1 to 65535."); return
        }
        guard !user.stringValue.isEmpty else { update("Check login", issue: "Enter a username."); return }
        guard !password.stringValue.isEmpty else { update("Check login", issue: "Enter a password."); return }
        guard fingerprint.stringValue.hasPrefix("SHA256:"), fingerprint.stringValue.count > 7 else {
            update("Check login", issue: "Enter the verified SHA256: fingerprint."); return
        }
        let config: [String: Any] = ["host": host.stringValue, "port": number,
            "user": user.stringValue, "password": password.stringValue, "fingerprint": fingerprint.stringValue]
        password.stringValue = ""
        start(config)
    }

    private func start(_ config: [String: Any]) {
        guard process == nil, let executable = Bundle.main.executableURL else { return }
        let child = Process(), incoming = Pipe(), outgoing = Pipe()
        child.executableURL = executable.deletingLastPathComponent().appendingPathComponent("remote-ssh")
        child.standardInput = incoming
        child.standardOutput = outgoing
        child.standardError = FileHandle.nullDevice
        do { try child.run() } catch { update("Launch failed", issue: "Cannot launch remote-ssh."); return }
        process = child
        input = incoming.fileHandleForWriting
        cleanExit = false
        terminal.string = ""
        update("Connecting…")
        send(config)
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
                pane.update(pane.cleanExit ? "Closed" : "Session ended", issue: pane.cleanExit ? "" : "Unexpected exit. Check login and host.")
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
    let left = Pane("SSH  01", key: "1", .systemTeal)
    let right = Pane("SSH  02", key: "2", .systemBlue)
    let window = SessionWindow(contentRect: NSRect(x: 0, y: 0, width: 1340, height: 660),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable],
                          backing: .buffered, defer: false)
    var stage = 0
    var deadline = Date()
    var leaked = false

    func applicationDidFinishLaunching(_ notification: Notification) {
        window.title = "Remote Manager   ·   SSH   /   80 × 24   ·   Made by Ron Kozach"
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = NSColor(red: 0.067, green: 0.078, blue: 0.094, alpha: 1)
        window.contentMinSize = NSSize(width: 840, height: 500)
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
        let sessions = NSMenu(title: "Session")
        menu.addItem(withTitle: "Session", action: nil, keyEquivalent: "").submenu = sessions
        for (index, pane) in [left, right].enumerated() {
            let item = sessions.addItem(withTitle: "Focus " + pane.title.stringValue,
                                        action: #selector(focusSession(_:)), keyEquivalent: String(index + 1))
            item.target = self
            item.tag = index
        }
        window.refreshFocus = { [weak self] in
            self?.left.highlight()
            self?.right.highlight()
        }
        NSApp.mainMenu = menu
        left.libraryChanged = { [weak self] in self?.right.reloadLibrary() }
        right.libraryChanged = { [weak self] in self?.left.reloadLibrary() }
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        window.makeFirstResponder(left.host)
        guard CommandLine.arguments.contains("--self-test") else { return }
        DispatchQueue.global().asyncAfter(deadline: .now() + 25) {
            fputs("Self-test watchdog timeout\n", stderr)
            _exit(1)
        }
        capture("login.png")
        let originalSize = root.bounds.size
        window.setContentSize(window.contentMinSize)
        capture("compact-login.png")
        guard left.testLayout(), right.testLayout() else { fail("compact login layout or accessibility") }
        window.setContentSize(originalSize)
        do {
            guard try left.testLibrary(with: right) else { fail("saved connection grouping or selection") }
            print("PASS: isolated folder, save, reload and selection")
        } catch { fail("temporary library failure") }
        left.observe = { [weak self] text in
            if text.contains("RIGHT73") || text.contains("ALIVE") { self?.leaked = true }
        }
        right.observe = { [weak self] text in
            if text.contains("LEFT42") { self?.leaked = true }
        }
        let args = CommandLine.arguments
        guard args.count == 6, args[1] == "--self-test" else { fail("fixture arguments") }
        for (index, pane) in [left, right].enumerated() {
            pane.host.stringValue = "127.0.0.1"
            pane.port.stringValue = args[2 + index * 2]
            pane.user.stringValue = "fixture"
            pane.password.stringValue = "synthetic"
            pane.fingerprint.stringValue = args[3 + index * 2]
            pane.toggle()
        }
        deadline = Date().addingTimeInterval(20)
        Timer.scheduledTimer(timeInterval: 0.05, target: self, selector: #selector(check(_:)), userInfo: nil, repeats: true)
    }

    @objc private func focusSession(_ sender: NSMenuItem) {
        let pane = sender.tag == 0 ? left : right
        if pane.live {
            window.makeFirstResponder(pane.terminal)
        } else if pane.host.isEnabled {
            window.makeFirstResponder(pane.host)
        } else {
            NSSound.beep()
        }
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
            window.setContentSize(window.contentMinSize)
            capture("compact-split.png")
            guard left.testLayout(), right.testLayout() else { fail("compact terminal layout or accessibility") }
            left.action.performClick(nil)
        case 2:
            guard left.cleanExit && right.live else { return }
            window.contentView?.layoutSubtreeIfNeeded()
            guard left.testLayout(), right.testLayout() else { fail("compact closed and live layout") }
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

    func capture(_ name: String = "split.png") {
        guard let view = window.contentView else { fail("content view") }
        view.layoutSubtreeIfNeeded()
        window.display()
        guard let bitmap: NSBitmapImageRep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { fail("bitmap") }
        view.cacheDisplay(in: view.bounds, to: bitmap)
        guard let png = bitmap.representation(using: .png, properties: [:]) else { fail("PNG") }
        do { try png.write(to: URL(fileURLWithPath: name), options: .atomic) }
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

