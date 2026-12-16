// Touch driver for the iiyama ProLite T2234 (eGalax EXC7910) on macOS, which
// has none of its own. One finger acts as the left mouse button: tap = click,
// slide = drag. Further fingers are ignored. Follows the display when it is
// moved, or rotated to 0 or 180 degrees.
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

var finger: UInt8?  // contact id that holds the mouse button
var last = CGPoint.zero
var lastDownAt = 0.0, lastDownPoint = CGPoint.zero, clicks: Int64 = 1

func post(_ type: CGEventType, _ p: CGPoint) {
    if printOnly { return }
    let e = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: .left)
    if type != .mouseMoved { e?.setIntegerValueField(.mouseEventClickState, value: clicks) }
    e?.post(tap: .cghidEventTap)
}

func down(_ id: UInt8, _ p: CGPoint) {
    let now = ProcessInfo.processInfo.systemUptime
    let near = hypot(p.x - lastDownPoint.x, p.y - lastDownPoint.y) < 25
    clicks = near && now - lastDownAt < NSEvent.doubleClickInterval ? clicks + 1 : 1
    lastDownAt = now
    lastDownPoint = p
    finger = id
    last = p
    post(.mouseMoved, p)
    post(.leftMouseDown, p)
}

func up() {
    guard finger != nil else { return }
    finger = nil
    post(.leftMouseUp, last)
    print("up    \(Int(last.x)),\(Int(last.y))")
}

/// Report 6: id, contact count, then 8 bytes per finger:
/// tip (bit 0), contact id, X and Y (16 bit little endian), 2 unused.
func handle(_ r: UnsafeBufferPointer<UInt8>) {
    guard r.count >= 10, r[0] == 6 else { return }
    for o in stride(from: 2, through: r.count - 8, by: 8) {
        let tip = r[o] & 1 == 1, id = r[o + 1]
        if !tip {
            if finger == id { up() }
            continue
        }
        let x = Int(r[o + 2]) | Int(r[o + 3]) << 8, y = Int(r[o + 4]) | Int(r[o + 5]) << 8
        guard let p = screenPoint(x, y) else { continue }
        if finger == nil {
            print("down  \(Int(p.x)),\(Int(p.y))  panel \(x),\(y)  finger \(id)")
            down(id, p)
        } else if finger == id, p != last {
            last = p
            post(.leftMouseDragged, p)
        }
    }
}

if !printOnly, !CGPreflightPostEventAccess() {
    CGRequestPostEventAccess()
    print("Waiting for permission: System Settings > Privacy & Security > Accessibility")
    while !AXIsProcessTrusted() { sleep(2) }
}

let manager = IOHIDManagerCreate(kCFAllocatorDefault, IOOptionBits(kIOHIDOptionsTypeNone))
IOHIDManagerSetDeviceMatching(manager, [kIOHIDVendorIDKey: usbVendor, kIOHIDProductIDKey: usbProduct] as CFDictionary)
IOHIDManagerRegisterDeviceMatchingCallback(manager, { _, _, _, _ in print("touch controller connected") }, nil)
IOHIDManagerRegisterDeviceRemovalCallback(manager, { _, _, _, _ in up(); print("touch controller gone") }, nil)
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
    s.setEventHandler { up(); exit(0) }
    s.resume()
    return s
}
print(printOnly ? "printing touches" : "touch running, Ctrl+C stops it")
CFRunLoopRun()
