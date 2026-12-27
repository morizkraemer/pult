// Pult Engine: runs the engine (pultd) on this Mac, in an app of its own, so
// the lights keep going when Pult (the screens) crashes or quits. Its window
// says whether the engine runs, which show, whether DMX goes out and how many
// screens are connected; the engine stops only here (Stop Engine, Quit) or
// when Pult asks it to on quit, after asking there.
//
// Lives in Pult.app/Contents/Resources/Pult Engine.app, with pultd and the
// built UI in its own Resources. Shows, fixture library and certificate go to
// ~/Library/Application Support/Pult/engine, log in engine.log there.
// Built by desktop/make-mac-app.sh.
import AppKit

let port = 7400
let dataDir = FileManager.default.homeDirectoryForCurrentUser
    .appendingPathComponent("Library/Application Support/Pult/engine")

let pidFile = dataDir.appendingPathComponent("pultd.pid")

final class Engine {
    /// pultd started by this run of Pult Engine.
    var proc: Process?
    /// pultd an earlier run started and left behind (Pult Engine crashed): taken back by its pid file.
    var adopted: pid_t?
    var stopping = false
    var crashes = 0
    var startedAt = Date()
    var onChange: () -> Void = {}
    /// An engine Pult Engine did not start answers on the port (./dev.sh): left alone.
    var foreign = false

    var res: URL { Bundle.main.resourceURL! }
    var running: Bool { proc != nil || adopted != nil }

    func start() {
        guard !running else { return }
        stopping = false
        try? FileManager.default.createDirectory(at: dataDir, withIntermediateDirectories: true)
        let logURL = dataDir.appendingPathComponent("engine.log")
        if !FileManager.default.fileExists(atPath: logURL.path) {
            FileManager.default.createFile(atPath: logURL.path, contents: nil)
        }
        let log = try? FileHandle(forWritingTo: logURL)
        log?.seekToEndOfFile()
        let p = Process()
        p.executableURL = res.appendingPathComponent("pultd")
        // Every interface: other screens (an iPad) can join, and it announces itself.
        p.arguments = ["--listen", "0.0.0.0:\(port)", "--ui", res.appendingPathComponent("ui").path]
        p.currentDirectoryURL = dataDir
        p.standardOutput = log
        p.standardError = log
        p.terminationHandler = { [weak self] done in
            DispatchQueue.main.async { self?.exited(done) }
        }
        do {
            try p.run()
            proc = p
            startedAt = Date()
            try? "\(p.processIdentifier)".write(to: pidFile, atomically: true, encoding: .utf8)
        } catch {
            NSLog("pultd did not start: \(error)")
        }
        onChange()
    }

    /// The pultd in the pid file, if it still runs: ours from a run that crashed.
    func adopt() -> Bool {
        guard let text = try? String(contentsOf: pidFile, encoding: .utf8),
              let pid = pid_t(text.trimmingCharacters(in: .whitespacesAndNewlines)), kill(pid, 0) == 0 else { return false }
        var path = [CChar](repeating: 0, count: 4096)
        guard proc_pidpath(pid, &path, UInt32(path.count)) > 0,
              String(cString: path) == res.appendingPathComponent("pultd").path else { return false }
        adopted = pid
        NSLog("took back pultd \(pid)")
        // Not our child: look whether it is still there.
        Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] t in
            guard let self, self.adopted == pid else { return t.invalidate() }
            if kill(pid, 0) != 0 { t.invalidate(); self.adopted = nil; self.gone(status: -1) }
        }
        return true
    }

    private func exited(_ p: Process) {
        guard proc === p else { return }
        proc = nil
        gone(status: p.terminationStatus)
    }

    private func gone(status: Int32) {
        try? FileManager.default.removeItem(at: pidFile)
        if stopping { return onChange() }
        // Crashed: start again, unless it keeps crashing.
        crashes = Date().timeIntervalSince(startedAt) > 60 ? 1 : crashes + 1
        NSLog("pultd stopped (\(status)), crash \(crashes)")
        if crashes <= 3 {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.start() }
        }
        onChange()
    }

    /// SIGTERM: pultd saves and stops. Killed after 5 s.
    func stop(then done: @escaping () -> Void) {
        let p = proc
        guard let pid = p?.processIdentifier ?? adopted else { return done() }
        stopping = true
        onChange()
        kill(pid, SIGTERM)
        DispatchQueue.global().async {
            let alive = { p?.isRunning ?? (kill(pid, 0) == 0) }
            let until = Date().addingTimeInterval(5)
            while alive() && Date() < until { usleep(50_000) }
            if alive() { kill(pid, SIGKILL) }
            p?.waitUntilExit()
            try? FileManager.default.removeItem(at: pidFile)
            DispatchQueue.main.async { done() }
        }
    }
}

struct Status: Decodable {
    let pult: String
    let show: String
    let output: Bool
    let screens: Int
}

func fetchStatus(_ done: @escaping (Status?) -> Void) {
    var r = URLRequest(url: URL(string: "http://127.0.0.1:\(port)/status")!)
    r.timeoutInterval = 1.5
    URLSession.shared.dataTask(with: r) { data, _, _ in
        let s = data.flatMap { try? JSONDecoder().decode(Status.self, from: $0) }
        DispatchQueue.main.async { done(s) }
    }.resume()
}

/// This Mac's address on the network, for other screens (iPad) to type in.
func lanAddress() -> String? {
    var list: UnsafeMutablePointer<ifaddrs>?
    guard getifaddrs(&list) == 0 else { return nil }
    defer { freeifaddrs(list) }
    var p = list
    while let a = p?.pointee {
        defer { p = a.ifa_next }
        guard let sa = a.ifa_addr, sa.pointee.sa_family == UInt8(AF_INET),
              (a.ifa_flags & UInt32(IFF_LOOPBACK)) == 0, (a.ifa_flags & UInt32(IFF_UP)) != 0 else { continue }
        var host = [CChar](repeating: 0, count: Int(NI_MAXHOST))
        getnameinfo(sa, socklen_t(sa.pointee.sa_len), &host, socklen_t(host.count), nil, 0, NI_NUMERICHOST)
        let s = String(cString: host)
        if !s.hasPrefix("169.254.") { return s }
    }
    return nil
}

final class App: NSObject, NSApplicationDelegate, NSWindowDelegate {
    let engine = Engine()
    var window: NSWindow!
    let dot = NSTextField(labelWithString: "●")
    let state = NSTextField(labelWithString: "Starting…")
    let show = NSTextField(labelWithString: "–")
    let output = NSTextField(labelWithString: "–")
    let screens = NSTextField(labelWithString: "–")
    let address = NSTextField(labelWithString: "–")
    var stopButton: NSButton!
    var last: Status?
    var activity: NSObjectProtocol?
    let term = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .main)
    /// Stop Engine already asked.
    var confirmed = false

    func applicationDidFinishLaunching(_ n: Notification) {
        menu()
        build()
        // DMX must keep going with the lid open and nobody at the Mac.
        activity = ProcessInfo.processInfo.beginActivity(
            options: [.userInitiated, .idleSystemSleepDisabled, .latencyCritical], reason: "Pult engine sends DMX")
        engine.onChange = { [weak self] in self?.refresh() }
        // Pult (or logout) stops us with SIGTERM: stop pultd first, then go.
        signal(SIGTERM, SIG_IGN)
        term.setEventHandler { [weak self] in
            self?.engine.stop { exit(0) }
        }
        term.resume()
        fetchStatus { [weak self] s in
            guard let self else { return }
            if s == nil { self.engine.start() }
            else if !self.engine.adopt() { self.engine.foreign = true }
            self.refresh()
        }
        Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
            fetchStatus { s in self?.last = s; self?.refresh() }
        }
    }

    func label(_ s: String) -> NSTextField {
        let l = NSTextField(labelWithString: s)
        l.textColor = .secondaryLabelColor
        l.alignment = .right
        return l
    }

    func build() {
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 250),
                          styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
        window.title = "Pult Engine"
        window.delegate = self
        window.isReleasedWhenClosed = false
        window.setFrameAutosaveName("PultEngine")
        if !window.setFrameUsingName("PultEngine") { window.center() }

        dot.font = .systemFont(ofSize: 16)
        state.font = .systemFont(ofSize: 17, weight: .semibold)
        let head = NSStackView(views: [dot, state])
        head.spacing = 8

        let grid = NSGridView(views: [
            [label("Show"), show],
            [label("DMX output"), output],
            [label("Screens"), screens],
            [label("Address"), address],
        ])
        grid.rowSpacing = 6
        grid.columnSpacing = 12
        grid.column(at: 0).width = 90
        address.isSelectable = true

        let files = NSButton(title: "Show Files", target: self, action: #selector(showFiles))
        let pult = NSButton(title: "Open Pult", target: self, action: #selector(openPult))
        stopButton = NSButton(title: "Stop Engine", target: self, action: #selector(stopEngine))
        stopButton.bezelColor = .systemRed
        let spacer = NSView()
        spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)
        let keys = NSStackView(views: [files, pult, spacer, stopButton])
        keys.spacing = 8

        let all = NSStackView(views: [head, grid, keys])
        all.orientation = .vertical
        all.alignment = .leading
        all.spacing = 16
        all.edgeInsets = NSEdgeInsets(top: 18, left: 20, bottom: 18, right: 20)
        all.translatesAutoresizingMaskIntoConstraints = false
        keys.translatesAutoresizingMaskIntoConstraints = false
        window.contentView = NSView()
        window.contentView!.addSubview(all)
        NSLayoutConstraint.activate([
            all.leadingAnchor.constraint(equalTo: window.contentView!.leadingAnchor),
            all.trailingAnchor.constraint(equalTo: window.contentView!.trailingAnchor),
            all.topAnchor.constraint(equalTo: window.contentView!.topAnchor),
            all.bottomAnchor.constraint(lessThanOrEqualTo: window.contentView!.bottomAnchor),
            keys.widthAnchor.constraint(equalTo: all.widthAnchor, constant: -40),
        ])
        window.makeKeyAndOrderFront(nil)
    }

    func refresh() {
        let s = last
        // The other engine went away: this one can start again.
        if engine.foreign && s == nil { engine.foreign = false }
        if engine.foreign {
            dot.textColor = .systemOrange
            state.stringValue = "Another engine runs on this Mac"
            stopButton.isEnabled = false
        } else if !engine.running {
            dot.textColor = .systemRed
            state.stringValue = engine.stopping ? "Stopping…" : engine.crashes > 3 ? "Stopped unexpectedly: engine.log in Show Files" : "Stopped"
            stopButton.title = "Start Engine"
            stopButton.action = #selector(startEngine)
            stopButton.isEnabled = !engine.stopping
        } else {
            dot.textColor = engine.stopping ? .systemYellow : s == nil ? .systemYellow : .systemGreen
            state.stringValue = engine.stopping ? "Stopping…" : s == nil ? "Starting…" : "Running"
            stopButton.title = "Stop Engine"
            stopButton.action = #selector(stopEngine)
            stopButton.isEnabled = !engine.stopping
        }
        show.stringValue = s?.show ?? "–"
        output.stringValue = s.map { $0.output ? "On" : "Off" } ?? "–"
        output.textColor = s?.output == false ? .systemRed : .labelColor
        screens.stringValue = s.map { $0.screens == 1 ? "1 connected" : "\($0.screens) connected" } ?? "–"
        address.stringValue = s == nil ? "–" : "http://\(lanAddress() ?? "127.0.0.1"):\(port)"
    }

    // Closing the window keeps the engine running; the Dock icon brings it back.
    func windowShouldClose(_ sender: NSWindow) -> Bool { sender.orderOut(nil); return false }
    func applicationShouldHandleReopen(_ s: NSApplication, hasVisibleWindows: Bool) -> Bool {
        window.makeKeyAndOrderFront(nil)
        return true
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard engine.running else { return .terminateNow }
        if !confirmed && !confirmStop() { return .terminateCancel }
        engine.stop { NSApp.reply(toApplicationShouldTerminate: true) }
        return .terminateLater
    }

    func confirmStop() -> Bool {
        let a = NSAlert()
        a.messageText = "Stop the engine?"
        let n = last?.screens ?? 0
        a.informativeText = "The show is saved and DMX output stops." +
            (n > 0 ? " \(n == 1 ? "1 screen is" : "\(n) screens are") still connected." : "")
        a.addButton(withTitle: "Stop Engine")
        a.addButton(withTitle: "Cancel")
        return a.runModal() == .alertFirstButtonReturn
    }

    @objc func stopEngine() {
        guard confirmStop() else { return }
        confirmed = true
        NSApp.terminate(self)
    }
    @objc func startEngine() { engine.crashes = 0; engine.start() }
    @objc func showFiles() { NSWorkspace.shared.open(dataDir) }
    @objc func openPult() {
        // Pult Engine.app sits in Pult.app/Contents/Resources.
        let pult = Bundle.main.bundleURL.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        NSWorkspace.shared.openApplication(at: pult, configuration: .init())
    }

    func menu() {
        let main = NSMenu()
        let appItem = NSMenuItem()
        let m = NSMenu()
        m.addItem(withTitle: "About Pult Engine", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        m.addItem(.separator())
        m.addItem(withTitle: "Hide Pult Engine", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        m.addItem(.separator())
        m.addItem(withTitle: "Stop Engine and Quit", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appItem.submenu = m
        main.addItem(appItem)
        let winItem = NSMenuItem()
        let w = NSMenu(title: "Window")
        w.addItem(withTitle: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        w.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        winItem.submenu = w
        main.addItem(winItem)
        NSApp.mainMenu = main
        NSApp.windowsMenu = w
    }
}

let app = NSApplication.shared
let delegate = App()
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()
