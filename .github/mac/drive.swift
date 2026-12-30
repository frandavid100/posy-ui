import CoreGraphics
import Foundation
// drive.swift key <code> [cmd|ctrl|alt|shift...]  |  click x y [mods]  |  wheel x y dy [mods]
let args = Array(CommandLine.arguments.dropFirst())
func flags(_ names: ArraySlice<String>) -> CGEventFlags {
    var f: CGEventFlags = []
    if names.contains("cmd") { f.insert(.maskCommand) }
    if names.contains("ctrl") { f.insert(.maskControl) }
    if names.contains("alt") { f.insert(.maskAlternate) }
    if names.contains("shift") { f.insert(.maskShift) }
    return f
}
let source = CGEventSource(stateID: .hidSystemState)
func post(_ e: CGEvent?) { e?.post(tap: .cghidEventTap); usleep(60000) }
for line in args.map({ $0.split(separator: " ").map(String.init) }) {
    let f: CGEventFlags
    switch line[0] {
    case "key":
        f = flags(line[2...])
        for down in [true, false] {
            let e = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(UInt16(line[1])!), keyDown: down)
            e?.flags = f
            post(e)
        }
    case "click":
        f = flags(line[3...])
        let p = CGPoint(x: Double(line[1])!, y: Double(line[2])!)
        post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left))
        for t in [CGEventType.leftMouseDown, .leftMouseUp] {
            let e = CGEvent(mouseEventSource: source, mouseType: t, mouseCursorPosition: p, mouseButton: .left)
            e?.flags = f
            post(e)
        }
    case "wheel":
        f = flags(line[4...])
        let p = CGPoint(x: Double(line[1])!, y: Double(line[2])!)
        post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left))
        let e = CGEvent(scrollWheelEvent2Source: source, units: .line, wheelCount: 1, wheel1: Int32(line[3])!, wheel2: 0, wheel3: 0)
        e?.flags = f
        post(e)
    default: break
    }
    usleep(150000)
}
