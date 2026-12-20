import AppKit

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    AXUIElementCopyAttributeValue(element, name as CFString, &value)
    return value
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(1)
}

guard CommandLine.arguments.count == 2 else {
    fail("Supply the disposable BananaParity scratch place path")
}
let place = URL(fileURLWithPath: CommandLine.arguments[1]).standardizedFileURL
guard place.lastPathComponent.hasPrefix("BananaParity"), place.pathExtension == "rbxlx",
      place.pathComponents.contains("out"), let original = try? Data(contentsOf: place) else {
    fail("The scratch place must be a local BananaParity*.rbxlx file under out")
}
guard AXIsProcessTrusted(), CGDisplayIsBuiltin(CGMainDisplayID()) != 0,
      NSScreen.screens.count == 1 else {
    fail("Reload requires Accessibility access and a single built-in display")
}

let apps = NSRunningApplication.runningApplications(withBundleIdentifier: "com.Roblox.RobloxStudio")
guard apps.count == 1, let app = apps.first else { fail("Expected one Studio instance") }
app.activate(options: [.activateAllWindows])
Thread.sleep(forTimeInterval: 0.5)
let root = AXUIElementCreateApplication(app.processIdentifier)
let windows = attribute(root, "AXWindows") as? [AXUIElement] ?? []
guard windows.count == 1, let document = windows.first,
      attribute(document, "AXTitle") as? String == place.path + " - Roblox Studio",
      let close = attribute(document, "AXCloseButton") else {
    fail("Studio must be showing only the named scratch place")
}
guard AXUIElementPerformAction(close as! AXUIElement, kAXPressAction as CFString) == .success else {
    fail("Could not close the scratch place")
}

func studioExited() -> Bool {
    kill(app.processIdentifier, 0) == -1 && errno == ESRCH
}

for _ in 0..<150 {
    if studioExited() { break }
    Thread.sleep(forTimeInterval: 0.2)
}
guard studioExited() else {
    fail("Studio did not exit. Check the scratch place for a dialog before retrying.")
}
guard (try? Data(contentsOf: place)) == original else {
    fail("Scratch place contents changed during reload")
}
let open = Process()
open.executableURL = URL(fileURLWithPath: "/usr/bin/open")
open.arguments = ["-a", "/Applications/RobloxStudio.app", place.path]
try open.run()
open.waitUntilExit()
guard open.terminationStatus == 0 else { fail("Studio could not reopen the scratch place") }
