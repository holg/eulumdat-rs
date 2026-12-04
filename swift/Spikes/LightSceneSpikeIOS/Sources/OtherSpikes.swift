// Spikes S3 (PDF report by Typst in Rust) and S4 (text recognition by rten
// in Rust) on iPhone / iPad: time and the app's memory (peak footprint while
// the job runs).
import CandelabraKit
import Darwin
import PDFKit
import PhotosUI
import SwiftUI
import UIKit

/// The app's physical footprint in MB (what iOS counts against its limit).
func footprintMB() -> Double {
    var info = task_vm_info_data_t()
    var count = mach_msg_type_number_t(
        MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
    let kr = withUnsafeMutablePointer(to: &info) {
        $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
            task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
        }
    }
    return kr == KERN_SUCCESS ? Double(info.phys_footprint) / 1_048_576 : 0
}

/// Runs a job, samples the footprint every 50 ms; gives result, seconds, peak MB.
func measure(_ job: Work) async -> (Result<JobOutput, Error>, Double, Double, Double) {
    let before = footprintMB()
    var peak = before
    let start = Date()
    let sampler = Task {
        while !Task.isCancelled {
            peak = max(peak, footprintMB())
            try? await Task.sleep(nanoseconds: 50_000_000)
        }
    }
    let result: Result<JobOutput, Error>
    do { result = .success(try await job.wait()) } catch { result = .failure(error) }
    sampler.cancel()
    peak = max(peak, footprintMB())
    return (result, Date().timeIntervalSince(start), before, peak)
}

// MARK: - S3: PDF report

/// The report of a bundled template: PDF and the line with the numbers.
func runReport(template: String) async -> (Data?, String) {
    guard let url = Bundle.main.url(forResource: template, withExtension: "ldt"),
          let text = try? String(contentsOf: url, encoding: .isoLatin1) else {
        return (nil, "template missing")
    }
    let (result, secs, before, peak) = await measure(startLuminaireReport(content: text))
    switch result {
    case .success(let out):
        return (out.bytes, String(format: "%.2f s · memory %.0f → peak %.0f MB\n", secs, before, peak) + out.text)
    case .failure(let e):
        return (nil, "failed: \(e)")
    }
}

struct ReportSpike: View {
    @State private var line = "The luminaire report of a template, compiled by Typst in Rust."
    @State private var pdf: Data?
    @State private var running = false
    @State private var template = "road_luminaire"

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Picker("Luminaire", selection: $template) {
                Text("Road").tag("road_luminaire")
                Text("Fluorescent").tag("fluorescent_luminaire")
            }
            .pickerStyle(.segmented)
            Button(running ? "Compiling…" : "Make the PDF report") { Task { await run() } }
                .buttonStyle(.borderedProminent)
                .disabled(running)
            Text(line).font(.system(.footnote, design: .monospaced))
            if let pdf { PDFKitView(data: pdf) } else { Spacer() }
        }
        .padding()
    }

    func run() async {
        running = true
        defer { running = false }
        let (data, text) = await runReport(template: template)
        if let data { pdf = data }
        line = text
    }
}

struct PDFKitView: UIViewRepresentable {
    let data: Data
    func makeUIView(context: Context) -> PDFView {
        let v = PDFView()
        v.autoScales = true
        return v
    }
    func updateUIView(_ v: PDFView, context: Context) { v.document = PDFDocument(data: data) }
}

// MARK: - S4: text recognition

/// A bundled picture's text: the line with the numbers, the lines read.
func runTextReading(named name: String) async -> (String, String) {
    guard let url = Bundle.main.url(forResource: name, withExtension: "png"),
          let image = UIImage(contentsOfFile: url.path)?.cgImage else {
        return ("\(name) missing", "")
    }
    return await runTextReading(image: image)
}

func runTextReading(image: CGImage) async -> (String, String) {
    guard let models = Bundle.main.url(forResource: "ocr", withExtension: nil) else {
        return ("OCR models missing (crates/eulumdat-wasm/src/static/ocr)", "")
    }
    let (w, h) = (image.width, image.height)
    var rgba = [UInt8](repeating: 255, count: w * h * 4)
    rgba.withUnsafeMutableBytes { buf in
        let ctx = CGContext(data: buf.baseAddress, width: w, height: h, bitsPerComponent: 8,
                            bytesPerRow: w * 4, space: CGColorSpaceCreateDeviceRGB(),
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        ctx?.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
    }
    let job = startTextReading(rgba: Data(rgba), width: UInt32(w), height: UInt32(h),
                               modelsDir: models.path)
    let (result, secs, before, peak) = await measure(job)
    switch result {
    case .success(let out):
        let all = out.text.split(separator: "\n", maxSplits: 1).map(String.init)
        return (String(format: "%.2f s · memory %.0f → peak %.0f MB\n", secs, before, peak)
                    + (all.first ?? ""), all.count > 1 ? all[1] : "")
    case .failure(let e):
        return ("failed: \(e)", "")
    }
}

struct TextSpike: View {
    @State private var line = "PaddleOCR PP-OCRv6 tiny run by rten in Rust (models in the app)."
    @State private var lines = ""
    @State private var running = false
    @State private var item: PhotosPickerItem?

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Button("Read the sketch plan") { Task { await read(named: "sketch_not_to_scale") } }
                Button("Read the flat plan") { Task { await read(named: "flat_100dpi") } }
                PhotosPicker("A photo…", selection: $item, matching: .images)
            }
            .buttonStyle(.bordered)
            .disabled(running)
            Text(running ? "Reading…" : line).font(.system(.footnote, design: .monospaced))
            ScrollView { Text(lines).font(.system(.caption, design: .monospaced))
                .frame(maxWidth: .infinity, alignment: .leading) }
        }
        .padding()
        .onChange(of: item) { _, item in
            guard let item else { return }
            Task {
                if let data = try? await item.loadTransferable(type: Data.self),
                   let image = UIImage(data: data)?.cgImage {
                    await read(image: image)
                }
            }
        }
    }

    func read(named name: String) async {
        running = true
        defer { running = false }
        (line, lines) = await runTextReading(named: name)
    }

    func read(image: CGImage) async {
        running = true
        defer { running = false }
        (line, lines) = await runTextReading(image: image)
    }
}
