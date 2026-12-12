import ApplicationServices
import Cocoa
import Foundation

// AXUIElement driver for the real Maestro Desktop Client GUI (TASK-I1.1-006).
// Read via AXUIElementCopyAttributeValue, actuate via AXUIElementPerformAction.
// No System Events, no CGEventPost.
//
// Usage:
//   axgui dump <pid> [maxDepth]
//   axgui find <pid> <needle>
//   axgui press <pid> <title>
//   axgui setvalue <pid> <needle> <value>
//   axgui focus <pid> <needle>
//   axgui scroll <pid> <fraction 0..1>
//   axgui scrollfind <pid> <needle> [maxTries]
//   axgui setsize <pid> <w> <h>
//   axgui winid <pid>
//   axgui front <pid>

func esc(_ s: String) -> String {
    var out = ""
    for ch in s {
        switch ch {
        case "\n": out += "\\n"
        case "\r": out += "\\r"
        case "\t": out += "\\t"
        default: out.append(ch)
        }
    }
    return out
}

func str(_ v: CFTypeRef?) -> String {
    guard let v else { return "" }
    if let s = v as? String { return s }
    if let a = v as? [String] { return a.joined(separator: "|") }
    if let n = v as? NSNumber { return n.stringValue }
    return "\(v)"
}

func attr(_ e: AXUIElement, _ name: String) -> String {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, name as CFString, &v)
    return r == .success ? str(v) : ""
}

func attrRaw(_ e: AXUIElement, _ name: String) -> CFTypeRef? {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, name as CFString, &v)
    return r == .success ? v : nil
}

func actions(_ e: AXUIElement) -> [String] {
    guard let arr = attrRaw(e, "AXActions") as? [String] else { return [] }
    return arr
}

func children(_ e: AXUIElement) -> [AXUIElement] {
    guard let arr = attrRaw(e, kAXChildrenAttribute) as? [AXUIElement] else { return [] }
    return arr
}

func walk(_ e: AXUIElement, _ depth: Int, _ max: Int, _ out: inout [String]) {
    if depth > max { return }
    let pad = String(repeating: " ", count: depth * 2)
    out.append("\(pad)\(attr(e, kAXRoleAttribute)) T=[\(esc(attr(e, kAXTitleAttribute)))] D=[\(esc(attr(e, kAXDescriptionAttribute)))] V=[\(esc(attr(e, kAXValueAttribute)))] H=[\(esc(attr(e, kAXHelpAttribute)))] ID=[\(esc(attr(e, kAXIdentifierAttribute)))] A=[\(actions(e).joined(separator: ","))]")
    for c in children(e) { walk(c, depth + 1, max, &out) }
}

func app(_ pid: Int32) -> AXUIElement { AXUIElementCreateApplication(pid) }

func windows(_ pid: Int32) -> [AXUIElement] {
    guard let arr = attrRaw(app(pid), kAXWindowsAttribute) as? [AXUIElement] else { return [] }
    return arr
}

func all(_ pid: Int32, max: Int = 60) -> [AXUIElement] {
    var out: [AXUIElement] = []
    func rec(_ e: AXUIElement, _ d: Int) {
        if d > max { return }
        out.append(e)
        for c in children(e) { rec(c, d + 1) }
    }
    for w in windows(pid) { rec(w, 0) }
    return out
}

func textOf(_ e: AXUIElement) -> String {
    [attr(e, kAXTitleAttribute), attr(e, kAXDescriptionAttribute),
     attr(e, kAXValueAttribute), attr(e, kAXHelpAttribute),
     attr(e, kAXIdentifierAttribute)].joined(separator: "\u{1}")
}

func matches(_ e: AXUIElement, _ needle: String) -> Bool {
    textOf(e).contains(needle)
}

func contentScroll(_ pid: Int32) -> AXUIElement? {
    for e in all(pid) where attr(e, kAXRoleAttribute) == "AXScrollArea" {
        if let kids = attrRaw(e, kAXChildrenAttribute) as? [AXUIElement],
           kids.contains(where: { attr($0, kAXRoleAttribute) == "AXWebArea" }) {
            return e
        }
    }
    for e in all(pid) where attr(e, kAXRoleAttribute) == "AXScrollArea" { return e }
    return nil
}

func scrollBar(_ area: AXUIElement) -> AXUIElement? {
    if let bars = attrRaw(area, kAXVerticalScrollBarAttribute) as? [AXUIElement], let b = bars.first {
        return b
    }
    // WKWebView keeps the scroller outside the AXScrollArea in this shell.
    for e in all(Int32(ProcessInfo.processInfo.processIdentifier)) where false { _ = e }
    return nil
}

func findScrollBar(_ pid: Int32) -> AXUIElement? {
    for e in all(pid) where attr(e, kAXRoleAttribute) == "AXScrollBar" { return e }
    return nil
}

func scrollTo(_ pid: Int32, _ fraction: Double) -> String {
    guard let area = contentScroll(pid) else { return "NO_SCROLL_AREA" }
    guard let bar = findScrollBar(pid) else { return "NO_SCROLLBAR" }
    var writable: DarwinBoolean = false
    AXUIElementIsAttributeSettable(bar, kAXValueAttribute as CFString, &writable)
    if writable.boolValue {
        let r = AXUIElementSetAttributeValue(bar, kAXValueAttribute as CFString, fraction as CFNumber)
        if r == .success { return "SET_OK \(fraction)" }
        return "SET_FAIL \(r.rawValue)"
    }
    // Fallback: page-wise scroll actions on the scroll area.
    let up = fraction < 0.5
    let action = up ? "AXScrollUpByPage" : "AXScrollDownByPage"
    let steps = Int((fraction * 20).rounded())
    for _ in 0..<max(1, steps) {
        _ = AXUIElementPerformAction(area, action as CFString)
    }
    return "ACTION \(action) x\(max(1, steps))"
}

func visible(_ pid: Int32, _ needle: String) -> Bool {
    all(pid).contains { matches($0, needle) }
}

let args = CommandLine.arguments
guard args.count >= 3, let pid = Int32(args[2]) else {
    print("usage: axgui <cmd> <pid> [args]"); exit(2)
}
let cmd = args[1]

switch cmd {
case "dump":
    let max = args.count >= 4 ? Int(args[3]) ?? 60 : 60
    var out: [String] = []
    for w in windows(pid) { walk(w, 0, max, &out) }
    print(out.joined(separator: "\n"))
case "find":
    guard args.count >= 4 else { exit(2) }
    for e in all(pid) where matches(e, args[3]) {
        print("\(attr(e, kAXRoleAttribute)) T=[\(esc(attr(e, kAXTitleAttribute)))] D=[\(esc(attr(e, kAXDescriptionAttribute)))] V=[\(esc(attr(e, kAXValueAttribute)))] A=[\(actions(e).joined(separator: ","))]")
    }
case "press":
    guard args.count >= 4 else { exit(2) }
    let needle = args[3]
    var found = 0, ok = 0
    for e in all(pid) {
        guard attr(e, kAXTitleAttribute) == needle || attr(e, kAXDescriptionAttribute) == needle else { continue }
        found += 1
        let r = AXUIElementPerformAction(e, kAXPressAction as CFString)
        if r == .success { ok += 1 }
        print("PRESS[\(needle)] role=\(attr(e, kAXRoleAttribute)) result=\(r.rawValue)")
    }
    if found == 0 { print("ELEMENT_NOT_FOUND: \(needle)"); exit(3) }
    exit(ok > 0 ? 0 : 1)
case "setvalue":
    guard args.count >= 5 else { exit(2) }
    let needle = args[3], value = args[4]
    var found = 0, ok = 0
    for e in all(pid) where attr(e, kAXDescriptionAttribute) == needle || attr(e, kAXTitleAttribute) == needle {
        found += 1
        let r = AXUIElementSetAttributeValue(e, kAXValueAttribute as CFString, value as CFString)
        print("SETVALUE[\(needle)] role=\(attr(e, kAXRoleAttribute)) result=\(r.rawValue) readback=[\(esc(attr(e, kAXValueAttribute)))]")
        if r == .success { ok += 1 }
    }
    if found == 0 { print("ELEMENT_NOT_FOUND: \(needle)"); exit(3) }
    exit(ok > 0 ? 0 : 1)
case "focus":
    guard args.count >= 4 else { exit(2) }
    var ok = 0
    for e in all(pid) where attr(e, kAXDescriptionAttribute) == args[3] || attr(e, kAXTitleAttribute) == args[3] {
        let r = AXUIElementSetAttributeValue(e, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        print("FOCUS[\(args[3])] result=\(r.rawValue)")
        if r == .success { ok += 1 }
    }
    exit(ok > 0 ? 0 : 1)
case "settext":
    // Replace the whole content through the text-editing AX attributes
    // (AXSelectedTextRange + AXSelectedText), so the web input handler runs.
    guard args.count >= 5 else { exit(2) }
    var hit = 0
    for e in all(pid) where attr(e, kAXDescriptionAttribute) == args[3] || attr(e, kAXTitleAttribute) == args[3] {
        _ = AXUIElementSetAttributeValue(e, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        usleep(60_000)
        var len = 0
        if let n = attrRaw(e, "AXNumberOfCharacters") as? NSNumber { len = n.intValue }
        var range = CFRange(location: 0, length: len)
        if let rv = AXValueCreate(.cfRange, &range) {
            _ = AXUIElementSetAttributeValue(e, "AXSelectedTextRange" as CFString, rv)
        }
        usleep(40_000)
        let r = AXUIElementSetAttributeValue(e, "AXSelectedText" as CFString, args[4] as CFString)
        usleep(120_000)
        print("SETTEXT[\(args[3])]=\(args[4]) len=\(len) result=\(r.rawValue) readback=[\(esc(attr(e, kAXValueAttribute)))]")
        if r == .success { hit += 1 }
    }
    exit(hit > 0 ? 0 : 3)
case "valuedesc":
    guard args.count >= 4 else { exit(2) }
    for e in all(pid) where attr(e, kAXDescriptionAttribute) == args[3] || attr(e, kAXTitleAttribute) == args[3] {
        print("VALUE[\(args[3])]=[\(esc(attr(e, kAXValueAttribute)))] focused=[\(esc(attr(e, kAXFocusedAttribute)))]")
    }
case "rect":
    guard args.count >= 4 else { exit(2) }
    for e in all(pid) where attr(e, kAXTitleAttribute) == args[3] || attr(e, kAXDescriptionAttribute) == args[3] {
        var p = CGPoint.zero, s = CGSize.zero
        if let pv = attrRaw(e, kAXPositionAttribute) { AXValueGetValue(pv as! AXValue, .cgPoint, &p) }
        if let sv = attrRaw(e, kAXSizeAttribute) { AXValueGetValue(sv as! AXValue, .cgSize, &s) }
        print("RECT role=\(attr(e, kAXRoleAttribute)) x=\(Int(p.x)) y=\(Int(p.y)) w=\(Int(s.width)) h=\(Int(s.height))")
        exit(0)
    }
    print("NOT_FOUND \(args[3])")
    exit(4)
case "into":
    guard args.count >= 4 else { exit(2) }
    var done = 0
    for e in all(pid) where attr(e, kAXTitleAttribute) == args[3] || attr(e, kAXDescriptionAttribute) == args[3] {
        let shown = actions(e)
        let r = AXUIElementPerformAction(e, "AXScrollToVisible" as CFString)
        print("INTO[\(args[3])] role=\(attr(e, kAXRoleAttribute)) actions=\(shown) result=\(r.rawValue)")
        if r == .success { done += 1 }
    }
    exit(done > 0 ? 0 : 4)
case "intoval":
    // Scroll a table header cell / raw block into view by its value.
    guard args.count >= 4 else { exit(2) }
    var done = 0
    for e in all(pid) where attr(e, kAXValueAttribute) == args[3] {
        let r = AXUIElementPerformAction(e, "AXScrollToVisible" as CFString)
        print("INTOVAL[\(args[3])] role=\(attr(e, kAXRoleAttribute)) result=\(r.rawValue)")
        if r == .success { done += 1 }
    }
    exit(done > 0 ? 0 : 4)
case "page":
    guard args.count >= 4 else { exit(2) }
    let n = Int(args[3]) ?? 1
    let up = n < 0
    let names = up ? ["AXScrollUpByPage", "AXScrollUp"] : ["AXScrollDownByPage", "AXScrollDown"]
    var performed = 0
    for _ in 0..<abs(n) {
        var hit = false
        for e in all(pid) where attr(e, kAXRoleAttribute) == "AXWebArea" || attr(e, kAXRoleAttribute) == "AXScrollArea" {
            for action in names {
                let r = AXUIElementPerformAction(e, action as CFString)
                if r == .success { hit = true; performed += 1; break }
            }
            if hit { break }
        }
        if !hit { print("NO_SCROLL_ACTION up=\(up)"); exit(5) }
        usleep(150_000)
    }
    print("PAGED \(performed) up=\(up)")
case "scrollto":
    guard args.count >= 4, let f = Double(args[3]) else { exit(2) }
    // Try every scroll-capable element and report which one accepts the write.
    for e in all(pid) {
        let role = attr(e, kAXRoleAttribute)
        guard role == "AXScrollArea" || role == "AXScrollBar" || role == "AXWebArea" else { continue }
        var set = DarwinBoolean(false)
        AXUIElementIsAttributeSettable(e, kAXValueAttribute as CFString, &set)
        if set.boolValue {
            let r = AXUIElementSetAttributeValue(e, kAXValueAttribute as CFString, f as CFNumber)
            print("WRITE role=\(role) result=\(r.rawValue) now=[\(attr(e, kAXValueAttribute))]")
        }
    }
case "scroll":
    guard args.count >= 4, let f = Double(args[3]) else { exit(2) }
    print(scrollTo(pid, f))
case "scrollfind":
    guard args.count >= 4 else { exit(2) }
    let needle = args[3]
    let maxTries = args.count >= 5 ? Int(args[4]) ?? 14 : 14
    if visible(pid, needle) { print("ALREADY_VISIBLE \(needle)"); exit(0) }
    for step in 0...maxTries {
        let f = Double(step) / Double(maxTries)
        let r = scrollTo(pid, f)
        usleep(220_000)
        if visible(pid, needle) {
            print("FOUND \(needle) at fraction \(f) (\(r))")
            exit(0)
        }
    }
    print("NOT_FOUND \(needle)")
    exit(4)
case "setsize":
    guard args.count >= 5, let w = Double(args[3]), let h = Double(args[4]) else { exit(2) }
    var ok = 0
    for win in windows(pid) {
        var size = CGSize(width: w, height: h)
        let v = AXValueCreate(.cgSize, &size)!
        let r = AXUIElementSetAttributeValue(win, kAXSizeAttribute as CFString, v)
        print("SETSIZE \(w)x\(h) result=\(r.rawValue) now=\(attr(win, kAXSizeAttribute))")
        var pos = CGPoint(x: 0, y: 40)
        let pv = AXValueCreate(.cgPoint, &pos)!
        _ = AXUIElementSetAttributeValue(win, kAXPositionAttribute as CFString, pv)
        if r == .success { ok += 1 }
    }
    exit(ok > 0 ? 0 : 1)
case "winid":
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    for w in list {
        guard let owner = w[kCGWindowOwnerPID as String] as? Int, owner == Int(pid),
              let num = w[kCGWindowNumber as String] as? Int else { continue }
        print("WINDOW_ID \(num) bounds=\(w[kCGWindowBounds as String] ?? "")")
    }
case "front":
    let r = AXUIElementSetAttributeValue(app(pid), kAXFrontmostAttribute as CFString, kCFBooleanTrue)
    print("FRONT result=\(r.rawValue)")
    exit(r == .success ? 0 : 1)
case "menubar":
    // Dump the application menu bar (AXMenuBar -> AXMenuBarItem -> AXMenu -> AXMenuItem).
    guard let barAny = attrRaw(app(pid), kAXMenuBarAttribute) else {
        print("NO_MENU_BAR"); exit(4)
    }
    let bar = barAny as! AXUIElement
    func rec(_ e: AXUIElement, _ d: Int) {
        let pad = String(repeating: "  ", count: d)
        print("\(pad)\(attr(e, kAXRoleAttribute)) T=[\(attr(e, kAXTitleAttribute))] A=[\(actions(e).joined(separator: ","))]")
        if d >= 4 { return }
        for c in children(e) { rec(c, d + 1) }
    }
    rec(bar, 0)
case "menu":
    // Press a menu item by its title (AXPress on AXMenuItem -> responder chain
    // command, e.g. Edit > Paste / Select All inside the focused WKWebView).
    guard args.count >= 4 else { exit(2) }
    guard let barAny = attrRaw(app(pid), kAXMenuBarAttribute) else {
        print("NO_MENU_BAR"); exit(4)
    }
    let bar = barAny as! AXUIElement
    var hits = 0, done = 0
    func rec(_ e: AXUIElement, _ d: Int) {
        if d > 5 { return }
        let role = attr(e, kAXRoleAttribute)
        if role == "AXMenuItem" || role == "AXMenuBarItem" {
            if attr(e, kAXTitleAttribute) == args[3] {
                hits += 1
                let r = AXUIElementPerformAction(e, kAXPressAction as CFString)
                print("MENU[\(args[3])] role=\(role) result=\(r.rawValue)")
                if r == .success { done += 1 }
            }
        }
        for c in children(e) { rec(c, d + 1) }
    }
    rec(bar, 0)
    if hits == 0 { print("MENU_ITEM_NOT_FOUND: \(args[3])"); exit(3) }
    exit(done > 0 ? 0 : 1)
case "increment":
    // AXIncrement / AXDecrement on a stepper-capable control.
    guard args.count >= 4 else { exit(2) }
    let act = args[3] == "down" ? "AXDecrement" : "AXIncrement"
    var hits = 0, done = 0
    for e in all(pid) {
        let t = textOf(e)
        guard t.contains(args.count >= 5 ? args[4] : "") else { continue }
        var set = DarwinBoolean(false)
        _ = AXUIElementIsAttributeSettable(e, "AXValue" as CFString, &set)
        let r = AXUIElementPerformAction(e, act as CFString)
        if r != .actionUnsupported {
            hits += 1
            print("\(act) role=\(attr(e, kAXRoleAttribute)) result=\(r.rawValue) value=[\(esc(attr(e, kAXValueAttribute)))]")
            if r == .success { done += 1 }
        }
    }
    print("increment hits=\(hits) done=\(done)")
    exit(done > 0 ? 0 : 1)
case "setpress":
    // Write AXValue then press the named button, in one process, with the
    // smallest possible gap, so a controlled React input cannot revert first.
    guard args.count >= 6, let gap = UInt32(args[5]) else { exit(2) }
    let field = args[3], value = args[4]
    var wrote = 0
    for e in all(pid) where attr(e, kAXDescriptionAttribute) == field || attr(e, kAXTitleAttribute) == field {
        _ = AXUIElementSetAttributeValue(e, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        let r = AXUIElementSetAttributeValue(e, kAXValueAttribute as CFString, value as CFString)
        print("SETPRESS[\(field)]=\(value) write=\(r.rawValue) readback=[\(esc(attr(e, kAXValueAttribute)))]")
        if r == .success { wrote += 1 }
    }
    usleep(gap * 1000)
    var pressed = 0
    for e in all(pid) where attr(e, kAXTitleAttribute) == args[5] || attr(e, kAXDescriptionAttribute) == args[5] {
        let r = AXUIElementPerformAction(e, kAXPressAction as CFString)
        print("SETPRESS press[\(args[5])] result=\(r.rawValue)")
        if r == .success { pressed += 1 }
    }
    guard wrote > 0 else { print("FIELD_NOT_FOUND: \(field)"); exit(3) }
    guard pressed > 0 else { print("BUTTON_NOT_FOUND: \(args[5])"); exit(4) }
    exit(0)
default:
    print("unknown cmd \(cmd)"); exit(2)
}
