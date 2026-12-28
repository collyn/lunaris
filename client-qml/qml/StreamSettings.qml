import QtQuick

// The stream's settings as the session bar shows and changes them: the size,
// the frame rate, the bitrate, the codec and its chroma, the decoder, the
// mouse queue and the input protocol. Filled from what the session starts
// with (`initialize`); every change is said as a whole (`changed`), which
// main.qml hands to the bridge.
QtObject {
    id: settings

    // This screen's refresh rate: its own frame rate is offered too.
    property real refreshHz: 60
    readonly property var fpsPresets: StreamOptions.fpsFor(refreshHz)

    property string hostName: ""
    // "WxH", "native": the remote screen's own size, or "screen": this one's
    property string resolution: StreamOptions.defaultResolution
    property int fps: 60
    // kbps, or a kind of "Auto" (StreamOptions.autoBitrates)
    property int bitrate: 0
    // "auto" | "h264" | "h265" | "av1", and "420" | "444" (StreamOptions)
    property string codec: "auto"
    property string chroma: "420"
    // bytes
    property int mouseQueue: 256
    // "auto_gpu" | "native_gpu" | "software"
    property string renderBackend: "auto_gpu"
    // "webrtc" | "webtransport"
    property string inputProtocol: "webrtc"

    // The size the session started with: what the quality presets call the
    // full size (StreamOptions.qualitySettings).
    property string fullResolution: StreamOptions.defaultResolution
    // The size of the picture shown ("WxH"), what "native" comes to.
    property string shownResolution: ""
    // "auto" | "smooth" | "sharp" | "custom"
    readonly property string quality: StreamOptions.presetOf(resolution, fps, bitrate, fullResolution, fpsPresets, refreshHz, shownResolution)

    signal changed(string res, int fps, string codec, int bitrate, int queueLimit, bool disableCuda, string renderBackend, string inputProtocol)

    function sizeKnown(res) { return StreamOptions.named(res) ? res : StreamOptions.resolutions[StreamOptions.resolutionIndex(res)].value; }
    function normalizeRenderBackend(renderBackend, disableCuda) {
        var value = String(renderBackend || "").toLowerCase().replace(/[- ]/g, "_");
        if (value === "software" || value === "cpu" || value === "ffmpeg" || value === "qvideosink") return "software";
        if (value === "native" || value === "native_gpu" || value === "native_render") return "native_gpu";
        if (value === "auto" || value === "auto_gpu" || value === "gpu" || value === "hardware") return "auto_gpu";
        return disableCuda ? "software" : "auto_gpu";
    }

    // What the session starts with: nothing is said back.
    function initialize(res, sessionFps, sessionCodec, sessionBitrate, queueLimit, host, disableCuda, protocol, backend) {
        hostName = host;
        resolution = sizeKnown(res);
        fullResolution = resolution;
        if (fpsPresets.indexOf(sessionFps) !== -1) fps = sessionFps;
        else fps = fpsPresets.indexOf(60) !== -1 ? 60 : fpsPresets[0];
        bitrate = StreamOptions.nearestBitrate(sessionBitrate);
        codec = StreamOptions.codecPart(sessionCodec);
        chroma = StreamOptions.chromaPart(sessionCodec);
        mouseQueue = StreamOptions.mouseQueues[StreamOptions.nearestIndex(StreamOptions.mouseQueues, queueLimit)];
        renderBackend = normalizeRenderBackend(backend, disableCuda);
        inputProtocol = protocol === "webtransport" ? "webtransport" : "webrtc";
    }

    // One setting changed ("resolution", "fps", "bitrate", "codec", "chroma",
    // "mouseQueue", "renderBackend", "inputProtocol").
    function set(name, value) {
        if (name === "renderBackend") value = normalizeRenderBackend(value, false);
        if (settings[name] === value) return;
        settings[name] = value;
        apply();
    }

    function applyQuality(preset) {
        var s = StreamOptions.qualitySettings(preset, fullResolution, fpsPresets, refreshHz, shownResolution);
        if (fpsPresets.indexOf(s.fps) === -1) return;
        resolution = sizeKnown(s.resolution);
        fps = s.fps;
        bitrate = StreamOptions.nearestBitrate(s.bitrate);
        apply();
    }

    function apply() {
        changed(resolution, fps, StreamOptions.composeCodec(codec, chroma), bitrate, mouseQueue,
                renderBackend === "software", renderBackend, inputProtocol);
    }
}
