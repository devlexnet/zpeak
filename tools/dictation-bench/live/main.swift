// Live mode of the Dictation benchmark: measures a real dictation app (Zpeak, Wispr Flow, Apple
// Dictation, …) end to end. For each clip it opens its own text window, presses the app's Hotkey,
// plays the clip into a virtual microphone the app listens to, presses or lets go of the Hotkey at
// the end, and watches the window until the text stops changing. Prints one JSON line per clip:
// {"id", "system", "hypothesis", "audio_s", "after_end_ms", "first_text_ms"}.
//
//   dictation-live <system name> <hotkey, e.g. ctrl+alt+s> <hold|toggle> <output device> <wav>...
//
// Needs: the device (BlackHole 2ch) chosen as the app's microphone, and Accessibility for the
// terminal that runs this, to press the Hotkey. See ../README.md.
import AppKit
import AVFoundation
import CoreAudio
import Foundation

func fail(_ message: String) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(1)
}

let args = CommandLine.arguments
guard args.count >= 6 else { fail("Usage: dictation-live <system> <hotkey> <hold|toggle> <device> <wav>...") }
let (system, hotkey, mode, deviceName, files) = (args[1], args[2], args[3], args[4], Array(args[5...]))
guard mode == "hold" || mode == "toggle" else { fail("Mode must be hold or toggle") }

/// Seconds without a change in the text before a clip counts as finished, and the most to wait.
let settle = 3.0
let timeout = 30.0
/// Time for the app to open its microphone after the Hotkey, before the clip plays.
let leadIn = 0.8

// MARK: Hotkey

let keyCodes: [String: CGKeyCode] = [
    "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12,
    "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23,
    "9": 25, "7": 26, "8": 28, "0": 29, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40,
    "n": 45, "m": 46, "space": 49, "f5": 96, "f6": 97, "f7": 98, "f3": 99, "f8": 100, "f9": 101,
    "f11": 103, "f13": 105, "f14": 107, "f10": 109, "f12": 111, "f15": 113, "f4": 118, "f2": 120, "f1": 122,
    "fn": 63, "rightcmd": 54, "rightoption": 61, "rightctrl": 62,
]
let modifierFlags: [String: CGEventFlags] = [
    "ctrl": .maskControl, "control": .maskControl, "alt": .maskAlternate, "option": .maskAlternate,
    "cmd": .maskCommand, "command": .maskCommand, "shift": .maskShift,
]
let parts = hotkey.lowercased().split(separator: "+").map(String.init)
guard let keyName = parts.last, let key = keyCodes[keyName] else { fail("Unknown key in \(hotkey)") }
let flags = parts.dropLast().reduce(CGEventFlags()) { all, name in
    guard let flag = modifierFlags[name] else { fail("Unknown modifier \(name) in \(hotkey)") }
    return all.union(flag)
}
/// Keys that are modifiers on their own (fn, right ⌘…) are sent as flag changes.
let modifierKey: CGEventFlags? = [
    "fn": .maskSecondaryFn, "rightcmd": .maskCommand, "rightoption": .maskAlternate, "rightctrl": .maskControl,
][keyName]

func post(down: Bool) {
    let source = CGEventSource(stateID: .hidSystemState)
    let event: CGEvent?
    if let modifierKey {
        event = CGEvent(source: source)
        event?.type = .flagsChanged
        event?.setIntegerValueField(.keyboardEventKeycode, value: Int64(key))
        event?.flags = down ? flags.union(modifierKey) : flags
    } else {
        event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)
        event?.flags = flags
    }
    event?.post(tap: .cghidEventTap)
}

func press() {
    post(down: true)
    Thread.sleep(forTimeInterval: 0.05)
    post(down: false)
}

// MARK: Playback into the virtual microphone

func device(named name: String) -> AudioDeviceID? {
    var address = AudioObjectPropertyAddress(
        mSelector: kAudioHardwarePropertyDevices, mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain)
    var size: UInt32 = 0
    AudioObjectGetPropertyDataSize(AudioObjectID(kAudioObjectSystemObject), &address, 0, nil, &size)
    var ids = [AudioDeviceID](repeating: 0, count: Int(size) / MemoryLayout<AudioDeviceID>.size)
    AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &address, 0, nil, &size, &ids)
    for id in ids {
        var nameAddress = AudioObjectPropertyAddress(
            mSelector: kAudioObjectPropertyName, mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain)
        var cfName: Unmanaged<CFString>?
        var nameSize = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        if AudioObjectGetPropertyData(id, &nameAddress, 0, nil, &nameSize, &cfName) == noErr,
           let found = cfName?.takeRetainedValue() as String?, found == name {
            return id
        }
    }
    return nil
}

guard let output = device(named: deviceName) else {
    fail("No audio device named \"\(deviceName)\". Install BlackHole 2ch (brew install blackhole-2ch) and choose it as the app's microphone.")
}
let engine = AVAudioEngine()
let player = AVAudioPlayerNode()
engine.attach(player)
var outputID = output
guard let unit = engine.outputNode.audioUnit,
      AudioUnitSetProperty(unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &outputID,
                           UInt32(MemoryLayout<AudioDeviceID>.size)) == noErr
else { fail("Couldn't play into \(deviceName)") }

/// Plays the file and returns once it has been heard to its end.
func play(_ file: AVAudioFile) {
    engine.disconnectNodeOutput(player)
    engine.connect(player, to: engine.mainMixerNode, format: file.processingFormat)
    if !engine.isRunning { try! engine.start() }
    let done = DispatchSemaphore(value: 0)
    player.scheduleFile(file, at: nil, completionCallbackType: .dataPlayedBack) { _ in done.signal() }
    player.play()
    done.wait()
    player.stop()
}

// MARK: The text window

final class Window: NSObject {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 640, height: 360),
                          styleMask: [.titled], backing: .buffered, defer: false)
    let text = NSTextView(frame: NSRect(x: 0, y: 0, width: 640, height: 360))
    var changes: [Date] = []
    var firstText: Date?
    var seen = ""

    override init() {
        super.init()
        text.font = .systemFont(ofSize: 16)
        text.isRichText = false
        window.title = "Dictation benchmark: \(system)"
        window.contentView = text
        window.center()
        // Checked every 20 ms rather than through the text view's delegate, which misses text an
        // app inserts through Accessibility.
        Timer.scheduledTimer(withTimeInterval: 0.02, repeats: true) { [unowned self] _ in
            guard text.string != seen else { return }
            seen = text.string
            changes.append(Date())
            if firstText == nil, !seen.isEmpty { firstText = Date() }
        }
    }

    func reset() {
        text.string = ""
        seen = ""
        changes = []
        firstText = nil
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(text)
    }
}

func emit(_ fields: [String: Any]) {
    let data = try! JSONSerialization.data(withJSONObject: fields, options: [.sortedKeys])
    print(String(data: data, encoding: .utf8)!)
    fflush(stdout)
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let view = Window()

func onMain<T>(_ work: () -> T) -> T { DispatchQueue.main.sync(execute: work) }

DispatchQueue.global().async {
    for path in files {
        let url = URL(fileURLWithPath: path)
        guard let file = try? AVAudioFile(forReading: url) else { fail("Can't read \(path)") }
        let seconds = Double(file.length) / file.processingFormat.sampleRate
        onMain { view.reset() }
        Thread.sleep(forTimeInterval: 0.5)
        if mode == "hold" { post(down: true) } else { press() }
        Thread.sleep(forTimeInterval: leadIn)
        let started = Date()
        play(file)
        let ended = Date()
        if mode == "hold" { post(down: false) } else { press() }
        // Finished once the text hasn't changed for `settle` seconds, counted from the end of the
        // clip or the last change, whichever is later.
        while true {
            Thread.sleep(forTimeInterval: 0.05)
            let last = onMain { view.changes.last } ?? ended
            let now = Date()
            if now.timeIntervalSince(max(last, ended)) >= settle || now.timeIntervalSince(ended) >= timeout { break }
        }
        let (text, last, first) = onMain { (view.text.string, view.changes.last, view.firstText) }
        var line: [String: Any] = [
            "id": url.deletingPathExtension().lastPathComponent, "system": "\(system) (live)",
            "hypothesis": text.trimmingCharacters(in: .whitespacesAndNewlines), "audio_s": seconds,
        ]
        if let last, !text.isEmpty { line["after_end_ms"] = max(0, last.timeIntervalSince(ended)) * 1000 }
        if let first { line["first_text_ms"] = first.timeIntervalSince(started) * 1000 }
        emit(line)
        Thread.sleep(forTimeInterval: 1.0)
    }
    exit(0)
}
app.run()
