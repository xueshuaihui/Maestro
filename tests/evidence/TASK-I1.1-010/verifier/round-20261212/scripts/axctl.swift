import ApplicationServices
import Foundation

// Minimal AXUIElement driver for the real Maestro Desktop Client GUI.
// Usage:
//   axctl dump <pid> [maxDepth]
//   axctl values <pid>
//   axctl find <pid> <needle>
//   axctl press <pid> <title>
//   axctl pressdesc <pid> <description>
//   axctl actions <pid> <title>
//   axctl setvalue <pid> <needle> <value>
//   axctl front <pid>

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
    return "\(v)"
}

func attr(_ e: AXUIElement, _ name: String) -> String {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, name as CFString, &v)
    return r == .success ? str(v) : ""
}

func actions(_ e: AXUIElement) -> [String] {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, "AXActions" as CFString, &v)
    guard r == .success, let arr = v as? [String] else { return [] }
    return arr
}

func children(_ e: AXUIElement) -> [AXUIElement] {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, kAXChildrenAttribute as CFString, &v)
    guard r == .success, let arr = v as? [AXUIElement] else { return [] }
    return arr
}

func walk(_ e: AXUIElement, _ depth: Int, _ max: Int, _ out: inout [String]) {
    if depth > max { return }
    let role = attr(e, kAXRoleAttribute)
    let title = attr(e, kAXTitleAttribute)
    let desc = attr(e, kAXDescriptionAttribute)
    let val = attr(e, kAXValueAttribute)
    let help = attr(e, kAXHelpAttribute)
    let ident = attr(e, kAXIdentifierAttribute)
    let acts = actions(e).joined(separator: ",")
    let pad = String(repeating: " ", count: depth * 2)
    out.append("\(pad)\(role) T=[\(esc(title))] D=[\(esc(desc))] V=[\(esc(val))] H=[\(esc(help))] ID=[\(esc(ident))] A=[\(acts)]")
    for c in children(e) { walk(c, depth + 1, max, &out) }
}

func appElement(_ pid: Int32) -> AXUIElement { AXUIElementCreateApplication(pid) }

func windows(_ pid: Int32) -> [AXUIElement] {
    let a = appElement(pid)
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(a, kAXWindowsAttribute as CFString, &v)
    guard r == .success, let arr = v as? [AXUIElement] else { return [] }
    return arr
}

func allElements(_ pid: Int32, max: Int = 40) -> [AXUIElement] {
    var out: [AXUIElement] = []
    func rec(_ e: AXUIElement, _ d: Int) {
        if d > max { return }
        out.append(e)
        for c in children(e) { rec(c, d + 1) }
    }
    for w in windows(pid) { rec(w, 0) }
    return out
}

func matches(_ e: AXUIElement, _ needle: String) -> Bool {
    let fields = [attr(e, kAXTitleAttribute), attr(e, kAXDescriptionAttribute),
                  attr(e, kAXValueAttribute), attr(e, kAXHelpAttribute), attr(e, kAXIdentifierAttribute)]
    return fields.contains { $0 == needle || ($0.contains(needle) && !needle.isEmpty) }
}

let args = CommandLine.arguments
guard args.count >= 3, let pid = Int32(args[2]) else {
    print("usage: axctl <cmd> <pid> [args]"); exit(2)
}
let cmd = args[1]
switch cmd {
case "dump":
    let max = args.count >= 4 ? Int(args[3]) ?? 40 : 40
    var out: [String] = []
    for w in windows(pid) { walk(w, 0, max, &out) }
    print(out.joined(separator: "\n"))
case "values":
    for e in allElements(pid) {
        let role = attr(e, kAXRoleAttribute)
        let val = attr(e, kAXValueAttribute)
        if !val.isEmpty { print("\(role) V=[\(esc(val))] H=[\(esc(attr(e, kAXHelpAttribute)))] T=[\(esc(attr(e, kAXTitleAttribute)))] D=[\(esc(attr(e, kAXDescriptionAttribute)))]") }
    }
case "find":
    guard args.count >= 4 else { exit(2) }
    let needle = args[3]
    for e in allElements(pid) where matches(e, needle) {
        print("\(attr(e, kAXRoleAttribute)) T=[\(attr(e, kAXTitleAttribute))] D=[\(attr(e, kAXDescriptionAttribute))] V=[\(attr(e, kAXValueAttribute))] H=[\(attr(e, kAXHelpAttribute))] A=[\(actions(e).joined(separator: ","))]")
    }
case "press", "pressdesc":
    guard args.count >= 4 else { exit(2) }
    let needle = args[3]
    let attrName = cmd == "press" ? kAXTitleAttribute : kAXDescriptionAttribute
    var found = 0, ok = 0
    for e in allElements(pid) {
        let v = attr(e, attrName)
        guard v == needle else { continue }
        found += 1
        let r = AXUIElementPerformAction(e, kAXPressAction as CFString)
        if r == .success { ok += 1 }
        print("PRESS[\(needle)] result=\(r.rawValue)")
    }
    if found == 0 { print("ELEMENT_NOT_FOUND: \(needle)"); exit(3) }
    exit(ok > 0 ? 0 : 1)
case "actions":
    guard args.count >= 4 else { exit(2) }
    let needle = args[3]
    for e in allElements(pid) where attr(e, kAXTitleAttribute) == needle {
        print("T=[\(needle)] A=[\(actions(e).joined(separator: ","))]")
    }
case "setvalue":
    guard args.count >= 5 else { exit(2) }
    let needle = args[3], value = args[4]
    var found = 0, ok = 0
    for e in allElements(pid) where attr(e, kAXTitleAttribute) == needle || attr(e, kAXDescriptionAttribute) == needle {
        found += 1
        let r = AXUIElementSetAttributeValue(e, kAXValueAttribute as CFString, value as CFString)
        if r == .success { ok += 1 }
        print("SETVALUE[\(needle)]=\(value) result=\(r.rawValue)")
    }
    if found == 0 { print("ELEMENT_NOT_FOUND: \(needle)"); exit(3) }
    exit(ok > 0 ? 0 : 1)
case "front":
    let r = AXUIElementSetAttributeValue(appElement(pid), kAXFrontmostAttribute as CFString, kCFBooleanTrue)
    print("FRONT result=\(r.rawValue)")
    exit(r == .success ? 0 : 1)
default:
    print("unknown cmd \(cmd)"); exit(2)
}
