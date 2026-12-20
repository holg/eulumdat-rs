// What this device's GPU can do: the Light scene's starting quality and
// whether the Bevy tools draw at all.

import Metal

public enum DeviceGPU {
    private static let gpu = MTLCreateSystemDefaultDevice()

    /// The Light scene's starting quality on iPhone / iPad: A14 and newer
    /// High, A11–A13 Balanced, older (the A10X iPad Pro) Quick. nil on the
    /// Mac: the tracer's own start (High).
    public static let lightSceneQuality: String? = {
        #if os(iOS)
        guard let gpu else { return "quick" }
        if gpu.supportsFamily(.apple7) { return "high" }
        if gpu.supportsFamily(.apple4) { return "balanced" }
        return "quick"
        #else
        return nil
        #endif
    }()

    /// Bevy's renderer needs cube-array textures, which the A9 / A10 / A10X
    /// GPUs do not have: there it draws nothing, so its tools are not offered.
    public static let drawsBevy: Bool = {
        #if os(iOS)
        return gpu?.supportsFamily(.apple4) ?? false
        #else
        return true
        #endif
    }()

    /// The options of a Bevy view: no multisampling on iPhone / iPad (the
    /// additive pictures are fill-bound there: 13 → 37 frames a second on an
    /// iPhone 15 Pro Max in portrait).
    public static let bevyOptions: String = {
        #if os(iOS)
        return "msaa0"
        #else
        return ""
        #endif
    }()
}
