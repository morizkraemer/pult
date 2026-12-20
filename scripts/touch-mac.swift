// Touch driver for the iiyama ProLite T2234 (eGalax EXC7910) on macOS, which
// has none of its own. One finger acts as the left mouse button: tap = click,
// slide = drag. Two fingers scroll. In a Pult window opened with
// scripts/pult.sh every finger arrives as a real touch instead. Follows the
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

/// The Pult app (desktop/), when it started this driver with --pult. It
/// writes where its Pult pages are to stdin, one line per change:
/// "x y w h;x y w h" in global points. Touches on them go back on stdout as
/// lines "@{json}", which the app hands to that page as real touches.
final class PultApp {
    let on = CommandLine.arguments.contains("--pult")
    private let pid = getppid()
    private var pages: [CGRect] = []
    private var buffer = ""

    func start() {
        guard on else { return }
        FileHandle.standardInput.readabilityHandler = { h in
            let data = h.availableData
            DispatchQueue.main.async {
                if data.isEmpty { release(); exit(0) }  // the app is gone
                self.read(String(decoding: data, as: UTF8.self))
            }
        }
    }

    private func read(_ text: String) {
        buffer += text
        while let nl = buffer.firstIndex(of: "\n") {
            let line = buffer[..<nl]
            buffer.removeSubrange(...nl)
            pages = line.split(separator: ";").compactMap { r in
                let v = r.split(separator: " ").compactMap { Double($0) }
                return v.count == 4 ? CGRect(x: v[0], y: v[1], width: v[2], height: v[3]) : nil
            }
        }
    }

    /// Whether a Pult page is what is under this point (not another window
    /// over it, not a title bar).
    func takes(_ p: CGPoint) -> Bool {
        guard on, pages.contains(where: { $0.contains(p) }),
              let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] else { return false }
        for w in list where w[kCGWindowLayer as String] as? Int == 0 {
            guard let d = w[kCGWindowBounds as String] as? NSDictionary, let b = CGRect(dictionaryRepresentation: d), b.contains(p) else { continue }
            return w[kCGWindowOwnerPID as String] as? pid_t == pid
        }
        return false
    }

    func touch(_ type: String, _ fingers: [UInt8: CGPoint], first: Bool = false) {
        let list = fingers.sorted { $0.key < $1.key }.map { [Double($0.key), $0.value.x, $0.value.y] }
        guard let data = try? JSONSerialization.data(withJSONObject: ["type": type, "first": first, "fingers": list]) else { return }
        FileHandle.standardOutput.write(Data("@".utf8) + data + Data("\n".utf8))
    }
}
let pult = PultApp()
var pultFingers: [UInt8: CGPoint] = [:]

enum Mode {
    case idle
    case pult  // every finger goes to the Pult page until all are up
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
    if case .pult = mode { pult.touch("touchCancel", [:]) }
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
        if !printOnly, pult.takes(p) {
            mode = .pult
            pultFingers = fingers
            print("touch  \(Int(p.x)),\(Int(p.y))")
            pult.touch("touchStart", fingers, first: true)
            return
        }
        mode = .waiting(id)
        if fingers.count > 1 { update(fingers); return }
        let touch = touchCount
        DispatchQueue.main.asyncAfter(deadline: .now() + secondFingerTime) {
            if case .waiting(let id) = mode, touch == touchCount { press(id); drag(to: last, from: start) }
        }
    case .pult:
        if fingers == pultFingers { return }
        // A release names the lifted fingers, the others name every finger down.
        let lifted = pultFingers.filter { fingers[$0.key] == nil }
        if fingers.isEmpty {
            pult.touch("touchEnd", [:])
            mode = .idle
        } else {
            if !lifted.isEmpty { pult.touch("touchEnd", lifted) }
            let more = fingers.keys.contains { pultFingers[$0] == nil }
            pult.touch(more ? "touchStart" : "touchMove", fingers)
        }
        pultFingers = fingers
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
    var args = CommandLine.arguments.filter { $0 != "--waiting" }.map { strdup($0) } + [strdup("--waiting"), nil]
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
pult.start()
print(printOnly ? "printing touches" : "touch running, Ctrl+C stops it")
CFRunLoopRun()
