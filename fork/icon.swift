// Makes the My Spaceman icon from upstream's compiled icon so the fork is easy to tell apart:
// the blue tiles turn orange, and sizes of 128 px and up get a "MY" badge.
//   swift fork/icon.swift fork/upstream-AppIcon.icns fork/AppIcon.icns
import AppKit
import CoreImage

let args = CommandLine.arguments
guard args.count == 3 else {
    FileHandle.standardError.write("usage: fork-icon.swift <source.icns> <output.icns>\n".data(using: .utf8)!)
    exit(2)
}
let source = URL(fileURLWithPath: args[1])
let output = URL(fileURLWithPath: args[2])
let work = FileManager.default.temporaryDirectory
    .appendingPathComponent("fork-icon-\(ProcessInfo.processInfo.processIdentifier)")
let iconset = work.appendingPathComponent("AppIcon.iconset")
try? FileManager.default.removeItem(at: work)
try FileManager.default.createDirectory(at: work, withIntermediateDirectories: true)
defer { try? FileManager.default.removeItem(at: work) }

func run(_ arguments: [String]) {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
    process.arguments = arguments
    try! process.run()
    process.waitUntilExit()
    guard process.terminationStatus == 0 else { exit(1) }
}

run(["-c", "iconset", "-o", iconset.path, source.path])

let context = CIContext()
let orange = NSColor(srgbRed: 0.95, green: 0.60, blue: 0.29, alpha: 1)  // #f2994a

for name in try FileManager.default.contentsOfDirectory(atPath: iconset.path) where name.hasSuffix(".png") {
    let url = iconset.appendingPathComponent(name)
    guard let input = CIImage(contentsOf: url) else { continue }
    let hue = CIFilter(name: "CIHueAdjust")!
    hue.setValue(input, forKey: kCIInputImageKey)
    hue.setValue(Float.pi, forKey: kCIInputAngleKey)  // blue (≈210°) to orange (≈30°)
    let cg = context.createCGImage(hue.outputImage!, from: input.extent)!
    let side = cg.width

    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let full = NSRect(x: 0, y: 0, width: side, height: side)
    NSImage(cgImage: cg, size: full.size).draw(in: full)

    if side >= 128 {
        // Bottom-right badge over the icon's rounded square (which spans roughly 10%–90%).
        let s = CGFloat(side)
        let badge = NSRect(x: s * 0.52, y: s * 0.15, width: s * 0.34, height: s * 0.18)
        let path = NSBezierPath(roundedRect: badge, xRadius: badge.height / 2, yRadius: badge.height / 2)
        NSColor.white.setFill()
        path.fill()
        let font = NSFont.systemFont(ofSize: badge.height * 0.62, weight: .heavy)
        let text = NSAttributedString(string: "MY", attributes: [.font: font, .foregroundColor: orange])
        let size = text.size()
        text.draw(at: NSPoint(x: badge.midX - size.width / 2, y: badge.midY - size.height / 2))
    }
    NSGraphicsContext.restoreGraphicsState()
    try rep.representation(using: .png, properties: [:])!.write(to: url)
}

try? FileManager.default.removeItem(at: output)
run(["-c", "icns", "-o", output.path, iconset.path])
print(output.path)
