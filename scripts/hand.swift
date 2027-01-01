// A hand for the check on a Mac: hand move X Y | click X Y (X from the middle of the screen) | key CODE (with Control+Option) | esc
import CoreGraphics
import Foundation
let a = CommandLine.arguments, src = CGEventSource(stateID: .hidSystemState)
func mouse(_ t: CGEventType, _ p: CGPoint) { let e = CGEvent(mouseEventSource: src, mouseType: t, mouseCursorPosition: p, mouseButton: .left); e?.flags = []; if t != .mouseMoved { e?.setIntegerValueField(.mouseEventClickState, value: 1) }; e?.post(tap: .cghidEventTap); usleep(80_000) }
if a[1] == "key" || a[1] == "esc" {
    let code = a[1] == "esc" ? 53 : CGKeyCode(a[2])!
    for down in [true, false] { let e = CGEvent(keyboardEventSource: src, virtualKey: code, keyDown: down); if a[1] == "key" { e?.flags = [.maskControl, .maskAlternate] }; e?.post(tap: .cghidEventTap); usleep(60_000) }
} else {
    let p = CGPoint(x: CGDisplayBounds(CGMainDisplayID()).midX + Double(a[2])!, y: Double(a[3])!)
    for i in 1...6 { mouse(.mouseMoved, CGPoint(x: p.x + Double(6 - i) * 2, y: p.y)) }
    if a[1] == "click" { usleep(300_000); mouse(.leftMouseDown, p); mouse(.leftMouseUp, p) }
}
