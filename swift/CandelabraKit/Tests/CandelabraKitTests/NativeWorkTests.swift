// Heavy work natively through the bridge (spikes S3 and S4): the luminaire
// PDF report compiled by Typst in Rust, the text of a plan picture read by
// rten in Rust. Light scene drawing needs a window: swift run LightSceneMac.
import CoreGraphics
import ImageIO
import XCTest
@testable import CandelabraKit

final class NativeWorkTests: XCTestCase {
    static let repo = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

    func testLuminaireReportPdf() async throws {
        let data = try Data(contentsOf: Self.repo.appendingPathComponent(
            "crates/eulumdat-wasm/templates/road_luminaire.ldt"))
        let ldt = String(data: data, encoding: .isoLatin1)!
        let out = try await startLuminaireReport(content: ldt).wait()
        XCTAssertEqual(Array(out.bytes.prefix(4)), Array("%PDF".utf8))
        XCTAssertGreaterThan(out.bytes.count, 20_000)
        XCTAssertTrue(out.text.contains("compile"), out.text)
        print("report:", out.text)
    }

    func testTextOfAPlanPicture() async throws {
        let models = Self.repo.appendingPathComponent("crates/eulumdat-wasm/src/static/ocr")
        guard FileManager.default.fileExists(atPath: models.appendingPathComponent("rec.onnx").path)
        else { throw XCTSkip("OCR models not fetched (scripts/fetch-ocr-models.py)") }
        let png = Self.repo.appendingPathComponent(
            "crates/eulumdat-digitize/tests/fixtures/floorplan/sketch_not_to_scale.png")
        let src = try XCTUnwrap(CGImageSourceCreateWithURL(png as CFURL, nil))
        let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(src, 0, nil))
        let (w, h) = (image.width, image.height)
        var rgba = [UInt8](repeating: 255, count: w * h * 4)
        rgba.withUnsafeMutableBytes { buf in
            let ctx = CGContext(data: buf.baseAddress, width: w, height: h, bitsPerComponent: 8,
                                bytesPerRow: w * 4, space: CGColorSpaceCreateDeviceRGB(),
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            ctx?.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
        }
        let out = try await startTextReading(rgba: Data(rgba), width: UInt32(w), height: UInt32(h),
                                             modelsDir: models.path).wait()
        print("ocr:", String(out.text.split(separator: "\n").first ?? ""))
        // the sketch's room names and dimensions (see make_sketch.py)
        for word in ["Hobby", "Vorrat", "3,60"] {
            XCTAssertTrue(out.text.contains(word), "\(word) not read:\n\(out.text)")
        }
    }
}
