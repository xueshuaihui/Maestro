import Cocoa

let keySource = CGEventSource(stateID: .hidSystemState)

func activateApp(_ pid: Int32) {
    if let running = NSRunningApplication(processIdentifier: pid) {
        _ = running.activate(options: [.activateAllWindows])
    }
}

func postKey(_ code: CGKeyCode, _ down: Bool) {
    guard let e = CGEvent(keyboardEventSource: keySource, virtualKey: code, keyDown: down) else { return }
    e.flags = []
    e.post(tap: .cghidEventTap)
}

let args = CommandLine.arguments
guard args.count >= 2 else { exit(2) }
switch args[1] {
case "activate":
    guard args.count >= 3, let pid = Int32(args[2]) else { exit(2) }
    activateApp(pid)
    usleep(200_000)
    print("ACTIVATED")
case "type":
    guard args.count >= 3 else { exit(2) }
    let text = args[2]
    var uni = Array(text.utf16)
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: false) else { exit(1) }
    down.flags = []
    up.flags = []
    down.keyboardSetUnicodeString(stringLength: uni.count, unicodeString: &uni)
    up.keyboardSetUnicodeString(stringLength: uni.count, unicodeString: &uni)
    down.post(tap: .cghidEventTap)
    usleep(3_000)
    up.post(tap: .cghidEventTap)
case "key":
    let map: [String: CGKeyCode] = ["Return": 36, "Tab": 48, "Space": 49, "Escape": 53, "Down": 125, "Up": 126]
    guard args.count >= 3, let code = map[args[2]] else { exit(2) }
    postKey(code, true); usleep(3000); postKey(code, false)
case "shift-tab":
    // Shift+Tab: backward focus traversal for the dialog focus trap (REQ-V2-24).
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 48, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 48, keyDown: false) else { exit(1) }
    down.flags = .maskShift
    up.flags = .maskShift
    down.post(tap: .cghidEventTap)
    usleep(3000)
    up.post(tap: .cghidEventTap)
case "cmdreturn":
    // Cmd+Return: keyboard submit shortcut for the launch gate (⌘↵).
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 36, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 36, keyDown: false) else { exit(1) }
    down.flags = .maskCommand
    up.flags = .maskCommand
    down.post(tap: .cghidEventTap)
    usleep(3000)
    up.post(tap: .cghidEventTap)
case "selectall":
    // Cmd+A: select the focused field's current content before replacing it.
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: false) else { exit(1) }
    down.flags = .maskCommand
    up.flags = .maskCommand
    down.post(tap: .cghidEventTap)
    usleep(3000)
    up.post(tap: .cghidEventTap)
case "clear":
    // Clear the focused multi-line field: Cmd+A then Backspace, followed by
    // extra Backspaces so a swallowed Cmd+A (IME) still erases at the caret.
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: false) else { exit(1) }
    down.flags = .maskCommand
    up.flags = .maskCommand
    down.post(tap: .cghidEventTap)
    usleep(3000)
    up.post(tap: .cghidEventTap)
    usleep(40_000)
    for _ in 0..<120 {
        postKey(51, true); usleep(1500); postKey(51, false); usleep(1500)
    }
default:
    exit(2)
}
