// The bridge to the Rust library (spike S6): both namespaces in one module,
// the shared project model, diagrams rendered by resvg, async jobs with
// progress and cancel.
import XCTest
@testable import CandelabraKit

final class BridgeTests: XCTestCase {
    /// A template LDT of the web app (a fluorescent luminaire).
    static let ldt: String = {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("crates/eulumdat-wasm/templates/fluorescent_luminaire.ldt")
        let data = try! Data(contentsOf: url)
        return String(data: data, encoding: .isoLatin1)!
    }()

    func testVersion() {
        XCTAssertFalse(libraryVersion().isEmpty)
    }

    func testProjectsTravelAsTheWebsFiles() throws {
        let p = ProjectHandle(name: "Spike", now: 1_000)
        _ = p.addLuminaire(name: "fluorescent.ldt", content: Self.ldt, now: 1_001)
        let json = p.toJson()
        XCTAssertTrue(json.contains("candelabra-project"))
        let back = try ProjectHandle.fromJson(text: json, now: 2_000)
        XCTAssertEqual(back.summary().luminaires, 1)
        XCTAssertEqual(back.summary().name, "Spike")
        let link = try ProjectHandle.fromSharePayload(payload: p.sharePayload(), now: 3_000)
        XCTAssertEqual(link.summary().luminaires, 1)
        XCTAssertThrowsError(try ProjectHandle.fromJson(text: "{}", now: 0))
    }

    func testDiagramsRenderedNatively() throws {
        let svg = try polarSvg(content: Self.ldt, size: 500, dark: false)
        XCTAssertTrue(svg.contains("<svg"))
        let img = try renderSvg(svg: svg, width: 400, height: 400)
        XCTAssertEqual(img.pixels.count, 400 * 400 * 4)
        // something drawn (not all transparent)
        let opaque = stride(from: 3, to: img.pixels.count, by: 4).filter { img.pixels[$0] > 0 }.count
        XCTAssertGreaterThan(opaque, 1000)
    }

    func testOlderNamespaceRecords() throws {
        let rec = try luminaireRecord(content: Self.ldt)
        XCTAssertFalse(rec.luminaireName.isEmpty)
        XCTAssertGreaterThan(rec.intensities.count, 0)
    }

    func testJobsWaitAsync() async throws {
        let job = startCountJob(steps: 5, stepMs: 20)
        let out = try await job.wait()
        XCTAssertEqual(out.text, "counted 5")
        XCTAssertEqual(job.progress(), 1.0, accuracy: 1e-6)
    }

    func testJobsCancel() async throws {
        let job = startCountJob(steps: 100, stepMs: 20)
        try await Task.sleep(nanoseconds: 80_000_000)
        XCTAssertGreaterThan(job.progress(), 0)
        job.cancel()
        do {
            _ = try await job.wait()
            XCTFail("a cancelled job finished")
        } catch CandelabraError.Cancelled {
            // as asked
        }
    }
}
