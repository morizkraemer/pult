// Touchscreen driver for macOS, which has none of its own: standard HID
// digitizers, the iiyama ProLite T2234 (eGalax EXC7910) and the Magedok T101F
// (single touch). Each finds its own display (see knownDisplays). One finger
// acts as the left mouse button: tap = click, slide = drag. Two fingers
// scroll. Built into the Pult app (desktop/), which starts it with --pult:
// there every finger on a Pult window arrives as a real touch instead.
// Follows the display when it is moved, or rotated to 0 or 180 degrees.
// While one touchscreen has fingers down, the others wait.
//
//   swiftc -O scripts/touch-mac.swift -o target/touch-mac && target/touch-mac
//   target/touch-mac --print     log touches, don't click
//
// Needs Accessibility and Input Monitoring permission (System Settings >
// Privacy & Security) for the app that starts it: Pult, or the terminal when
// run by hand. Stop with Ctrl+C.
import AppKit
import IOKit.hid

setvbuf(stdout, nil, _IOLBF, 0)

let printOnly = CommandLine.arguments.contains("--print")
let pult = PultApp()
var screens: [IOHIDDevice: Touchscreen] = [:]
/// The touchscreen whose fingers drive the gesture now; others wait until it ends.
var owner: IOHIDDevice?
var pairDown: Set<IOHIDDevice> = []

/// Touch controllers whose display is known: USB vendor -> display vendor.
/// iiyama ProLite T2234 (eGalax), Magedok T101F.
let knownDisplays: [Int: UInt32] = [0x0EEF: 0x26CD, 0x0712: 0x2194]

/// The display a touch controller sits on: the one it was paired with in the
/// Pult app, else its known display, else the first external display that no
/// known touchscreen claims, else the main one.
func display(for t: Touchscreen) -> CGDirectDisplayID? {
    var ids = [CGDirectDisplayID](repeating: 0, count: 16)
    var count: UInt32 = 0
    CGGetOnlineDisplayList(16, &ids, &count)
    let all = Array(ids.prefix(Int(count)))
    if let d = pult.pairs[t.key], all.contains(d) { return d }
    if let v = knownDisplays[t.vendor], let d = all.first(where: { CGDisplayVendorNumber($0) == v }) { return d }
    let claimed = Set(knownDisplays.values)
    return all.first { CGDisplayIsBuiltin($0) == 0 && !claimed.contains(CGDisplayVendorNumber($0)) } ?? CGMainDisplayID()
}

/// A point on the panel (0...1 each way, unrotated) to a global screen point.
func screenPoint(_ u: Double, _ v: Double, on display: CGDirectDisplayID) -> CGPoint {
    let b = CGDisplayBounds(display)
    var u = min(max(u, 0), 1), v = min(max(v, 0), 1)
    if CGDisplayRotation(display) == 180 { u = 1 - u; v = 1 - v }
    return CGPoint(x: b.minX + u * (b.width - 1), y: b.minY + v * (b.height - 1))
}

/// The Pult app (desktop/), when it started this driver with --pult. It
/// writes to stdin, one line each:
///   pages x y w h;x y w h      where its Pult pages are (global points)
///   pairs <key>=<display id>;… which display each touchscreen is on
///   pairing 1|0                while on, touches only say which touchscreen
/// We write lines "@{json}" to stdout: touches on its pages (it hands them to
/// the page as real touches), the list of touchscreens, pairing touches, and
/// which permission is missing.
final class PultApp {
    let on = CommandLine.arguments.contains("--pult")
    private let pid = getppid()
    private var pages: [CGRect] = []
    private var buffer = ""
    var pairs: [String: CGDirectDisplayID] = [:]
    var pairing = false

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
            let line = String(buffer[..<nl])
            buffer.removeSubrange(...nl)
            let (cmd, rest) = line.firstIndex(of: " ").map { (String(line[..<$0]), String(line[line.index(after: $0)...])) } ?? (line, "")
            switch cmd {
            case "pages":
                pages = rest.split(separator: ";").compactMap { r in
                    let v = r.split(separator: " ").compactMap { Double($0) }
                    return v.count == 4 ? CGRect(x: v[0], y: v[1], width: v[2], height: v[3]) : nil
                }
            case "pairs":
                pairs = Dictionary(rest.split(separator: ";").compactMap { kv -> (String, CGDirectDisplayID)? in
                    let p = kv.split(separator: "=")
                    guard p.count == 2, let id = CGDirectDisplayID(p[1]) else { return nil }
                    return (String(p[0]), id)
                }, uniquingKeysWith: { a, _ in a })
                listScreens()
            case "pairing":
                pairing = rest == "1"
                if pairing { release() }
            default: break
            }
        }
    }

    func send(_ o: [String: Any]) {
        guard on, let data = try? JSONSerialization.data(withJSONObject: o) else { return }
        FileHandle.standardOutput.write(Data("@".utf8) + data + Data("\n".utf8))
    }

    /// The touchscreens connected now, for the app's Touchscreens menu.
    func listScreens() {
        send(["type": "screens", "screens": screens.values.map { t -> [String: Any] in
            ["key": t.key, "name": t.name, "display": display(for: t).map { Int($0) } ?? 0]
        }])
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
        send(["type": type, "first": first, "fingers": list])
    }
}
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

/// One finger slot of a standard HID digitizer (usage page 0x0D).
struct FingerSlot {
    let report: UInt32
    let tip: IOHIDElement
    let id: IOHIDElement?
    let x: IOHIDElement, y: IOHIDElement
}

/// One touch controller. Reads the standard digitizer format, plus the
/// reports of controllers that don't use it:
/// - eGalax (iiyama T2234) report 6: contact count, then 10 bytes per finger:
///   tip (bit 0), contact id, X and Y (16 bit little endian, 0...4095).
/// - Magedok T101F (0712:0010) report 5: an absolute mouse, single touch:
///   byte 1 bit 0 = touching, X 0...1540 and Y 0...720 (16 bit little
///   endian) in bytes 2-5. Its 10-finger report 4 never comes; if it ever
///   does, the standard reader takes it.
final class Touchscreen {
    let device: IOHIDDevice
    let vendor: Int, product: Int
    let name: String
    /// Stays the same across replugs: USB ids and serial (or port).
    let key: String
    private var slots: [FingerSlot] = []
    private var contacts: [Int: CGPoint] = [:]

    init(_ device: IOHIDDevice) {
        self.device = device
        let prop = { (k: String) in IOHIDDeviceGetProperty(device, k as CFString) }
        vendor = (prop(kIOHIDVendorIDKey) as? Int) ?? 0
        product = (prop(kIOHIDProductIDKey) as? Int) ?? 0
        name = (prop(kIOHIDProductKey) as? String) ?? "touch controller"
        let serial = (prop(kIOHIDSerialNumberKey) as? String).flatMap { $0.isEmpty ? nil : $0 }
        key = String(format: "%04x:%04x:", vendor, product) + (serial ?? String((prop(kIOHIDLocationIDKey) as? Int) ?? 0))
        let elements = (IOHIDDeviceCopyMatchingElements(device, nil, 0) as? [IOHIDElement]) ?? []
        func usage(_ e: IOHIDElement) -> (Int, Int) { (Int(IOHIDElementGetUsagePage(e)), Int(IOHIDElementGetUsage(e))) }
        let inputs = elements.filter { IOHIDElementGetType($0).rawValue <= kIOHIDElementTypeInput_ScanCodes.rawValue }
        // Each finger is a collection holding Tip Switch, Contact Identifier, X, Y.
        for tip in inputs where usage(tip) == (0x0D, 0x42) {
            guard let parent = IOHIDElementGetParent(tip) else { continue }
            let mine = inputs.filter { IOHIDElementGetParent($0).map { CFEqual($0, parent) } ?? false }
            guard let x = mine.first(where: { usage($0) == (0x01, 0x30) }),
                  let y = mine.first(where: { usage($0) == (0x01, 0x31) }) else { continue }
            slots.append(FingerSlot(report: IOHIDElementGetReportID(tip), tip: tip, id: mine.first { usage($0) == (0x0D, 0x51) }, x: x, y: y))
        }
    }

    private var isEgalax: Bool { vendor == 0x0EEF && product == 0xA100 }
    private var isMagedok: Bool { vendor == 0x0712 && product == 0x0010 }
    var wanted: Bool { !slots.isEmpty || isEgalax || isMagedok }

    /// The fingers on the glass after this report, nil if it isn't a touch report.
    func read(_ id: UInt32, _ r: UnsafeBufferPointer<UInt8>) -> [UInt8: CGPoint]? {
        guard let disp = display(for: self) else { return nil }
        if isEgalax, id == 6, r.count >= 10, r[0] == 6 {
            var fingers: [UInt8: CGPoint] = [:]
            for o in stride(from: 2, through: r.count - 10, by: 10) where r[o] & 1 == 1 {
                let x = Int(r[o + 2]) | Int(r[o + 3]) << 8, y = Int(r[o + 4]) | Int(r[o + 5]) << 8
                fingers[r[o + 1]] = screenPoint(Double(x) / 4095, Double(y) / 4095, on: disp)
            }
            return fingers
        }
        if isMagedok, id == 5, r.count >= 6, r[0] == 5 {
            guard r[1] & 1 == 1 else { return [:] }
            let x = Int(r[2]) | Int(r[3]) << 8, y = Int(r[4]) | Int(r[5]) << 8
            return [0: screenPoint(Double(x) / 1540, Double(y) / 720, on: disp)]
        }
        let here = slots.filter { $0.report == id }
        if here.isEmpty { return nil }
        // A report may carry only some fingers (hybrid mode): the others stay.
        for (n, s) in here.enumerated() {
            let key = s.id.map { Int(value(of: $0)) } ?? n
            if value(of: s.tip) != 0 {
                contacts[key] = screenPoint(scaled(s.x), scaled(s.y), on: disp)
            } else {
                contacts[key] = nil
            }
        }
        var out: [UInt8: CGPoint] = [:]
        for (k, p) in contacts { out[UInt8(truncatingIfNeeded: k)] = p }
        return out
    }

    private func value(of e: IOHIDElement) -> Int {
        var v = Unmanaged.passUnretained(IOHIDValueCreateWithIntegerValue(kCFAllocatorDefault, e, 0, 0))
        guard IOHIDDeviceGetValue(device, e, &v) == kIOReturnSuccess else { return 0 }
        return IOHIDValueGetIntegerValue(v.takeUnretainedValue())
    }

    private func scaled(_ e: IOHIDElement) -> Double {
        let lo = Double(IOHIDElementGetLogicalMin(e)), hi = Double(IOHIDElementGetLogicalMax(e))
        return hi > lo ? (Double(value(of: e)) - lo) / (hi - lo) : 0
    }
}



func handle(_ device: IOHIDDevice, _ id: UInt32, _ r: UnsafeBufferPointer<UInt8>) {
    guard let t = screens[device], let fingers = t.read(id, r) else { return }
    if pult.pairing {
        // Only which touchscreen was touched; nothing clicks.
        if fingers.isEmpty { pairDown.remove(device) }
        else if pairDown.insert(device).inserted { pult.send(["type": "pairTouch", "key": t.key]) }
        return
    }
    if let o = owner, o != device { return }
    owner = device
    update(fingers)
    if case .idle = mode { owner = nil }
}

if !printOnly, !CGPreflightPostEventAccess() {
    if !CommandLine.arguments.contains("--waiting") {
        CGRequestPostEventAccess()
        print("Waiting for permission: System Settings > Privacy & Security > Accessibility")
        pult.send(["type": "blocked", "by": "accessibility"])
    }
    // A running process may not notice the permission, so look again as a new one.
    sleep(3)
    // Started by the Pult app, which has quit (we were handed to launchd):
    // stop too, instead of waiting on for good.
    if CommandLine.arguments.contains("--pult"), getppid() == 1 { exit(0) }
    var args = CommandLine.arguments.filter { $0 != "--waiting" }.map { strdup($0) } + [strdup("--waiting"), nil]
    execv(CommandLine.unsafeArgv[0], &args)
    exit(1)
}

/// The piece of hardware, however many times macOS hands it over.
func registryID(_ device: IOHIDDevice) -> UInt64 {
    var id: UInt64 = 0
    IORegistryEntryGetRegistryEntryID(IOHIDDeviceGetService(device), &id)
    return id
}

// Every touchscreen: standard digitizers, and the ones that don't say so.
let manager = IOHIDManagerCreate(kCFAllocatorDefault, IOOptionBits(kIOHIDOptionsTypeNone))
IOHIDManagerSetDeviceMatchingMultiple(manager, [
    [kIOHIDDeviceUsagePageKey: 0x0D, kIOHIDDeviceUsageKey: 0x04],
    [kIOHIDVendorIDKey: 0x0EEF, kIOHIDProductIDKey: 0xA100],
    [kIOHIDVendorIDKey: 0x0712, kIOHIDProductIDKey: 0x0010],
] as CFArray)
IOHIDManagerRegisterDeviceMatchingCallback(manager, { _, _, _, device in
    // One that fits two of the descriptions above comes twice: keep the first.
    let id = registryID(device)
    guard !screens.keys.contains(where: { registryID($0) == id }) else { return }
    let t = Touchscreen(device)
    guard t.wanted else { return }
    screens[device] = t
    print(String(format: "touch controller connected: %@ (%04x:%04x)", t.name, t.vendor, t.product))
    pult.listScreens()
}, nil)
IOHIDManagerRegisterDeviceRemovalCallback(manager, { _, _, _, device in
    guard let t = screens.removeValue(forKey: device) else { return }
    if owner == device { release(); owner = nil }
    print("touch controller gone: \(t.name)")
    pult.listScreens()
}, nil)
IOHIDManagerRegisterInputReportCallback(manager, { _, _, sender, _, id, report, length in
    guard let sender else { return }
    handle(Unmanaged<IOHIDDevice>.fromOpaque(sender).takeUnretainedValue(), id, UnsafeBufferPointer(start: report, count: length))
}, nil)
IOHIDManagerScheduleWithRunLoop(manager, CFRunLoopGetMain(), CFRunLoopMode.defaultMode.rawValue)
// Seized, so macOS doesn't also move the main cursor (the Magedok is a mouse to it).
var opened = IOHIDManagerOpen(manager, IOOptionBits(kIOHIDOptionsTypeSeizeDevice))
if opened != kIOReturnSuccess { opened = IOHIDManagerOpen(manager, IOOptionBits(kIOHIDOptionsTypeNone)) }
guard opened == kIOReturnSuccess else {
    print(String(format: "Can't open the touch controllers (0x%08x). Allow Input Monitoring in System Settings > Privacy & Security, then start this again.", UInt32(bitPattern: opened)))
    pult.send(["type": "blocked", "by": "input"])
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
