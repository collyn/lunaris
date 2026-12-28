pragma Singleton
import QtQuick

// Stream setting choices, the same as the web client's
// (web/src/streamOptions.ts): keep the two in step.
QtObject {
    // value: "WxH" sent to the agent
    readonly property var resolutions: [
        { value: "3840x2160", label: "4K" },
        { value: "2560x1440", label: "2K" },
        { value: "1920x1200", label: "1200p" },
        { value: "1920x1080", label: "1080p (FHD)" },
        { value: "1600x900", label: "900p" },
        { value: "1366x768", label: "768p" },
        { value: "1280x720", label: "720p (HD)" },
        { value: "960x540", label: "540p" }
    ]
    // The remote screen's own size (0 x 0 where a width and a height are
    // kept; the web client's NATIVE_RESOLUTION).
    readonly property var nativeChoice: ({ value: "native", label: "Native" })
    // The screen this program is on, in its own pixels (kept as 1 x 1).
    readonly property var screenChoice: ({ value: "screen", label: "This screen" })
    function named(res) { return res === "native" || res === "screen"; }
    readonly property string defaultResolution: "1920x1080"
    readonly property var fps: [240, 144, 120, 90, 75, 60, 30]
    // The frame rate that fits a screen refreshing at `refreshHz`: a stream at
    // another rate cannot be shown evenly (60 fps on a 75 Hz screen holds
    // every fourth frame twice as long, which shows as judder in any steady
    // movement).
    function displayFps(refreshHz) {
        var rate = Math.round(refreshHz);
        // Above the highest choice: half the rate still divides evenly.
        while (rate > 240) rate = Math.round(rate / 2);
        return rate >= 30 ? rate : 60;
    }
    // The choices above plus the screen's own rate, highest first (what
    // Moonlight's settings do: SettingsView.qml, addRefreshRateOrdered).
    function fpsFor(refreshHz) {
        var rate = displayFps(refreshHz);
        var list = fps.slice();
        if (list.indexOf(rate) === -1) {
            list.push(rate);
            list.sort(function (a, b) { return b - a; });
        }
        return list;
    }
    // Besides the bitrates: what the network carries, up to more or less
    // (auto_bitrate.rs, which has the same numbers).
    readonly property var autoBitrates: [
        { value: 0, label: "Auto (balanced)", small: "Follows the network. Good for most uses." },
        { value: 1, label: "Auto (data saver)", small: "At most about 8 Mbps for 1080p at 60 FPS. For mobile and slow networks." },
        { value: 2, label: "Auto (sharpest)", small: "Up to about 40 Mbps for 1080p at 60 FPS, while the network carries it." }
    ]
    // kbps
    readonly property var bitrates: [2000, 5000, 8000, 10000, 15000, 20000, 30000, 40000, 50000, 75000, 100000, 150000]
    // "auto": the best codec both ends handle (see the client's codec choice)
    readonly property var codecs: [
        { value: "auto", label: "Auto" },
        { value: "h264", label: "H.264" },
        { value: "h265", label: "H.265" },
        { value: "av1", label: "AV1" }
    ]
    // 4:4:4 keeps coloured text sharp; H.264 only (encoded by NVENC or the CPU)
    readonly property var chromas: [
        { value: "420", label: "4:2:0" },
        { value: "444", label: "4:4:4" }
    ]
    // bytes of mouse movement allowed to queue before old moves are dropped
    readonly property var mouseQueues: [0, 64, 256, 1024, 4096, 16384]
    readonly property var inputProtocols: [
        { value: "webrtc", label: "WebRTC" },
        { value: "webtransport", label: "WebTransport" }
    ]

    // ---- The three picture qualities of the Simple bar (the web client's
    // quality.ts): each sets the frame rate and the bitrate, "smooth" also
    // caps the size at 1080p. `res` is "WxH", `fullRes` the size the session
    // started with (the web client's "native"), `list` the frame rates offered.
    readonly property var qualityPresets: ["auto", "smooth", "sharp"]
    function sizeOf(res) {
        var p = String(res).split("x");
        var w = parseInt(p[0]), h = parseInt(p[1]);
        return (w > 0 && h > 0) ? { width: w, height: h } : { width: 1920, height: 1080 };
    }
    // The highest frame rate offered that the screen can show (streamPrefs.ts fpsForRefresh).
    function fpsForRefresh(list, hz) {
        if (!(hz > 0)) return 60;
        var best = 0, lowest = list[0];
        for (var i = 0; i < list.length; i++) {
            if (list[i] <= hz * 1.05 && list[i] > best) best = list[i];
            if (list[i] < lowest) lowest = list[i];
        }
        if (best === 0) best = lowest;
        return hz >= 45 && best < 60 ? 60 : best;
    }
    // 20 Mbps for 1080p at 60 fps, scaled by pixels and (less than linearly) by frame rate.
    function baseBitrate(size, fps) {
        return 20000 * (size.width * size.height) / (1920 * 1080) * Math.pow(fps / 60, 0.6);
    }
    function nearestBitrate(kbps) { return !(kbps > 2) ? (kbps || 0) : bitrates[nearestIndex(bitrates, kbps)]; }
    function qualitySettings(preset, fullRes, list, hz, shown) {
        // Native: the size shown, once it is known.
        var host = sizeOf(named(fullRes) && shown ? shown : fullRes);
        var screenFps = fpsForRefresh(list, hz);
        if (preset === "smooth") {
            var larger = host.width > 1920 || host.height > 1080;
            var size = larger ? { width: 1920, height: 1080 } : host;
            var fps = Math.max(60, Math.min(screenFps, 144));
            return { resolution: larger ? "1920x1080" : fullRes, fps: fps, bitrate: 1, fixed: nearestBitrate(Math.max(5000, baseBitrate(size, fps) * 0.7)) };
        }
        if (preset === "sharp")
            return { resolution: fullRes, fps: 60, bitrate: 2, fixed: nearestBitrate(baseBitrate(host, 60) * 1.75) };
        var autoFps = Math.min(screenFps, 120);
        return { resolution: fullRes, fps: autoFps, bitrate: 0, fixed: nearestBitrate(baseBitrate(host, autoFps)) };
    }
    // Which preset the settings are, or "custom". The web page's
    // presets name a bitrate (`fixed`): the same quality.
    function presetOf(res, fps, bitrate, fullRes, list, hz, shown) {
        for (var i = 0; i < qualityPresets.length; i++) {
            var s = qualitySettings(qualityPresets[i], fullRes, list, hz, shown);
            if (s.resolution === res && s.fps === fps && (s.bitrate === bitrate || s.fixed === bitrate)) return qualityPresets[i];
        }
        return "custom";
    }

    function bitrateLabel(kbps) { return !(kbps > 2) ? autoBitrates[kbps || 0].label : (kbps / 1000) + " Mbps"; }

    function indexOfValue(list, value) {
        for (var i = 0; i < list.length; i++) {
            var v = (typeof list[i] === "object") ? list[i].value : list[i];
            if (String(v) === String(value)) return i;
        }
        return -1;
    }

    // Closest preset (bitrates, mouse queues) for a value not in the list.
    function nearestIndex(list, value) {
        var best = 0;
        for (var i = 1; i < list.length; i++)
            if (Math.abs(list[i] - value) < Math.abs(list[best] - value)) best = i;
        return best;
    }

    // Index of a resolution ("WxH"); 1080p for one not in the list.
    function resolutionIndex(res) {
        var i = indexOfValue(resolutions, res);
        return i === -1 ? indexOfValue(resolutions, defaultResolution) : i;
    }

    // The app keeps one codec string: "h264_444" is H.264 with 4:4:4 chroma.
    function codecPart(codec) {
        var c = String(codec || "auto").toLowerCase();
        if (c === "h264_444") return "h264";
        if (c === "hevc") return "h265";
        return indexOfValue(codecs, c) === -1 ? "auto" : c;
    }
    function chromaPart(codec) { return String(codec).toLowerCase() === "h264_444" ? "444" : "420"; }
    function composeCodec(codec, chroma) { return chroma === "444" ? "h264_444" : codec; }
}
