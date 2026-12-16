// Touch driver for the iiyama ProLite T2234 (eGalax EXC7910) on macOS, which
// has none of its own. One finger acts as the left mouse button: tap = click,
// slide = drag. Two fingers scroll. In a Pult window opened with
// scripts/kiosk.sh every finger arrives as a real touch instead. Follows the
// display when it is moved, or rotated to 0 or 180 degrees.
//
//   swiftc -O scripts/touch-mac.swift -o target/touch-mac && target/touch-mac
//   target/touch-mac --print     log touches, don't click
//
// Needs Accessibility permission (System Settings > Privacy & Security) for
// the app that starts it, e.g. the terminal. Stop with Ctrl+C.
import AppKit
import IOKit.hid

setvbuf(stdout, nil, _IOLBF, 0)

let usbVendor = 0x0EEF, usbProduct = 0xA100
let iiyamaDisplay: UInt32 = 0x26CD
let printOnly = CommandLine.arguments.contains("--print")

func touchDisplay() -> CGDirectDisplayID? {
    var ids = [CGDirectDisplayID](repeating: 0, count: 16)
    var count: UInt32 = 0
    CGGetOnlineDisplayList(16, &ids, &count)
    return ids.prefix(Int(count)).first { CGDisplayVendorNumber($0) == iiyamaDisplay }
}

/// Panel coordinates (0...4095, unrotated) to a global screen point.
func screenPoint(_ x: Int, _ y: Int) -> CGPoint? {
    guard let display = touchDisplay() else { return nil }
    let b = CGDisplayBounds(display)
    var u = Double(x) / 4095, v = Double(y) / 4095
    if CGDisplayRotation(display) == 180 { u = 1 - u; v = 1 - v }
    return CGPoint(x: b.minX + u * (b.width - 1), y: b.minY + v * (b.height - 1))
}

/// The Chrome opened by scripts/kiosk.sh, reached over its DevTools port.
final class Kiosk {
    private let profile = ProcessInfo.processInfo.environment["PULT_KIOSK_PROFILE"] ?? NSHomeDirectory() + "/.config/pult-kiosk"
    private var socket: URLSessionWebSocketTask?
    private var connecting = false
    private var pid: pid_t = 0
    private var inner = CGSize.zero  // the page's size in CSS pixels
    private var window = CGRect.zero
    private var nextId = 1

    func start() {
        Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { _ in self.tick() }
    }

    private func tick() {
        if socket != nil {
            send("Runtime.evaluate", ["expression": "[innerWidth, innerHeight]", "returnByValue": true])
            return
        }
        // Chrome writes its port, and "<host>-<pid>" as a link, into its profile.
        guard !connecting,
              let port = (try? String(contentsOfFile: profile + "/DevToolsActivePort", encoding: .utf8))?.split(separator: "\n").first.flatMap({ Int($0) }),
              let lock = try? FileManager.default.destinationOfSymbolicLink(atPath: profile + "/SingletonLock"),
              let owner = lock.split(separator: "-").last.flatMap({ pid_t($0) }), kill(owner, 0) == 0,
              let url = URL(string: "http://127.0.0.1:\(port)/json/list") else { return }
        connecting = true
        URLSession.shared.dataTask(with: url) { data, _, _ in
            let pages = data.flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [[String: Any]]
            let page = pages?.first { $0["type"] as? String == "page" }
            DispatchQueue.main.async {
                self.connecting = false
                guard let s = page?["webSocketDebuggerUrl"] as? String, let ws = URL(string: s), ws.host == "127.0.0.1" else { return }
                self.pid = owner
                let task = URLSession.shared.webSocketTask(with: ws)
                self.socket = task
                task.resume()
                self.receive(task)
                // Tells the page it has a touchscreen.
                self.send("Emulation.setTouchEmulationEnabled", ["enabled": true, "maxTouchPoints": 10])
                print("Pult kiosk window connected")
                self.tick()
            }
        }.resume()
    }

    private func receive(_ task: URLSessionWebSocketTask) {
        task.receive { result in
            DispatchQueue.main.async {
                guard task === self.socket else { return }
                guard case .success(let message) = result else {
                    self.socket = nil
                    self.inner = .zero
                    print("Pult kiosk window gone")
                    return
                }
                if case .string(let text) = message,
                   let o = try? JSONSerialization.jsonObject(with: Data(text.utf8)) as? [String: Any] {
                    if let e = o["error"] { print("Chrome: \(e)") }
                    let outer = (o["result"] as? [String: Any])?["result"] as? [String: Any]
                    if let v = outer?["value"] as? [Double], v.count == 2 { self.inner = CGSize(width: v[0], height: v[1]) }
                }
                self.receive(task)
            }
        }
    }

    private func send(_ method: String, _ params: [String: Any]) {
        guard let data = try? JSONSerialization.data(withJSONObject: ["id": nextId, "method": method, "params": params]) else { return }
        nextId += 1
        socket?.send(.string(String(decoding: data, as: UTF8.self))) { _ in }
    }

    /// Whether the kiosk window is the one under this point.
    func takes(_ p: CGPoint) -> Bool {
        guard socket != nil, inner.width > 0,
              let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] else { return false }
        for w in list where w[kCGWindowLayer as String] as? Int == 0 {
            guard let d = w[kCGWindowBounds as String] as? NSDictionary, let b = CGRect(dictionaryRepresentation: d), b.contains(p) else { continue }
            guard w[kCGWindowOwnerPID as String] as? pid_t == pid else { return false }
            window = b
            // The title bar, if there is one, stays with the mouse.
            return p.y >= b.maxY - inner.height * b.width / inner.width
        }
        return false
    }

    func activate() { NSRunningApplication(processIdentifier: pid)?.activate() }

    func touch(_ type: String, _ fingers: [UInt8: CGPoint]) {
        let k = inner.width / window.width
        let top = window.maxY - inner.height / k
        send("Input.dispatchTouchEvent", ["type": type, "touchPoints": fingers.sorted { $0.key < $1.key }.map {
            ["x": ($0.value.x - window.minX) * k, "y": ($0.value.y - top) * k, "id": Int($0.key)]
        }])
    }
}
let kiosk = Kiosk()
var kioskFingers: [UInt8: CGPoint] = [:]

enum Mode {
    case idle
    case kiosk  // every finger goes to the Pult window until all are up
    case waiting(UInt8)  // one finger down, not clicked yet: a second may follow
    case mouse(UInt8)  // that finger holds the mouse button
    case scroll(UInt8, UInt8)
    case done  // after a scroll: nothing until every finger is up
}
var mode = Mode.idle
let secondFingerTime = 0.08  // how long a click waits for a second finger
let slop = 6.0  // sliding further than this clicks at once

var start = CGPoint.zero, last = CGPoint.zero
var scrollFrom = CGPoint.zero
var lastDownAt = 0.0, lastDownPoint = CGPoint.zero, clicks: Int64 = 1
var touchCount = 0  // tells a late timer that its touch is over

func post(_ type: CGEventType, _ p: CGPoint) {
    if printOnly { return }
    let e = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: .left)
    if type != .mouseMoved { e?.setIntegerValueField(.mouseEventClickState, value: clicks) }
    e?.post(tap: .cghidEventTap)
}

func press(_ id: UInt8) {
    let now = ProcessInfo.processInfo.systemUptime
    let near = hypot(start.x - lastDownPoint.x, start.y - lastDownPoint.y) < 25
    clicks = near && now - lastDownAt < NSEvent.doubleClickInterval ? clicks + 1 : 1
    lastDownAt = now
    lastDownPoint = start
    mode = .mouse(id)
    last = start
    print("down   \(Int(start.x)),\(Int(start.y))")
    post(.mouseMoved, start)
    post(.leftMouseDown, start)
}

func release() {
    if case .mouse = mode {
        post(.leftMouseUp, last)
        print("up     \(Int(last.x)),\(Int(last.y))")
    }
    if case .kiosk = mode { kiosk.touch("touchCancel", [:]) }
    mode = .idle
}

func middle(_ a: CGPoint, _ b: CGPoint) -> CGPoint { CGPoint(x: (a.x + b.x) / 2, y: (a.y + b.y) / 2) }

/// All fingers on the glass right now.
func update(_ fingers: [UInt8: CGPoint]) {
    switch mode {
    case .idle:
        guard let (id, p) = fingers.min(by: { $0.key < $1.key }) else { return }
        start = p
        last = p
        touchCount += 1
        if !printOnly, kiosk.takes(p) {
            mode = .kiosk
            kioskFingers = fingers
            print("touch  \(Int(p.x)),\(Int(p.y))")
            kiosk.activate()
            kiosk.touch("touchStart", fingers)
            return
        }
        mode = .waiting(id)
        if fingers.count > 1 { update(fingers); return }
        let touch = touchCount
        DispatchQueue.main.asyncAfter(deadline: .now() + secondFingerTime) {
            if case .waiting(let id) = mode, touch == touchCount { press(id); drag(to: last, from: start) }
        }
    case .kiosk:
        if fingers == kioskFingers { return }
        // A release names the lifted fingers, the others name every finger down.
        let lifted = kioskFingers.filter { fingers[$0.key] == nil }
        if fingers.isEmpty {
            kiosk.touch("touchEnd", [:])
            mode = .idle
        } else {
            if !lifted.isEmpty { kiosk.touch("touchEnd", lifted) }
            let more = fingers.keys.contains { kioskFingers[$0] == nil }
            kiosk.touch(more ? "touchStart" : "touchMove", fingers)
        }
        kioskFingers = fingers
    case .waiting(let id):
        guard let p = fingers[id] else { press(id); release(); return }  // quick tap
        if let (other, q) = fingers.first(where: { $0.key != id }) {
            mode = .scroll(id, other)
            scrollFrom = middle(p, q)
            print("scroll \(Int(scrollFrom.x)),\(Int(scrollFrom.y))")
            post(.mouseMoved, scrollFrom)  // scrolling goes to what is under the cursor
        } else if hypot(p.x - start.x, p.y - start.y) > slop {
            press(id)
            drag(to: p, from: start)
        } else {
            last = p
        }
    case .mouse(let id):
        guard let p = fingers[id] else { release(); return }
        drag(to: p, from: last)
    case .scroll(let a, let b):
        guard let p = fingers[a], let q = fingers[b] else { mode = fingers.isEmpty ? .idle : .done; return }
        let m = middle(p, q)
        let dx = Int32((m.x - scrollFrom.x).rounded()), dy = Int32((m.y - scrollFrom.y).rounded())
        if dx == 0 && dy == 0 { return }
        // Keep what rounding left over, so slow scrolling adds up.
        scrollFrom.x += Double(dx)
        scrollFrom.y += Double(dy)
        if printOnly { return }
        // The content follows the fingers.
        CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: dy, wheel2: dx, wheel3: 0)?
            .post(tap: .cghidEventTap)
    case .done:
        if fingers.isEmpty { mode = .idle }
    }
}

func drag(to p: CGPoint, from old: CGPoint) {
    last = p
    if p != old { post(.leftMouseDragged, p) }
}

/// Report 6: id, contact count, then 10 bytes per finger:
/// tip (bit 0), contact id, X and Y (16 bit little endian), 4 unused.
/// Every report lists all fingers; unused slots are zero.
func handle(_ r: UnsafeBufferPointer<UInt8>) {
    guard r.count >= 10, r[0] == 6 else { return }
    var fingers: [UInt8: CGPoint] = [:]
    for o in stride(from: 2, through: r.count - 10, by: 10) where r[o] & 1 == 1 {
        let x = Int(r[o + 2]) | Int(r[o + 3]) << 8, y = Int(r[o + 4]) | Int(r[o + 5]) << 8
        if let p = screenPoint(x, y) { fingers[r[o + 1]] = p }
    }
    update(fingers)
}

if !printOnly, !CGPreflightPostEventAccess() {
    if !CommandLine.arguments.contains("--waiting") {
        CGRequestPostEventAccess()
        print("Waiting for permission: System Settings > Privacy & Security > Accessibility")
    }
    // A running process may not notice the permission, so look again as a new one.
    sleep(3)
    var args = [CommandLine.unsafeArgv[0], strdup("--waiting"), nil]
    execv(CommandLine.unsafeArgv[0], &args)
    exit(1)
}

let manager = IOHIDManagerCreate(kCFAllocatorDefault, IOOptionBits(kIOHIDOptionsTypeNone))
IOHIDManagerSetDeviceMatching(manager, [kIOHIDVendorIDKey: usbVendor, kIOHIDProductIDKey: usbProduct] as CFDictionary)
IOHIDManagerRegisterDeviceMatchingCallback(manager, { _, _, _, _ in print("touch controller connected") }, nil)
IOHIDManagerRegisterDeviceRemovalCallback(manager, { _, _, _, _ in release(); print("touch controller gone") }, nil)
IOHIDManagerRegisterInputReportCallback(manager, { _, _, _, _, _, report, length in
    handle(UnsafeBufferPointer(start: report, count: length))
}, nil)
IOHIDManagerScheduleWithRunLoop(manager, CFRunLoopGetMain(), CFRunLoopMode.defaultMode.rawValue)
let opened = IOHIDManagerOpen(manager, IOOptionBits(kIOHIDOptionsTypeNone))
guard opened == kIOReturnSuccess else {
    print(String(format: "Can't open the touch controller (0x%08x). Allow Input Monitoring in System Settings > Privacy & Security, then start this again.", UInt32(bitPattern: opened)))
    exit(1)
}

// Never leave the mouse button held down when stopped.
let stops = [SIGINT, SIGTERM].map { sig -> DispatchSourceSignal in
    signal(sig, SIG_IGN)
    let s = DispatchSource.makeSignalSource(signal: sig, queue: .main)
    s.setEventHandler { release(); exit(0) }
    s.resume()
    return s
}
kiosk.start()
print(printOnly ? "printing touches" : "touch running, Ctrl+C stops it")
CFRunLoopRun()
