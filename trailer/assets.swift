// Draws the icons of the Mac apps and the symbols of the panel, and the QR code of the poster, into assets/. No windows.
import AppKit
import CoreImage
import UniformTypeIdentifiers
let out = URL(fileURLWithPath: CommandLine.arguments[1])
func save(_ image: NSImage, _ w: Int, _ h: Int, _ name: String) {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSGraphicsContext.current!.imageInterpolation = .high
    image.draw(in: NSRect(x: 0, y: 0, width: w, height: h))
    NSGraphicsContext.restoreGraphicsState()
    try! rep.representation(using: .png, properties: [:])!.write(to: out.appendingPathComponent(name + ".png"))
}
let apps = ["notes": "/System/Applications/Notes.app", "safari": "/System/Cryptexes/App/System/Applications/Safari.app",
    "mail": "/System/Applications/Mail.app", "terminal": "/System/Applications/Utilities/Terminal.app",
    "contacts": "/System/Applications/Contacts.app"]
for (name, path) in apps { save(NSWorkspace.shared.icon(forFile: path), 128, 128, "app-" + name) }
save(NSWorkspace.shared.icon(for: .pdf), 128, 128, "app-pdf")
let symbols = ["magnifyingglass", "calendar", "pause.circle", "gearshape", "key", "wifi", "switch.2", "apple.logo",
    "doc.badge.plus", "square.stack", "list.clipboard", "clock.arrow.circlepath", "trash", "info.circle", "arrow.triangle.2.circlepath",
    "gear", "xmark.rectangle", "list.number", "stop.circle"]
for name in symbols {
    let c = NSImage.SymbolConfiguration(pointSize: 44, weight: .regular)
    guard let i = NSImage(systemSymbolName: name, accessibilityDescription: nil)?.withSymbolConfiguration(c) else { print("no", name); continue }
    save(i, Int(i.size.width), Int(i.size.height), "sym-" + name)
    print(name, i.size)
}
// A module is 10 points wide, with the white edge that readers need.
let code = CIFilter(name: "CIQRCodeGenerator", parameters: ["inputMessage": Data("https://example.com/jazz".utf8), "inputCorrectionLevel": "M"])!
let small = code.outputImage!, big = small.transformed(by: CGAffineTransform(scaleX: 10, y: 10))
let white = CIImage(color: .white).cropped(to: big.extent.insetBy(dx: -20, dy: -20))
let picture = CIContext().createCGImage(big.composited(over: white), from: white.extent)!
try! NSBitmapImageRep(cgImage: picture).representation(using: .png, properties: [:])!.write(to: out.appendingPathComponent("qr.png"))
