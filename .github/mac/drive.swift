import AppKit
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
/// La ventana principal de un proceso, sin permiso de accesibilidad.
func bounds(_ pid: Int) -> CGRect? {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    let own = all.filter { ($0[kCGWindowOwnerPID as String] as? Int) == pid }
    return own.compactMap { CGRect(dictionaryRepresentation: $0[kCGWindowBounds as String] as! CFDictionary) }.max { $0.width * $0.height < $1.width * $1.height }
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
    case "front":
        // Pone la app delante y dice dónde está su ventana.
        f = []
        let pid = Int(line[1])!
        for _ in 0..<40 {
            NSRunningApplication(processIdentifier: pid_t(pid))?.activate(options: [.activateIgnoringOtherApps])
            usleep(400000)
            guard let b = bounds(pid) else { continue }
            let p = CGPoint(x: b.midX, y: b.minY + 12)
            for t in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
                post(CGEvent(mouseEventSource: source, mouseType: t, mouseCursorPosition: p, mouseButton: .left))
            }
            usleep(600000)
            RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
            let ask = Process(); let answer = Pipe()
            ask.launchPath = "/bin/sh"; ask.arguments = ["-c", "lsappinfo info -only pid $(lsappinfo front)"]; ask.standardOutput = answer
            ask.launch(); ask.waitUntilExit()
            let front = String(data: answer.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
            if front.contains("=\(pid)\n") || front.hasSuffix("=\(pid)") {
                print("\(Int(b.minX)) \(Int(b.minY)) \(Int(b.width)) \(Int(b.height))")
                exit(0)
            }
            FileHandle.standardError.write("delante: \(front)\n".data(using: .utf8)!)
        }
        exit(1)
    default: break
    }
    usleep(150000)
}
