import Cocoa
import ApplicationServices
let pid = pid_t(Int(CommandLine.arguments[1])!)
let axApp = AXUIElementCreateApplication(pid)
func attr(_ el: AXUIElement, _ name: String) -> CFTypeRef? { var v: CFTypeRef?; AXUIElementCopyAttributeValue(el, name as CFString, &v); return v }
func findScroll(_ el: AXUIElement, _ depth: Int = 0) -> AXUIElement? {
    let role = attr(el, kAXRoleAttribute) as? String ?? ""
    if role == "AXScrollArea" { return el }
    if let kids = attr(el, kAXChildrenAttribute) as? [AXUIElement], depth < 12 { for k in kids { if let s = findScroll(k, depth+1) { return s } } }
    return nil
}
if let wins = attr(axApp, kAXWindowsAttribute) as? [AXUIElement], let w = wins.first, let s = findScroll(w) {
    // Try scrolling by setting scroll bar value
    if let bars = attr(s, kAXVerticalScrollBarAttribute) as? [AXUIElement], let bar = bars.first {
        var val: CFTypeRef?; AXUIElementCopyAttributeValue(bar, kAXValueAttribute as CFString, &val)
        print("SCROLLBAR_VAL=\(String(describing: val))")
        var writable: DarwinBoolean = false
        AXUIElementIsAttributeSettable(bar, kAXValueAttribute as CFString, &writable)
        print("SCROLLBAR_SETTABLE=\(writable.boolValue)")
        if writable.boolValue {
            let r = AXUIElementSetAttributeValue(bar, kAXValueAttribute as CFString, 0.8 as CFNumber)
            print("SET_RESULT=\(r.rawValue)")
        }
    } else { print("NO_SCROLLBAR") }
}
