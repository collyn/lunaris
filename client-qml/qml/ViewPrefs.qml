pragma Singleton
import QtQuick

// Settings of this device's viewing, not of a remote computer (the session
// menu's settings, SessionSettings.qml): applied right away and saved by
// main.qml (store "view_prefs"). The web client keeps the
// same ones in its browser (streamOptions.ts).
QtObject {
    // "fit" whole picture | "fill" cover the window | "stretch" | "native" 1:1
    property string displayMode: "fit"
    property bool audioEnabled: true
    // 0-100
    property int volume: 100
    // Ask the remote computer to record its microphone into the sound too.
    property bool recordMicrophone: false
    // The remote computer's own speakers silent while connected.
    property bool hostMute: false
    // The remote computer's screens covered for the people there (Windows).
    property bool hostPrivacy: false
    // Clipboard both ways and sending files with the remote computer.
    property bool clipboardSync: true
    property bool fileTransfer: true
    // Send this device's game controllers to the remote computer.
    property bool gamepad: true
    // How far a locked pointer (games) moves for a move of this mouse, in
    // percent: 100 as on this computer (the web client keeps the same).
    property int mouseSpeed: 100
    // Key combinations this computer's desktop keeps for itself (Alt+Tab,
    // the Super key, ...) go to the remote computer: "off" never,
    // "fullscreen" in full screen, "always" while the pointer is over the
    // picture. The first two are moonlight-qt's modes (its default is off,
    // streamingpreferences.cpp 155-156); "always" is how RustDesk works, and
    // the default here, as for a remote desktop.
    property string systemKeys: "always"
    // V-Sync of the stream picture. Off (the default): a frame shows as soon
    // as it is drawn, about a screen refresh sooner (measured 69 -> 45 ms key
    // to photon at 60 Hz); in full screen it may tear. Linux only (main.qml
    // vsyncSwitchable): elsewhere the picture always waits for the screen.
    property bool vsync: false
    // The statistics overlay as a session starts (off: it covers a part of
    // the picture).
    property bool showStats: false
    // "Advanced" of a computer's stream settings is unfolded.
    property bool advancedStream: false
    // The session bar (SimpleSessionBar.qml): where it sits ("top" | "left" |
    // "right" | "float": a round button), where that button is (fractions
    // of the stream area), and whether the bar stays shown. `barStyle` is
    // what versions with a second, "advanced" bar kept: read and written
    // back unchanged, used by nothing.
    property string barStyle: "simple"
    property string barPlace: "top"
    property real barSpotX: 0
    property real barSpotY: 0
    property bool barPinned: false
    // A small frame-rate and delay line in the corner of an application's
    // window (main.qml appWindowStats; Ctrl+Alt+Shift+S).
    property bool appWindowStats: false
    // The computers (ids) whose game mouse is turned on: a USB mouse their
    // agent plugs in, which games with an anti-cheat accept (off until
    // chosen, per computer; the web client keeps the same per computer).
    property var gameMouseHosts: []
    function gameMouseFor(hostId) { return !!hostId && gameMouseHosts.indexOf(hostId) !== -1; }
    function setGameMouseFor(hostId, on) {
        if (!hostId) return;
        var list = gameMouseHosts.filter(function (h) { return h !== hostId; });
        if (on) list.push(hostId);
        gameMouseHosts = list;
    }

    readonly property var displayModes: [
        { value: "fit", label: "Fit window" },
        { value: "fill", label: "Fill window" },
        { value: "stretch", label: "Stretch" },
        { value: "native", label: "Original size" }
    ]

    function toJson() {
        return JSON.stringify({ displayMode: displayMode, audioEnabled: audioEnabled, volume: volume,
                                recordMicrophone: recordMicrophone, hostMute: hostMute, hostPrivacy: hostPrivacy, clipboardSync: clipboardSync, fileTransfer: fileTransfer, gamepad: gamepad, mouseSpeed: mouseSpeed,
                                systemKeys: systemKeys, vsync: vsync, showStats: showStats, advancedStream: advancedStream,
                                barStyle: barStyle, barPlace: barPlace, barSpotX: barSpotX, barSpotY: barSpotY, barPinned: barPinned,
                                appWindowStats: appWindowStats, gameMouseHosts: gameMouseHosts });
    }
    // The choices as last read from the store or written to it.
    property var kept: ({})
    // fromJson is putting them in: nothing of that is a new choice.
    property bool reading: false
    /// What to write over `text`, what the store holds now: only what was
    /// chosen here since. Each session window is a program of its own, and
    /// what another one saved meanwhile stays.
    function mergedOver(text) {
        var all = {};
        try { all = JSON.parse(text) || {}; } catch (e) { all = {}; }
        var now = JSON.parse(toJson());
        for (var key in now)
            if (!(key in all) || JSON.stringify(now[key]) !== JSON.stringify(kept[key])) all[key] = now[key];
        kept = now;
        return JSON.stringify(all);
    }
    function fromJson(text) {
        if (!text) return;
        reading = true;
        try {
            var p = JSON.parse(text);
            if (["fit", "fill", "stretch", "native"].indexOf(p.displayMode) !== -1) displayMode = p.displayMode;
            if (typeof p.audioEnabled === "boolean") audioEnabled = p.audioEnabled;
            if (typeof p.volume === "number") volume = Math.max(0, Math.min(100, Math.round(p.volume)));
            if (typeof p.recordMicrophone === "boolean") recordMicrophone = p.recordMicrophone;
            if (typeof p.hostMute === "boolean") hostMute = p.hostMute;
            if (typeof p.hostPrivacy === "boolean") hostPrivacy = p.hostPrivacy;
            if (typeof p.clipboardSync === "boolean") clipboardSync = p.clipboardSync;
            if (typeof p.fileTransfer === "boolean") fileTransfer = p.fileTransfer;
            if (typeof p.gamepad === "boolean") gamepad = p.gamepad;
            if (typeof p.mouseSpeed === "number" && isFinite(p.mouseSpeed)) mouseSpeed = Math.max(10, Math.min(300, Math.round(p.mouseSpeed)));
            if (["off", "fullscreen", "always"].indexOf(p.systemKeys) !== -1) systemKeys = p.systemKeys;
            if (typeof p.showStats === "boolean") showStats = p.showStats;
            if (typeof p.advancedStream === "boolean") advancedStream = p.advancedStream;
            if (typeof p.vsync === "boolean") vsync = p.vsync;
            if (p.barStyle === "simple" || p.barStyle === "advanced") barStyle = p.barStyle;
            if (["top", "left", "right", "float"].indexOf(p.barPlace) !== -1) barPlace = p.barPlace;
            if (typeof p.barSpotX === "number" && isFinite(p.barSpotX)) barSpotX = Math.max(0, Math.min(1, p.barSpotX));
            if (typeof p.barSpotY === "number" && isFinite(p.barSpotY)) barSpotY = Math.max(0, Math.min(1, p.barSpotY));
            if (typeof p.barPinned === "boolean") barPinned = p.barPinned;
            if (typeof p.appWindowStats === "boolean") appWindowStats = p.appWindowStats;
            if (Array.isArray(p.gameMouseHosts)) gameMouseHosts = p.gameMouseHosts.filter(function (h) { return typeof h === "string"; }).slice(0, 200);
        } catch (e) { console.log("view_prefs: " + e); }
        reading = false;
        kept = JSON.parse(toJson());
    }
}
