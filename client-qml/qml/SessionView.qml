import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtMultimedia
import com.lunaris.client 1.0
import com.lunaris.client.gpu 1.0

// One session of a remote computer: its bridge, its picture, its pointer
// and keyboard, its bar and panels. The window (main.qml) holds one that is
// always there (session 0: the stream of a window opened for one computer)
// and one more for each tab.
FocusScope {
    id: view
    /// The window it is in.
    required property var win
    /// Its number among the process's sessions (src/per_session.rs).
    property int session: 0
    /// It is the one shown. One behind stays connected: silent, without a
    /// picture, and given no key, pointer or controller.
    property bool front: true
    /// What its window or its tab is called.
    property string title: "Lunaris"
    property alias bridge: bridge
    /// The stream is over, with a sentence for the person or "".
    signal ended(string message)
    /// Of the bridge of session 0: a link was opened, or could not be.
    signal linkArrived(string url)
    signal linkFailed(string message)

    visible: front
    onFrontChanged: {
        if (front) {
            bridge.comeToFront();
            bridge.setCompositorBypass(compositorBypassWanted);
            bridge.setStreamVsync(streamVsync);
            if (isStreamMode) rootContainer.forceActiveFocus();
        } else {
            isPointerLocked = false;
            simpleBar.closeMenus();
            sessionSettings.close();
        }
    }

    /// Starts the stream its session was given.
    function begin() {
        view.appWindow = bridge.appWindowMode();
        view.byId = bridge.sessionById();
        view.shownThrough = bridge.sessionSource();
        view.offers = 0;
        view.isStreamMode = true;
        // Opened for a game gone full screen (openFullRemote).
        if (!view.appWindow && bridge.startsFullScreen()) win.visibility = Window.FullScreen;
        bridge.setVideoSink(videoOutput.videoSink);
        bridge.startStream();
        bridge.requestSettings();
        if (view.front) rootContainer.forceActiveFocus();
    }
    /// The stream is over (ended here, failed, or closed by the other side).
    function leaveStream(message) {
        bridge.stopStream();
        view.ended(message);
    }
    /// Back to what it was before a stream.
    function rest() {
        view.isPointerLocked = false;
        view.isStreamMode = false;
        view.title = "Lunaris";
        view.appPicture = false;
        view.startingTries = 0;
        if (fileManager.visible) fileManager.close();
        chatPanel.close();
    }

    // The window's events for this session.
    Timer {
        // An app window's title bar is told as the pointer goes over it:
        // in time for the press.
        interval: view.appWindow ? 30 : 100
        running: view.session === 0 || view.isStreamMode
        repeat: true
        onTriggered: bridge.pollEvents()
    }

    // This device's settings (ViewPrefs), told to the session when it is
    // made and whenever they change; the window saves them.
    Connections {
        target: ViewPrefs
        function onAudioEnabledChanged() { view.applyAudio(); }
        function onVolumeChanged() { view.applyAudio(); }
        function onRecordMicrophoneChanged() { view.applyAudio(); }
        function onHostMuteChanged() { view.applyAudio(); }
        function onHostPrivacyChanged() { view.applyAudio(); }
        function onClipboardSyncChanged() { view.applySharing(); }
        function onFileTransferChanged() { view.applySharing(); }
        function onGamepadChanged() { view.applySharing(); }
        function onMouseSpeedChanged() { bridge.setMouseSpeed(ViewPrefs.mouseSpeed); }
    }
    function applySharing() {
        bridge.setShareOptions(ViewPrefs.clipboardSync, ViewPrefs.fileTransfer);
        bridge.setGamepadEnabled(ViewPrefs.gamepad);
    }
    function applyAudio() {
        bridge.setAudio(ViewPrefs.audioEnabled, ViewPrefs.volume);
        bridge.setRecordMicrophone(ViewPrefs.recordMicrophone);
        bridge.setHostMute(ViewPrefs.hostMute);
        bridge.setHostPrivacy(ViewPrefs.hostPrivacy);
    }
    function applyPrefs() {
        applyAudio();
        applySharing();
        bridge.setMouseSpeed(ViewPrefs.mouseSpeed);
    }
    Component.onCompleted: {
        if (session > 0) {
            bridge.useSession(session);
            applyPrefs();
        }
    }

    // A macOS host's window has round corners, transparent outside them
    // (black once encoded): this window is transparent there (RoundCorners).
    readonly property bool roundHostWindow: view.appWindow && view.agentHostOs === "macos"
        && view.isStreamMode && view.appWindowSized && view.appPicture && !view.hostFullscreen
        && !view.appMaximized
    // An application's window maximised here: square, black where the
    property bool exitRequested: false

    // Custom properties to keep track of state
    property bool isPointerLocked: false
    property bool showStats: false
    // Kept: the next session starts with it (as the web client).
    function keepStats(on) { showStats = on; ViewPrefs.showStats = on; }
    property bool hideLocalCursor: true
    // Outside pointer lock the host cursor is shown as the real OS cursor
    // (HostCursor below): the compositor moves it at input rate, while a
    // QML Image only follows at the scene graph's frame rate and trails.
    readonly property bool useHostHardwareCursor: view.isStreamMode
        && view.hideLocalCursor && !view.isPointerLocked
    property bool ignoreMenuHover: false
    property real pingMs: 0.0
    property real decodeLatencyMs: 0.0
    property real fps: 0.0
    property real bitrateKbps: 0.0
    property string requestedCodec: "Unknown"
    property string activeCodec: "Unknown"
    property string activeDecodeBackend: "Unknown"
    property string activePresentBackend: "Unknown"
    property bool gpuDecodeEnabled: false
    property string decodeFallbackReason: "Waiting for video track"
    property int packetLossEvents: 0
    property int packetsLost: 0
    property int queueLagEvents: 0
    property int maxQueueLag: 0
    property string connectionType: "Direct"
    property string activeEncoderName: "Unknown"
    property string activeDisplayId: ""
    property string activeDisplayName: ""
    // The host's screens (its capabilities) and the one this session asked
    // for ("" its main one): the session bar's Screen menu.
    property var hostDisplays: []
    // The codecs that can be chosen (bridge.usableCodecs); [] not known yet.
    property var usableCodecs: []
    property string askedDisplay: ""
    property string activeEncoderHw: "Unknown"
    property string agentGpuInfo: "Unknown"
    property string requestedEncoder: "auto"
    property string activeInputProtocol: "webrtc"
    property bool useCuda: true
    property string renderBackend: "auto_gpu"
    property bool nativeVideoActive: gpuVideoItem.cudaActive || d3d11VideoItem.d3d11Active || vaapiDmabufVideoItem.dmabufActive || ioSurfaceVideoItem.surfaceActive
    property int hostCursorX: streamWidth / 2
    property int hostCursorY: streamHeight / 2
    property bool hostCursorVisible: false
    property string hostCursorKind: "arrow"
    property bool hostCursorMouseDown: false
    property bool hostCursorInWindowMoveSize: false
    // A host that cannot say when its pointer is drawn into its picture (a
    // computer of another type) only says it may be; the client then looks
    // for it in the decoded picture (pointer_in_picture.rs). "Maybe" alone
    // hides nothing.
    property bool pointerMaybeInPicture: false
    property bool pointerFoundInPicture: false
    // The host's pointer is part of its picture for the whole session (the
    // host's `pointer_in_picture` is "always": a computer shown through a
    // connector that always draws its pointer into what it sends, such as a
    // Sunshine host). No pointer is shown over the picture then, neither the
    // host-shaped one nor this computer's: the only pointer is the one in
    // the picture. The web client decides the same way (web/src/pointerShown.ts).
    property bool pointerAlwaysInPicture: false
    // The game mouse of the computer shown (ViewPrefs.gameMouseHosts): said
    // to its agent now and every 2 s while it is on (a reconnect, such as a
    // codec change, starts with it off there; packets are not resent).
    // `gameMouseOn` is the viewer's choice for this computer;
    // `gameMouseActive` is what happens: the choice, on a Windows computer
    // that has the mouse (as the web client, src/gameMouse.ts).
    property bool gameMouseOn: false
    // "usbip" (ready), "installable" (its driver is not installed there but
    // Lunaris carries it: an administrator installs it from here), "none"
    // (usbip-win2 is not installed there), "" (not said: an older server and
    // agent; the switch is then offered).
    property string gameMouseAvailability: ""
    // The Sessions list (bridge viewersUpdated) for the session bar.
    property var viewerSessions: []
    property bool viewerSessionsCanEnd: false
    readonly property bool gameMouseOffered: view.agentHostOs === "windows"
    readonly property bool gameMouseInstallable: gameMouseOffered && gameMouseAvailability === "installable"
    readonly property bool gameMouseReady: gameMouseOffered && gameMouseAvailability !== "none" && !gameMouseInstallable
    readonly property bool gameMouseActive: gameMouseOn && gameMouseReady
    // Its driver is being installed there (installGameMouse).
    property bool gameMouseInstalling: false
    // Why the switch does nothing, for its line in the menus ("" when it works).
    readonly property string gameMouseWhy: !gameMouseOffered || gameMouseReady ? ""
        : gameMouseInstalling ? I18n.t("Installing its driver…")
        : gameMouseInstallable ? I18n.t("Not installed: click to install its driver")
        : I18n.t("Needs usbip-win2")
    // Asks the server to install the game mouse's driver there (only an
    // administrator's request is done); the mouse is turned on after it.
    function installGameMouse() {
        if (view.gameMouseInstalling) return;
        if (!bridge.installGameMouse()) {
            view.showToast(I18n.t("The game mouse driver could not be installed."));
            return;
        }
        view.gameMouseInstalling = true;
        view.showToast(I18n.t("Installing the game mouse driver there: about a minute. The session goes on meanwhile."));
    }
    function setGameMouse(on) {
        if (on && view.gameMouseInstallable) {
            view.installGameMouse();
            return;
        }
        if (on && !view.gameMouseReady) {
            // Not a dead switch: it says what is missing.
            view.showToast(I18n.t("Needs usbip-win2 on the remote computer: install it there and restart its agent."));
            return;
        }
        ViewPrefs.setGameMouseFor(bridge.currentHostId(), on);
        view.gameMouseOn = on;
        bridge.sendGameMouse(on);
        if (on) {
            // The game mouse moves only a locked pointer: turning it on is
            // for playing, so the pointer is locked at once.
            view.isPointerLocked = true;
            view.showToast(I18n.t("Game mouse on. Hold Esc to let the pointer go."));
        } else {
            view.showToast(I18n.t("Game mouse off."));
        }
    }
    Timer {
        interval: 2000
        repeat: true
        triggeredOnStart: true
        running: view.isStreamMode && view.gameMouseActive
        onTriggered: bridge.sendGameMouse(true)
    }
    onIsStreamModeChanged: {
        if (isStreamMode) {
            // The bar shows itself at the start (and goes unless kept shown).
            openBar();
            if (!view.appWindow) view.showStats = ViewPrefs.showStats;
            gameMouseOn = ViewPrefs.gameMouseFor(bridge.currentHostId());
            systemKeysKind = bridge.systemKeysSupport();
        } else {
            pointerAlwaysInPicture = false;
            gameMouseAvailability = "";
            systemKeysPaused = false;
            systemKeysHintShown = false;
        }
    }
    property string agentHostOs: "unknown"
    property int localCursorX: streamWidth / 2
    property int localCursorY: streamHeight / 2
    property real localCursorVisualX: videoContainer.width / 2
    property real localCursorVisualY: videoContainer.height / 2
    property bool localCursorVisible: false
    property bool localCursorInitialized: false
    property bool hasNativeCursorImage: false
    property string nativeCursorKind: "unknown"
    property string nativeCursorSource: ""
    property int nativeCursorWidth: 32
    property int nativeCursorHeight: 32
    property int nativeCursorHotspotX: 0
    property int nativeCursorHotspotY: 0

    // ---- The stats overlay's "Encode" and "Decode" rows ----

    // A GPU's name as the host describes it, short: "RTX 2060" of
    // "NVIDIA GeForce RTX 2060 (vendor=0x10de, device=0x1f08)". "" when the
    // host named none ("Unknown ...").
    function shortGpuName(info) {
        var s = String(info || "").trim();
        if (s === "" || /^unknown/i.test(s)) return "";
        // "(vendor=0x.., device=0x..)", "(amdgpu, vendor=.., device=..)"
        s = s.replace(/\s*\([^()]*vendor=[^()]*\)\s*$/i, "");
        s = s.replace(/\((R|TM)\)/gi, "").replace(/\s+/g, " ").trim();
        var model = s.replace(/^(NVIDIA|AMD|ATI|Intel)( Corporation)?\s+/i, "")
                     .replace(/^(GeForce|Radeon)\s+/i, "");
        // "AMD GPU": nothing but the maker is known, so the maker stays.
        return (model === "" || /^GPU$/i.test(model)) ? s : model;
    }

    // What encodes the picture: "h264_nvenc · RTX 2060"; of a session that
    // shows another computer through a connector (the agent then says
    // encoder "remote", type "connector": the picture is encoded there, by
    // what nobody tells) "Remote PC".
    function encodeStatText(encoder, hwType, gpuInfo) {
        var name = String(encoder || "");
        var type = String(hwType || "");
        if (type.toLowerCase() === "connector" || name.toLowerCase() === "remote")
            return I18n.t("Remote PC");
        if (name === "" || name === "Unknown") return "-";
        // A software encoder runs on the processor, whatever GPU the host has.
        if (type.toLowerCase() === "software") return name + " · CPU";
        var gpu = view.shortGpuName(gpuInfo);
        return gpu !== "" ? name + " · " + gpu : name;
    }

    // The ping: tenths of a millisecond while it is under ten, whole
    // milliseconds from there ("0.4 ms", "9.6 ms", "12 ms").
    function pingStatText(ms) {
        var value = Number(ms);
        return (value < 9.95 ? value.toFixed(1) : value.toFixed(0)) + " ms";
    }

    // What decodes it and how long a picture takes: "VAAPI · 5.4 ms",
    // "Software (dav1d) · 6.0 ms". FFmpeg's CUDA device is NVIDIA's decoder
    // (NVDEC). Before the first picture only the time.
    function decodeStatText(backend, ms) {
        var time = Number(ms).toFixed(1) + " ms";
        var name = String(backend || "");
        if (name === "" || name === "Unknown") return time;
        if (name === "CUDA") name = "NVDEC";
        return name + " · " + time;
    }

    function normalizeCursorKind(kind) {
        var allowed = {
            "arrow": true,
            "ibeam": true,
            "hand": true,
            "cross": true,
            "move": true,
            "resize_ns": true,
            "resize_ew": true,
            "resize_nesw": true,
            "resize_nwse": true,
            "unavailable": true,
            "unknown": true
        };
        return allowed[kind] ? kind : "arrow";
    }

    // Bibata Modern Classic, rendered at 64 px from assets/cursors/*.svg.
    function cursorAssetName(kind) {
        var normalized = normalizeCursorKind(kind);
        if (normalized === "unknown") normalized = "arrow";
        return normalized.replace("_", "-") + ".png";
    }

    function cursorSourceForKind(kind) {
        return "qrc:/cursors/" + cursorAssetName(kind);
    }

    function hasMatchingNativeCursor(kind) {
        return view.hasNativeCursorImage && view.nativeCursorKind === view.normalizeCursorKind(kind);
    }

    function cursorHotspotX(kind) {
        if (view.hasMatchingNativeCursor(kind)) return view.nativeCursorHotspotX;
        var normalized = normalizeCursorKind(kind);
        if (normalized === "arrow" || normalized === "unknown") return 7;
        if (normalized === "hand") return 14;
        return 16;
    }

    function cursorHotspotY(kind) {
        if (view.hasMatchingNativeCursor(kind)) return view.nativeCursorHotspotY;
        var normalized = normalizeCursorKind(kind);
        if (normalized === "arrow" || normalized === "unknown") return 2;
        if (normalized === "hand") return 2;
        return 16;
    }

    function qtCursorShape(kind) {
        var normalized = normalizeCursorKind(kind);
        if (normalized === "ibeam") return Qt.IBeamCursor;
        if (normalized === "hand") return Qt.PointingHandCursor;
        if (normalized === "cross") return Qt.CrossCursor;
        if (normalized === "move") return Qt.SizeAllCursor;
        if (normalized === "resize_ns") return Qt.SizeVerCursor;
        if (normalized === "resize_ew") return Qt.SizeHorCursor;
        if (normalized === "resize_nesw") return Qt.SizeBDiagCursor;
        if (normalized === "resize_nwse") return Qt.SizeFDiagCursor;
        if (normalized === "unavailable") return Qt.ForbiddenCursor;
        return Qt.ArrowCursor;
    }

    function updateLocalCursorPrediction(localX, localY) {
        if (!view.isStreamMode || videoContainer.width <= 0 || videoContainer.height <= 0) return;
        var clampedX = Math.max(0, Math.min(videoContainer.width, localX));
        var clampedY = Math.max(0, Math.min(videoContainer.height, localY));
        view.localCursorVisualX = clampedX;
        view.localCursorVisualY = clampedY;
        view.localCursorX = Math.round((clampedX / videoContainer.width) * view.streamWidth);
        view.localCursorY = Math.round((clampedY / videoContainer.height) * view.streamHeight);
        view.localCursorVisible = true;
        view.localCursorInitialized = true;
    }

    function syncPointerLockCursor() {
        if (!view.isStreamMode || videoContainer.width <= 0 || videoContainer.height <= 0) return;
        // Sync to the last known host cursor position so the prediction
        // cursor starts where the remote cursor actually is, not the
        // center of the window.
        var targetX = view.hostCursorVisible ? view.hostCursorX : Math.round(view.streamWidth / 2);
        var targetY = view.hostCursorVisible ? view.hostCursorY : Math.round(view.streamHeight / 2);
        var visualX = (targetX / Math.max(1, view.streamWidth)) * videoContainer.width;
        var visualY = (targetY / Math.max(1, view.streamHeight)) * videoContainer.height;
        view.localCursorVisualX = visualX;
        view.localCursorVisualY = visualY;
        view.localCursorX = targetX;
        view.localCursorY = targetY;
        view.localCursorVisible = true;
        view.localCursorInitialized = true;
        bridge.sendMouseMove(targetX, targetY, videoContainer.width, videoContainer.height, 0, 0, false);
    }

    // The host draws its own pointer into the picture: for the whole
    // session (pointerAlwaysInPicture), or while a button is held because
    // the host says so (a Windows host while a window is moved) or the
    // client found it there during this drag.
    // With the pointer locked the buttons do not come through the stream's
    // mouse area (the lock takes them and sends them itself), so
    // `hostCursorMouseDown` stays false: the host's own word (it says so
    // only while a button is held there) is then enough, or the drawn
    // pointer lay over the one in the picture while a window was dragged.
    function shouldHidePredictedCursor() {
        var hostSaysInPicture = view.agentHostOs === "windows" && view.hostCursorInWindowMoveSize;
        return view.pointerAlwaysInPicture
            || (view.isPointerLocked && hostSaysInPicture)
            || (view.hostCursorMouseDown && (hostSaysInPicture || view.pointerFoundInPicture));
    }

    // The game mouse moves the host's pointer: a game that hides the
    // system's cursor draws its own into the picture, and the host says its
    // cursor is hidden (as the web, src/pointerShown.ts).
    function gameMouseLocked() {
        return view.gameMouseActive && view.isPointerLocked;
    }

    // Hold ESC to unlock cursor properties
    property bool isEscHeld: false
    property bool wasUnlockedByHold: false
    property bool ignoreNextMouseMove: false
    property int lastMouseX: 0
    property int lastMouseY: 0
    property int warpX: -1
    property int warpY: -1
    property bool showLockBanner: false

    // Mouse send throttle — avoids saturating the QML→Rust bridge at high
    // polling rates (1000 Hz mice) which causes main-thread congestion and
    // visible cursor lag.
    property real lastMouseSendTime: 0
    property int pendingMouseX: -1
    property int pendingMouseY: -1
    property int pendingMouseW: 0
    property int pendingMouseH: 0
    property bool mouseSendPending: false

    Timer {
        id: mouseSendTimer
        interval: 4  // ~250 Hz flush rate
        repeat: true
        running: view.isStreamMode
        onTriggered: {
            if (view.mouseSendPending) {
                view.mouseSendPending = false;
                bridge.sendMouseMove(view.pendingMouseX, view.pendingMouseY,
                                     view.pendingMouseW, view.pendingMouseH,
                                     0, 0, view.isPointerLocked);
            }
        }
    }

    function throttledSendMouseMove(localX, localY, w, h) {
        // A macOS window in its own full screen: the host's pointer is kept
        // off the screen's top edge, where macOS slides its menu bar down
        // over the window (not in the picture: a black band) each time the
        // pointer goes up to this window's own bar or full-screen button.
        if (view.hostFullscreen && view.agentHostOs === "macos")
            localY = Math.max(localY, 8 * h / Math.max(1, view.streamHeight));
        var now = Date.now();
        var elapsed = now - view.lastMouseSendTime;
        if (elapsed >= 4) {
            view.lastMouseSendTime = now;
            view.mouseSendPending = false;
            bridge.sendMouseMove(localX, localY, w, h, 0, 0, false);
        } else {
            view.pendingMouseX = localX;
            view.pendingMouseY = localY;
            view.pendingMouseW = w;
            view.pendingMouseH = h;
            view.mouseSendPending = true;
        }
    }

    onIsPointerLockedChanged: {
        if (isPointerLocked) {
            view.syncPointerLockCursor();
            bridge.setPointerLocked(true);
            rootContainer.forceActiveFocus();
            view.showLockBanner = true;
            bannerTimer.restart();
            // Locking the pointer is asking for the keyboard again.
            view.systemKeysPaused = false;
        } else {
            bridge.setPointerLocked(false);
            view.showLockBanner = false;
            bannerTimer.stop();
        }
    }

    // ---- The keyboard of the stream ----
    // The stream view gets the keys while the window is the active one and
    // the view has the focus. When that ends (another window is activated,
    // a dialog takes the focus, the stream ends), the keys still held on
    // the remote computer are let go there: their releases will not come
    // here (moonlight-qt input.cpp notifyFocusLost 273-285: "certain keys
    // used in shortcuts that cause focus loss (such as Alt+Tab) may get
    // stuck down").
    property bool windowActive: win.active
    property bool streamViewFocused: rootContainer.activeFocus
    readonly property bool streamHasKeyboard: view.front && view.isStreamMode && view.windowActive && view.streamViewFocused
    onStreamHasKeyboardChanged: if (!streamHasKeyboard) bridge.releaseAllKeys()
    onWindowActiveChanged: if (!windowActive) systemKeysPaused = false

    // System shortcuts (Alt+Tab, the Super key, ...) go to the remote
    // computer when ViewPrefs.systemKeys says so: the window system is asked
    // for them (bridge.setKeyboardGrab). "fullscreen" and "off" are
    // moonlight-qt's modes (streamingpreferences.h CaptureSysKeysMode);
    // "always" is how RustDesk works. Ctrl+Alt+Esc gives them back to this
    // computer until the picture is clicked again.
    //
    // How depends on the window system (systemKeysKind, from the bridge):
    // - "grab" (X11) and "grab-maybe" (XWayland): a keyboard grab, held only
    //   while the stream view has the keyboard, and in "always" only while
    //   the pointer is over the picture - RustDesk takes the keyboard
    //   between enterView and leaveView the same way
    //   (flutter/lib/desktop/pages/remote_page.dart 850-906).
    // - "compositor" (Wayland): the request stays for as long as the stream
    //   is shown; the compositor applies it while the window has the
    //   keyboard and not otherwise (the protocol's active/inactive). It is
    //   not tied to the window being active or to the pointer here: GNOME
    //   asks the user in a dialog that takes both away from the window, and
    //   taking the request back at that moment would close the dialog.
    // - "window" (Windows, macOS): no system shortcut can be taken; Qt's
    //   own grab while the pointer is locked, as before.
    property string systemKeysKind: "no"
    property bool systemKeysPaused: false
    property bool pointerOverStream: streamMouseArea.containsMouse
    property bool systemKeysGrabbed: false
    property bool systemKeysHintShown: false
    function wantsSystemKeys(kind, mode, shown, hasKeyboard, paused, pointerLocked, fullScreen, pointerOver) {
        if (kind === "window") return hasKeyboard && pointerLocked;
        if (kind === "no" || paused || mode === "off") return false;
        if (kind === "compositor") return shown && (mode === "always" || fullScreen);
        if (!hasKeyboard) return false;
        if (mode === "fullscreen") return fullScreen;
        return pointerLocked || fullScreen || pointerOver;
    }
    readonly property bool systemKeysWanted: wantsSystemKeys(systemKeysKind, ViewPrefs.systemKeys,
        front && isStreamMode && win.visible && view.sessionUiShown, streamHasKeyboard, systemKeysPaused,
        isPointerLocked, win.visibility === Window.FullScreen, pointerOverStream)
    onSystemKeysWantedChanged: {
        if (systemKeysWanted) {
            // Shortly after: a mouse press still being handled holds the
            // grab, and a window just shown has no surface yet.
            keyboardGrabTimer.restart();
        } else {
            keyboardGrabTimer.stop();
            applySystemKeys();
        }
    }
    // A full-screen stream skips the X11 compositor: a frame shows one
    // vblank sooner (Cinnamon at 60 Hz: 36.6 -> 17.8 ms from swap to screen).
    readonly property bool compositorBypassWanted: isStreamMode && win.visibility === Window.FullScreen
    onCompositorBypassWantedChanged: if (front) bridge.setCompositorBypass(compositorBypassWanted)
    // V-Sync only where it can be switched while running (video_helper.cpp
    // set_stream_vsync_helper). Outside a session the window keeps it.
    readonly property bool vsyncSwitchable: Qt.platform.os === "linux"
    readonly property bool streamVsync: !isStreamMode || ViewPrefs.vsync
    onStreamVsyncChanged: if (front) bridge.setStreamVsync(streamVsync)
    // The session bar (SimpleSessionBar.qml).
    readonly property bool barShown: simpleBar.shown
    // A bar across the top is in the way of what sits under it.
    readonly property bool barAtTop: simpleBar.shown && ViewPrefs.barPlace === "top"
    function openBar() { simpleBar.open(); }
    function barCollapsed() {
        view.ignoreMenuHover = true;
        hoverCooldownTimer.restart();
        rootContainer.forceActiveFocus();
    }
    function toggleFullScreen() {
        win.visibility = win.visibility === Window.FullScreen ? Window.Windowed : Window.FullScreen;
    }
    function endSession() {
        view.leaveStream("");
    }

    // The stream shown was opened by an ID: chat and files are there when
    // that computer says so (bridge `sessionOffers`: 1 files, 2 chat).
    property bool byId: false
    property int offers: 0
    // Another computer, reached through the host (bridge `sessionSource`):
    // no chat, there is nobody of Lunaris on it; files when its kind has them.
    property int shownThrough: 0
    readonly property bool filesOffered: shownThrough === 2 || (shownThrough === 0 && (!byId || (offers & 1) !== 0))
    readonly property bool chatOffered: shownThrough === 0 && (!byId || (offers & 2) !== 0)
    readonly property bool filesAllowed: ViewPrefs.fileTransfer && filesOffered
    onFilesOfferedChanged: if (!filesOffered && fileManager.visible) fileManager.close()
    function applySystemKeys() {
        if (systemKeysGrabbed === systemKeysWanted) return;
        systemKeysGrabbed = systemKeysWanted;
        bridge.setKeyboardGrab(systemKeysGrabbed);
        if (systemKeysGrabbed && !systemKeysHintShown && systemKeysKind !== "window") {
            systemKeysHintShown = true;
            view.showToast(I18n.t("System shortcuts go to the remote computer. Ctrl+Alt+Esc gives them back to this computer."));
        }
    }
    function pauseSystemKeys() {
        if (!view.isStreamMode) return;
        var had = systemKeysGrabbed;
        systemKeysPaused = true;
        if (had && systemKeysKind !== "window") view.showToast(I18n.t("System shortcuts are with this computer again. Click the picture to send them to the remote computer."));
    }
    // Presses a key combination on the remote computer: the keys go down in
    // the order given and up in the opposite one (Qt key codes).
    function sendKeyCombo(keys) {
        var i;
        for (i = 0; i < keys.length; i++) bridge.sendKeyEvent(keys[i], 0, true);
        for (i = keys.length - 1; i >= 0; i--) bridge.sendKeyEvent(keys[i], 0, false);
    }
    function showToast(text) {
        shareToast.text = text;
        shareToast.opacity = 1;
        shareToastTimer.restart();
    }

    Item {
        id: rootContainer
        anchors.fill: parent
        focus: true

        // Capture keyboard events globally within root Item
        Keys.onPressed: (event) => {
            if (!view.isStreamMode) {
                event.accepted = false;
                return;
            }
            // Escape pointer lock by holding ESC
            if (event.key === Qt.Key_Escape && view.isPointerLocked) {
                if (!event.isAutoRepeat) {
                    view.isEscHeld = true;
                    escHoldTimer.start();
                }
                event.accepted = true;
                return;
            }

            // An application's window: F11 is this window's full screen.
            if (event.key === Qt.Key_F11 && view.appWindow) {
                if (!event.isAutoRepeat) view.toggleAppFullscreen();
                event.accepted = true;
                return;
            }

            bridge.sendKeyEventAt(event.key, event.modifiers, event.nativeScanCode, true, event.isAutoRepeat);
            event.accepted = true;
        }

        Keys.onReleased: (event) => {
            if (!view.isStreamMode) {
                event.accepted = false;
                return;
            }
            if (event.key === Qt.Key_F11 && view.appWindow) {
                event.accepted = true;
                return;
            }
            if (event.key === Qt.Key_Escape) {
                if (view.wasUnlockedByHold) {
                    view.wasUnlockedByHold = false;
                    event.accepted = true;
                    return;
                }
                if (view.isPointerLocked && view.isEscHeld) {
                    if (!event.isAutoRepeat) {
                        view.isEscHeld = false;
                        escHoldTimer.stop();
                        // Send normal short press ESC to host
                        bridge.sendKeyEvent(Qt.Key_Escape, event.modifiers, true);
                        bridge.sendKeyEvent(Qt.Key_Escape, event.modifiers, false);
                    }
                    event.accepted = true;
                    return;
                }
            }

            bridge.sendKeyEventAt(event.key, event.modifiers, event.nativeScanCode, false, event.isAutoRepeat);
            event.accepted = true;
        }

        // Instantiate our Rust cxx-qt bridge QObject
        StreamBridge {
        id: bridge
        onDeeplinkReceived: (url) => view.linkArrived(url)
        onLinkFailed: (message) => view.linkFailed(message)

        // Handle diagnostic stats sent from Rust
        onStatsUpdated: (ping, decode, frames, bit, requestedCodec, negotiatedCodec, decodeBackend, presentBackend, gpuDecodeEnabled, fallbackReason, packetLossEvents, packetsLost, queueLagEvents, maxQueueLag, connType) => {
            view.pingMs = ping
            view.decodeLatencyMs = decode
            view.fps = frames
            view.bitrateKbps = bit
            view.requestedCodec = requestedCodec || "Unknown"
            view.activeCodec = negotiatedCodec || "Unknown"
            view.activeDecodeBackend = decodeBackend || "Unknown"
            view.activePresentBackend = presentBackend || "Unknown"
            view.gpuDecodeEnabled = gpuDecodeEnabled
            view.decodeFallbackReason = fallbackReason || "None"
            view.packetLossEvents = packetLossEvents
            view.packetsLost = packetsLost
            view.queueLagEvents = queueLagEvents
            view.maxQueueLag = maxQueueLag
            view.connectionType = connType
        }

        onHostCursorUpdated: (x, y, visible, kind, inWindowMoveSize) => {
            view.hostCursorX = x
            view.hostCursorY = y
            view.hostCursorVisible = visible
            view.hostCursorKind = view.normalizeCursorKind(kind)
            view.hostCursorInWindowMoveSize = inWindowMoveSize
            if (!visible) {
                // Only for a locked pointer. Otherwise it is under the
                // person's own mouse and stays (as the web,
                // src/pointerShown.ts streamCursorCss): a Mac can say
                // "hidden" with every message, and the next move showed the
                // pointer again, so it flickered (2026-12-30).
                if (view.isPointerLocked) view.localCursorVisible = false
            } else if (!view.isPointerLocked && !view.localCursorInitialized) {
                view.localCursorX = x
                view.localCursorY = y
                view.localCursorVisualX = (x / Math.max(1, view.streamWidth)) * videoContainer.width
                view.localCursorVisualY = (y / Math.max(1, view.streamHeight)) * videoContainer.height
                view.localCursorVisible = true
                view.localCursorInitialized = true
            }
        }

        onPointerAlwaysInPictureUpdated: (always) => {
            view.pointerAlwaysInPicture = always
        }

        onPointerInPictureUpdated: (maybe, found) => {
            view.pointerMaybeInPicture = maybe
            view.pointerFoundInPicture = found
        }

        onHostCursorImageUpdated: (kind, source, width, height, hotspotX, hotspotY) => {
            view.nativeCursorKind = view.normalizeCursorKind(kind)
            view.nativeCursorSource = source
            view.nativeCursorWidth = Math.max(1, width)
            view.nativeCursorHeight = Math.max(1, height)
            view.nativeCursorHotspotX = hotspotX
            view.nativeCursorHotspotY = hotspotY
            view.hasNativeCursorImage = source !== ""
        }

        onHostOsUpdated: (hostOs) => {
            view.agentHostOs = String(hostOs).toLowerCase()
        }

        onCapabilitiesUpdated: (displaysJson, encodersJson, gpuInfo, hostOs, sourcesJson) => {
            var list = [];
            try { list = JSON.parse(displaysJson); } catch (e) { list = []; }
            view.hostDisplays = Array.isArray(list) ? list : [];
            view.askedDisplay = bridge.streamDisplay();
            var codecs = [];
            try { codecs = JSON.parse(bridge.usableCodecs()); } catch (e) { codecs = []; }
            view.usableCodecs = Array.isArray(codecs) ? codecs : [];
        }

        onViewersUpdated: (json) => {
            var answer = {};
            try { answer = JSON.parse(json); } catch (e) { answer = {}; }
            view.viewerSessions = Array.isArray(answer.viewers) ? answer.viewers : [];
            view.viewerSessionsCanEnd = answer.can_end === true;
        }

        onGameMouseUpdated: (availability) => {
            view.gameMouseAvailability = String(availability)
        }

        onGameMouseInstallDone: (error) => {
            view.gameMouseInstalling = false
            if (error !== "") {
                view.showToast(I18n.t(error))
                return
            }
            view.gameMouseAvailability = "usbip"
            view.showToast(I18n.t("Game mouse driver installed."))
            view.setGameMouse(true)
        }

        onHostInfoUpdated: (gpuInfo, hostOs) => {
            if (gpuInfo !== "") view.agentGpuInfo = gpuInfo
            if (hostOs !== "") view.agentHostOs = String(hostOs).toLowerCase()
        }

        onEncoderStatusUpdated: (encoder, hwType, gpuInfo, requestedEncoder, hostOs, displayId, displayName) => {
            view.activeEncoderName = encoder || "Unknown"
            view.activeEncoderHw = hwType || "Unknown"
            view.agentGpuInfo = gpuInfo || view.agentGpuInfo || "Unknown"
            view.requestedEncoder = requestedEncoder || "auto"
            if (hostOs !== "") view.agentHostOs = String(hostOs).toLowerCase()
            view.activeDisplayId = displayId || ""
            view.activeDisplayName = displayName || ""
        }

        // The locked pointer: where the host's is, moved on by the moves
        // it has not applied yet (src/locked_pointer.rs).
        onLockedCursorMoved: (x, y) => {
            if (!view.isPointerLocked || !view.hostCursorVisible) return
            view.localCursorX = x
            view.localCursorY = y
            view.localCursorVisualX = (x / Math.max(1, view.streamWidth)) * videoContainer.width
            view.localCursorVisualY = (y / Math.max(1, view.streamHeight)) * videoContainer.height
            view.localCursorVisible = true
            view.localCursorInitialized = true
        }

        onSettingsLoaded: (res, fps, codec, bitrate, queueLimit, hostName, disableCuda, inputProtocol, renderBackend) => {
            streamSettings.initialize(res, fps, codec, bitrate, queueLimit, hostName, disableCuda, inputProtocol, renderBackend);
            view.renderBackend = String(renderBackend || (disableCuda ? "software" : "auto_gpu")).toLowerCase();
            view.useCuda = view.renderBackend !== "software";
            view.activeInputProtocol = String(inputProtocol).toLowerCase();
            var parts = res.split("x");
            if (parts.length === 2) {
                view.streamWidth = parseInt(parts[0]);
                view.streamHeight = parseInt(parts[1]);
            }
        }

        onShareStatus: (message) => {
            shareToast.text = I18n.t(message);
            shareToast.opacity = 1;
            shareToastTimer.restart();
        }

        onStreamFailed: (message) => {
            console.log("Stream failed: " + message);
            // Launched for one stream: nothing to go back to. Otherwise the
            // home says why (translated there).
            view.leaveStream(message);
        }

        // The source being shown could not be connected, or closed: the
        // stream is over, with the host's reason when it gave one.
        onSourceStatus: (status, reason) => {
            console.log("Source " + status + ": " + reason);
            if (status === "starting" && view.startingTries < 15) {
                view.startingTries++;
                if (reason !== "") view.title = reason;
                startingRetry.restart();
                return;
            }
            var failed = status === "failed";
            var message = reason !== ""
                ? I18n.t(failed ? "Could not connect to the other computer: %1" : "The other computer closed the session: %1").arg(I18n.tError(reason))
                : I18n.t(failed ? "Could not connect to the other computer." : "The other computer closed the session.");
            view.leaveStream(message);
        }

    }

    // Periodic timer to poll statistics from Rust backend
    Timer {
        interval: 1000
        running: view.isStreamMode
        repeat: true
        onTriggered: {
            bridge.pollStats();
            if (view.byId) view.offers = bridge.sessionOffers();
        }
    }

    // What the host says of its pointer. With the pointer locked the cursor
    // is put back where the host's is with each of its positions (250 a
    // second from a Windows host) are taken at that rate, by the system's
    // clock. A `Timer` fires on the scene graph's animation ticks only, and
    // the cursor then stood still on one frame in six and moved in uneven
    // steps (2026-12-07).
    PreciseTimer {
        interval: view.isPointerLocked ? 4 : 16
        running: view.isStreamMode
        onTriggered: bridge.pollCursor()
    }

    // Timer to track holding ESC key to unlock cursor
    Timer {
        id: escHoldTimer
        interval: 1200
        running: false
        repeat: false
        onTriggered: {
            view.pauseSystemKeys();
            view.isPointerLocked = false;
            view.wasUnlockedByHold = true;
            view.isEscHeld = false;
            view.openBar();
        }
    }

    // Timer to auto-hide pointer lock banner notification after 3 seconds
    Timer {
        id: bannerTimer
        interval: 3000
        running: false
        repeat: false
        onTriggered: {
            view.showLockBanner = false;
        }
    }

    // Timer to cooldown hover trigger on collapse click
    Timer {
        id: hoverCooldownTimer
        interval: 1500
        running: false
        repeat: false
        onTriggered: {
            view.ignoreMenuHover = false;
        }
    }

    // Timer to defer keyboard grab to bypass active mouse press grab state
    Timer {
        id: keyboardGrabTimer
        interval: 150
        running: false
        repeat: false
        onTriggered: view.applySystemKeys()
    }

    // Streaming Player View Container
    Item {
        id: streamView
        anchors.fill: parent
        clip: true
        visible: view.isStreamMode
        focus: view.isStreamMode

        // The picture's box, sized by the display mode (Display settings):
        // fit keeps the whole picture, fill covers the window (edges cropped),
        // stretch ignores the aspect ratio, native is one stream pixel per
        // device pixel. Input is mapped through this box, so it stays right.
        Item {
            id: videoContainer
            // A locked pointer's moves are scaled to the stream by the
            // picture's size, not the window's (bars, 1:1 on Retina).
            onWidthChanged: bridge.setPictureArea(width, height)
            onHeightChanged: bridge.setPictureArea(width, height)
            readonly property real aspect: view.streamWidth / Math.max(1, view.streamHeight)
            readonly property real parentAspect: parent.width / Math.max(1, parent.height)
            // An application's window is drawn one stream pixel per device
            // pixel, never stretched nor scaled (scaled text is blurred):
            // centred when it fits this window; a little larger (maximised on
            // its host, whose screen is taller than this window maximised
            // here), its top left corner shown and the rest cut at the
            // bottom and right edges. Much larger: scaled down whole.
            readonly property string mode: !view.appWindow ? ViewPrefs.displayMode
                : (view.streamWidth / Screen.devicePixelRatio <= parent.width * 1.05 + 0.5
                   && view.streamHeight / Screen.devicePixelRatio <= parent.height * 1.05 + 0.5) ? "native" : "fit"
            readonly property bool cutAtEdges: view.appWindow && mode === "native"
            x: cutAtEdges ? Math.max(0, (parent.width - width) / 2) : (parent.width - width) / 2
            // Maximised here, the host's window as tall as its screen lets
            // it be (macOS keeps windows off its Dock): at the top, what is
            // left below.
            y: (cutAtEdges || view.appMaximized) ? (view.appMaximized ? 0 : Math.max(0, (parent.height - height) / 2))
                : (parent.height - height) / 2
            width: {
                switch (mode) {
                case "stretch": return parent.width;
                case "native": return view.streamWidth / Screen.devicePixelRatio;
                case "fill": return parentAspect > aspect ? parent.width : parent.height * aspect;
                default: return parentAspect > aspect ? parent.height * aspect : parent.width;
                }
            }
            height: {
                switch (mode) {
                case "stretch": return parent.height;
                case "native": return view.streamHeight / Screen.devicePixelRatio;
                case "fill": return parentAspect > aspect ? parent.width / aspect : parent.height;
                default: return parentAspect > aspect ? parent.height : parent.width / aspect;
                }
            }

            // A macOS host's window: its title bar's close, minimise and
            // zoom buttons, drawn over the "shared" button macOS puts there
            // while the window is streamed (that button's menu is another
            // program's, not in the picture). They take the press here, not
            // the host (whose pointer is a moment behind): what the button
            // does is done here. Drawn for a screen of scale 1 (one point a
            // stream pixel).
            Item {
                id: macButtons
                z: 5
                visible: view.appWindow && view.agentHostOs === "macos" && view.isStreamMode
                    && view.appWindowSized && !view.hostFullscreen
                readonly property real unit: parent.width / Math.max(1, view.streamWidth)
                x: 6 * unit
                y: 3 * unit
                width: 56 * unit
                height: 22 * unit
                HoverHandler { id: macButtonsHover }
                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.LeftButton
                    hoverEnabled: true
                    // The button pressed: the third of the box it is in (the
                    // gaps between them too).
                    function buttonAt(x) { return Math.max(0, Math.min(2, Math.floor(x / (width / 3)))); }
                    property int pressedButton: -1
                    onPressed: (mouse) => { pressedButton = buttonAt(mouse.x); }
                    onReleased: (mouse) => {
                        var b = pressedButton;
                        pressedButton = -1;
                        if (!containsMouse || b !== buttonAt(mouse.x)) return;
                        if (b === 0) win.close();
                        else if (b === 1) win.showMinimized();
                        else view.toggleMaximized(win);
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    radius: height / 2
                    color: "#2a2a2a"
                }
                Row {
                    anchors.centerIn: parent
                    spacing: 8 * macButtons.unit
                    Repeater {
                        model: [ { c: "#ff5f57", g: "\u00d7" }, { c: "#febc2e", g: "\u2212" }, { c: "#28c840", g: "+" } ]
                        Rectangle {
                            width: 12 * macButtons.unit
                            height: width
                            radius: width / 2
                            color: modelData.c
                            border.color: Qt.darker(modelData.c, 1.25)
                            border.width: Math.max(0.5, 0.5 * macButtons.unit)
                            Text {
                                anchors.centerIn: parent
                                visible: macButtonsHover.hovered
                                text: modelData.g
                                color: "#4d0000"
                                opacity: 0.75
                                font.pixelSize: 10 * macButtons.unit
                                font.bold: true
                            }
                        }
                    }
                }
            }

            // Video Output Area
            VideoOutput {
                id: videoOutput
                anchors.fill: parent
                fillMode: VideoOutput.Stretch
                // Always shown, under the native video items: they cover it
                // while they present. Hiding it and showing it again (when a
                // native path fails mid-stream and frames fall back to the
                // video sink) left it black.
                visible: true
            }

            GpuVideoItem {
                session: view.session
                id: gpuVideoItem
                anchors.fill: parent
                visible: gpuVideoItem.cudaSupported && view.useCuda && gpuVideoItem.cudaActive
            }

            D3D11VideoItem {
                session: view.session
                id: d3d11VideoItem
                anchors.fill: parent
                visible: d3d11VideoItem.d3d11Supported && view.useCuda && d3d11VideoItem.d3d11Active
            }

            VaapiDmabufVideoItem {
                session: view.session
                id: vaapiDmabufVideoItem
                anchors.fill: parent
                visible: vaapiDmabufVideoItem.dmabufSupported && view.useCuda && vaapiDmabufVideoItem.dmabufActive
            }

            IOSurfaceVideoItem {
                session: view.session
                id: ioSurfaceVideoItem
                anchors.fill: parent
                visible: ioSurfaceVideoItem.surfaceSupported && view.useCuda && ioSurfaceVideoItem.surfaceActive
            }

            // The host window's corners (10 points round on macOS, one point
            // a stream pixel): cleared to the desktop under this window.
            RoundCorners {
                anchors.fill: parent
                z: 10
                radius: view.roundHostWindow ? 10 * parent.width / Math.max(1, view.streamWidth) : 0
            }


        }

        // Until the first picture (an application's window, or the whole
        // screen): what is being opened and a moving bar, not black.
        Rectangle {
            id: appLoading
            anchors.fill: parent
            visible: view.isStreamMode && !view.appPicture
            color: "#202124"
            Column {
                anchors.centerIn: parent
                spacing: 14
                width: Math.min(parent.width * 0.6, 320)
                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    color: "#e8eaed"
                    font.pixelSize: 15
                    text: view.appWindow
                        ? (view.title !== "" && view.title !== "Lunaris" ? view.title : I18n.t("Starting…"))
                        : (streamSettings.hostName ? I18n.t("Connecting to %1…").arg(streamSettings.hostName) : I18n.t("Connecting…"))
                }
                Rectangle {
                    id: loadingTrack
                    width: parent.width
                    height: 4
                    radius: 2
                    color: "#3c4043"
                    clip: true
                    Rectangle {
                        width: loadingTrack.width * 0.35
                        height: parent.height
                        radius: 2
                        color: "#8ab4f8"
                        NumberAnimation on x {
                            running: appLoading.visible
                            from: -loadingTrack.width * 0.35
                            to: loadingTrack.width
                            duration: 1100
                            loops: Animation.Infinite
                            easing.type: Easing.InOutQuad
                        }
                    }
                }
            }
        }

        // The decoder's first picture of this stream (a stream started again,
        // for an application's next window or after a reconnect, shows the
        // bar again).
        Timer {
            interval: 50
            repeat: true
            running: view.isStreamMode
            onTriggered: view.appPicture = bridge.hasPicture()
        }

        // Full-window mouse input overlay — must cover the ENTIRE window,
        // not just videoContainer, so clicks in letterbox areas (e.g., taskbar)
        // are captured and correctly mapped to the remote desktop.
        MouseArea {
            id: streamMouseArea
            objectName: "streamMouseArea"
            anchors.fill: parent
            hoverEnabled: true
            // App window mode: the pointer back over the main window, whose
            // moves are relative to it again (a dialog window had it).
            onEntered: {
                if (view.appWindow && view.appWindowId !== "")
                    bridge.sendWindowCommand(JSON.stringify({ type: "pointer_window", id: view.appWindowId }));
            }
            acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
            // While HostCursor drives this item's cursor, keep the binding
            // constant so it never overwrites the pixmap cursor.
            // (HostCursor sets a blank cursor while `hidden`; with "show
            // local cursor" the binding itself is blank while the host's
            // pointer is in the picture.)
            cursorShape: view.useHostHardwareCursor ? Qt.ArrowCursor
                : (view.isPointerLocked || view.hideLocalCursor || view.shouldHidePredictedCursor()) ? Qt.BlankCursor : view.qtCursorShape(view.hostCursorKind)

            onPositionChanged: (mouse) => {
                if (mouse.y >= 50 && view.ignoreMenuHover) {
                    view.ignoreMenuHover = false;
                }
                
                if (!view.isPointerLocked) {
                    // Map window coordinates to videoContainer-local coordinates
                    var mapped = streamView.mapToItem(videoContainer, mouse.x, mouse.y);
                    view.updateLocalCursorPrediction(mapped.x, mapped.y);
                    view.throttledSendMouseMove(mapped.x, mapped.y, videoContainer.width, videoContainer.height);
                }
            }

            onPressed: (mouse) => {
                // A macOS host's title bar buttons drawn here (macButtons,
                // under this area): theirs.
                if (macButtons.visible) {
                    var b = macButtons.mapFromItem(streamMouseArea, mouse.x, mouse.y);
                    if (b.x >= 0 && b.y >= 0 && b.x < macButtons.width && b.y < macButtons.height) {
                        mouse.accepted = false;
                        return;
                    }
                }
                rootContainer.forceActiveFocus();
                view.framePress = view.appWindow && !view.hostFullscreen
                    && view.frameAction(win, view.appWindowId, mouse, true);
                if (view.framePress) return;
                if (view.appWindow && mouse.button === Qt.LeftButton) {
                    view.pressedWindowId = view.appWindowId;
                    view.pressedWindow = win;
                }
                // The game mouse moves only a locked pointer: a click locks it.
                if (view.gameMouseActive && !view.isPointerLocked) {
                    view.isPointerLocked = true;
                    return;
                }
                // A click in the picture sends the system shortcuts again.
                view.systemKeysPaused = false;
                view.hostCursorMouseDown = true;
                if (!view.isPointerLocked) {
                    var mapped = streamView.mapToItem(videoContainer, mouse.x, mouse.y);
                    view.updateLocalCursorPrediction(mapped.x, mapped.y);
                    bridge.sendMouseClick(getButtonCode(mouse.button), true);
                }
            }

            onReleased: (mouse) => {
                if (mouse.button === Qt.LeftButton) {
                    view.pressedWindowId = "";
                    view.pressedWindow = null;
                }
                if (view.framePress) {
                    view.framePress = false;
                    return;
                }
                view.hostCursorMouseDown = mouse.buttons !== 0;
                // The pointer was found for the drag that ends here.
                if (!(mouse.buttons & Qt.LeftButton)) view.pointerFoundInPicture = false;
                if (!view.isPointerLocked) {
                    var mapped = streamView.mapToItem(videoContainer, mouse.x, mouse.y);
                    view.updateLocalCursorPrediction(mapped.x, mapped.y);
                    bridge.sendMouseClick(getButtonCode(mouse.button), false);
                }
            }

            onWheel: (wheel) => {
                if (!view.isPointerLocked) {
                    bridge.sendMouseWheel(wheel.angleDelta.x, wheel.angleDelta.y);
                }
            }

            function getButtonCode(btn) {
                if (btn === Qt.LeftButton) return 1;
                if (btn === Qt.MiddleButton) return 2;
                if (btn === Qt.RightButton) return 3;
                return 0;
            }
        }

        // Full screen (F11), shown while the pointer is near the picture's top
        // edge (over the title bar). Above the input area, which takes every
        // other press.
        AppFullscreenButton {
            z: 20
            readonly property bool near: streamMouseArea.containsMouse
                && streamMouseArea.mouseY - videoContainer.y < 48
                && streamMouseArea.mouseY >= videoContainer.y
            visible: view.appWindow && view.isStreamMode && view.appPicture && (near || hovered)
            full: view.hostFullscreen || view.appFullscreen
            pictureX: videoContainer.x
            pictureY: videoContainer.y
            pictureWidth: Math.min(parent.width, videoContainer.width)
            onPressed: view.toggleAppFullscreen()
        }

        HostCursor {
            objectName: "hostCursor"
            target: streamMouseArea
            active: view.useHostHardwareCursor
            hidden: !view.localCursorVisible || view.shouldHidePredictedCursor()
            source: view.hasMatchingNativeCursor(view.hostCursorKind) ? view.nativeCursorSource : view.cursorSourceForKind(view.hostCursorKind)
            cursorWidth: view.hasMatchingNativeCursor(view.hostCursorKind) ? view.nativeCursorWidth : 32
            cursorHeight: view.hasMatchingNativeCursor(view.hostCursorKind) ? view.nativeCursorHeight : 32
            hotspotX: view.cursorHotspotX(view.hostCursorKind)
            hotspotY: view.cursorHotspotY(view.hostCursorKind)
        }

        Image {
            id: hostCursorOverlay
            objectName: "hostCursorOverlay"
            source: view.hasMatchingNativeCursor(view.hostCursorKind) ? view.nativeCursorSource : view.cursorSourceForKind(view.hostCursorKind)
            width: view.hasMatchingNativeCursor(view.hostCursorKind) ? view.nativeCursorWidth : 32
            height: view.hasMatchingNativeCursor(view.hostCursorKind) ? view.nativeCursorHeight : 32
            fillMode: Image.PreserveAspectFit
            smooth: true
            mipmap: false
            cache: false
            asynchronous: false
            visible: view.isStreamMode
                && view.hideLocalCursor
                && view.isPointerLocked
                && view.localCursorVisible
                && !view.shouldHidePredictedCursor()
            x: videoContainer.x + Math.max(0, Math.min(videoContainer.width, view.localCursorVisualX)) - view.cursorHotspotX(view.hostCursorKind)
            y: videoContainer.y + Math.max(0, Math.min(videoContainer.height, view.localCursorVisualY)) - view.cursorHotspotY(view.hostCursorKind)
            z: 200
        }

    // The stats: in an application's window (no session bar) the line in
    // its corner, else the stats panel.
    Shortcut {
        sequence: "Ctrl+Alt+Shift+S"
        enabled: view.front
        onActivated: {
            if (view.appWindow && !view.sessionUiShown) ViewPrefs.appWindowStats = !ViewPrefs.appWindowStats;
            else view.keepStats(!view.showStats);
        }
    }

    // Global Shortcut to escape pointer lock (always active regardless of focus)
    Shortcut {
        sequences: ["Ctrl+Alt+Escape", "Ctrl+Alt+Esc"]
        enabled: view.front
        onActivated: {
            view.pauseSystemKeys();
            view.isPointerLocked = false;
            view.openBar();
        }
    }



    // An application's window: frames a second, ping and decode time in its
    // bottom left corner, small, letting the pointer through.
    Rectangle {
        id: appWindowStats
        objectName: "appWindowStats"
        visible: view.appWindow && !view.sessionUiShown && view.isStreamMode && ViewPrefs.appWindowStats
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        anchors.margins: 6
        z: 300
        width: appStatsText.implicitWidth + 12
        height: appStatsText.implicitHeight + 6
        radius: 4
        color: "#99000000"
        Text {
            id: appStatsText
            anchors.centerIn: parent
            textFormat: Text.PlainText
            color: view.fps > 0 && view.fps < 30 ? "#fb923c" : "#ffffff"
            font.pixelSize: 11
            font.family: "monospace"
            text: view.fps.toFixed(0) + " FPS · " + I18n.t("Ping") + " " + view.pingStatText(view.pingMs)
                + " · " + I18n.t("Decode") + " " + Number(view.decodeLatencyMs).toFixed(1) + " ms"
        }
    }

    // Stats overlay: what tells how the session is doing, and a line for
    // each thing that is wrong (shown only then).
    Rectangle {
        id: statsOverlay
        objectName: "statsOverlay"
        visible: view.showStats
        anchors.right: parent.right
        anchors.top: parent.top

        // Push down smoothly when menu is active to avoid overlap
        anchors.topMargin: view.barAtTop ? 72 : 16
        Behavior on anchors.topMargin {
            NumberAnimation { duration: 250; easing.type: Easing.OutCubic }
        }

        anchors.rightMargin: 16
        // Wide enough for "h264_nvenc · RTX 2060" beside its label.
        width: 260
        height: statsColumn.implicitHeight + 24
        radius: 12
        // Dense enough to be read over a white window.
        color: Theme.live.surfaceA(0.88)
        border.color: Theme.live.ink(0.08)
        border.width: 1

        readonly property color good: "#4ade80"
        readonly property color warn: "#fb923c"
        // As the web client: LAN, VPN (green), the internet (yellow),
        // a relay (orange).
        readonly property color netColor: /^(LAN|VPN|Direct)$/.test(view.connectionType) ? good
            : view.connectionType.indexOf("Relay") === 0 ? warn : "#facc15"
        // Rows: [label, value, colour ("" = normal), shown]
        // Ping: to the agent and back, plus from the agent to the computer
        // it shows and back when it shows another (the bridge adds them).
        readonly property var rows: [
            [I18n.t("Ping"), view.pingStatText(view.pingMs), "", true],
            ["FPS", view.fps.toFixed(0), "", true],
            [I18n.t("Bitrate"), (view.bitrateKbps / 1000).toFixed(1) + " Mbps", "", true],
            ["Codec", view.activeCodec.toUpperCase(), "", true],
            [I18n.t("Encode"), view.encodeStatText(view.activeEncoderName, view.activeEncoderHw, view.agentGpuInfo), "", true],
            [I18n.t("Decode"), view.decodeStatText(view.activeDecodeBackend, view.decodeLatencyMs), "", true],
            [I18n.t("Network"), view.connectionType === "Direct" ? I18n.t("Direct") : view.connectionType, statsOverlay.netColor, true],
            [I18n.t("Packets lost"), String(view.packetsLost), statsOverlay.warn, view.packetsLost > 0],
            [I18n.t("Late frames"), String(view.queueLagEvents), statsOverlay.warn, view.queueLagEvents > 0],
            [I18n.t("Drawn by"), view.activePresentBackend, statsOverlay.warn, view.activePresentBackend.indexOf("CPU") !== -1],
            [I18n.t("Fallback"), view.decodeFallbackReason, statsOverlay.warn, view.decodeFallbackReason !== "None" && view.decodeFallbackReason !== ""]
        ]

        Column {
            id: statsColumn
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 12
            spacing: 6

            Repeater {
                model: statsOverlay.rows.length
                Item {
                    readonly property var row: statsOverlay.rows[index]
                    visible: row[3]
                    height: visible ? 15 : 0
                    anchors.left: parent ? parent.left : undefined
                    anchors.right: parent ? parent.right : undefined
                    Text {
                        id: statLabel
                        textFormat: Text.PlainText
                        text: row[0]
                        color: Theme.live.textMuted
                        font.pixelSize: 11
                        anchors.left: parent.left
                    }
                    Text {
                        textFormat: Text.PlainText
                        text: row[1]
                        color: row[2] !== "" ? row[2] : Theme.live.textStrong
                        font.pixelSize: 11
                        font.bold: true
                        anchors.right: parent.right
                        width: parent.width - statLabel.width - 10
                        horizontalAlignment: Text.AlignRight
                        // What is too long loses its middle: the
                        // encoder's name and the end of the GPU's stay.
                        elide: Text.ElideMiddle
                    }
                }
            }
        }
    }

    // Interactive Notch/Floating trigger button when menu is hidden
    Rectangle {
        id: menuTrigger
        anchors.top: parent.top
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.topMargin: 4
        width: 80
        height: 24
        radius: 12
        
        color: triggerMouseArea.containsMouse ? Theme.live.surfaceA(0.8) : Qt.rgba(0, 0, 0, 0.05)
        border.color: triggerMouseArea.containsMouse ? Theme.live.accentA(0.35) : Theme.live.ink(0.04)
        border.width: 1
        // The bar at a side has its own tab, the round button needs none.
        visible: view.sessionUiShown && !view.barShown && !view.isPointerLocked && ViewPrefs.barPlace === "top"
        
        opacity: triggerMouseArea.containsMouse ? 1.0 : 0.25
        
        Behavior on opacity {
            NumberAnimation { duration: 150 }
        }
        Behavior on color {
            ColorAnimation { duration: 150 }
        }
        Behavior on border.color {
            ColorAnimation { duration: 150 }
        }

        // Allow dragging the window by holding and dragging the notch
        DragHandler {
            target: null
            onActiveChanged: {
                if (active) {
                    win.startSystemMove();
                }
            }
        }

        Text {
            anchors.centerIn: parent
            text: "▼ " + I18n.t("Menu")
            font.pixelSize: 9
            font.bold: true
            color: triggerMouseArea.containsMouse ? Theme.live.accentFg : Theme.live.ink(0.25)
            
            Behavior on color {
                ColorAnimation { duration: 150 }
            }
        }

        MouseArea {
            id: triggerMouseArea
            anchors.fill: parent
            hoverEnabled: true
            onClicked: {
                view.openBar();
            }
        }
    }

    // The stream's settings, which the session bar's menus show and change.
    StreamSettings {
        id: streamSettings
        refreshHz: bridge.screenRefreshRate()
        onChanged: (res, fps, codec, bitrate, queueLimit, disableCuda, renderBackend, inputProtocol) => {
            view.renderBackend = renderBackend;
            view.useCuda = view.renderBackend !== "software";
            view.activeInputProtocol = String(inputProtocol).toLowerCase();
            bridge.updateStreamConfigWithBackend(res, fps, codec, bitrate, queueLimit, disableCuda, view.renderBackend, inputProtocol);
            var parts = res.split("x");
            if (parts.length === 2) {
                view.streamWidth = parseInt(parts[0]);
                view.streamHeight = parseInt(parts[1]);
            }
        }
    }

    // The session bar.
    SimpleSessionBar {
        id: simpleBar
        objectName: "simpleBar"
        anchors.fill: parent
        z: 960
        visible: view.isStreamMode && view.sessionUiShown
        hostName: streamSettings.hostName
        pingMs: view.pingMs
        place: ViewPrefs.barPlace
        spotX: ViewPrefs.barSpotX
        spotY: ViewPrefs.barSpotY
        pinned: ViewPrefs.barPinned
        settings: streamSettings
        hostOs: view.agentHostOs
        displays: view.hostDisplays
        usableCodecs: view.usableCodecs
        askedDisplay: view.askedDisplay
        fullScreen: win.visibility === Window.FullScreen
        soundOn: ViewPrefs.audioEnabled
        pointerLocked: view.isPointerLocked
        localCursorOn: !view.hideLocalCursor
        gameMouseOffered: view.gameMouseOffered
        gameMouseOn: view.gameMouseActive
        gameMouseWhy: view.gameMouseWhy
        statsOn: view.showStats
        vsyncOffered: view.vsyncSwitchable
        vsyncOn: ViewPrefs.vsync
        chatOpen: chatPanel.opened
        chatOffered: view.chatOffered
        filesOffered: view.filesOffered
        chatUnread: chatPanel.unread
        sessions: view.viewerSessions
        sessionsCanEnd: view.viewerSessionsCanEnd

        onChatToggled: chatPanel.toggle()
        onSessionsOpened: bridge.requestViewers()
        onSessionEndRequested: (id) => bridge.endViewer(id)

        // The list is asked for again every 3 s while it is open.
        Timer {
            interval: 3000
            repeat: true
            running: simpleBar.sub === "sessions" && simpleBar.menu !== ""
            onTriggered: bridge.requestViewers()
        }
        onFilesRequested: {
            if (!ViewPrefs.fileTransfer) {
                view.showToast(I18n.t("File transfer is turned off in the session settings"));
                return;
            }
            fileManager.openCurrent();
        }
        onKeysRequested: (keys) => {
            view.sendKeyCombo(keys);
            rootContainer.forceActiveFocus();
        }
        onQualityPicked: (preset) => streamSettings.applyQuality(preset)
        onSettingPicked: (name, value) => streamSettings.set(name, value)
        onDisplayPicked: (id) => {
            view.askedDisplay = id;
            bridge.setStreamDisplay(id, 0);
        }
        onVirtualOpened: (fps, others) => {
            var id = others === "off" ? "virtual:alone" : "virtual";
            // The bar shows the new rate; the bridge starts the session again once.
            if (streamSettings.fpsPresets.indexOf(fps) !== -1) streamSettings.fps = fps;
            view.askedDisplay = id;
            bridge.setStreamDisplay(id, fps);
        }
        onFullscreenToggled: view.toggleFullScreen()
        onSoundToggled: ViewPrefs.audioEnabled = !ViewPrefs.audioEnabled
        onLockToggled: view.isPointerLocked = !view.isPointerLocked
        onLocalCursorToggled: view.hideLocalCursor = !view.hideLocalCursor
        onGameMouseToggled: view.setGameMouse(!view.gameMouseActive)
        onStatsToggled: view.keepStats(!view.showStats)
        onVsyncToggled: ViewPrefs.vsync = !ViewPrefs.vsync
        onPinnedToggled: ViewPrefs.barPinned = !ViewPrefs.barPinned
        onPlacePicked: (place) => { ViewPrefs.barPlace = place; simpleBar.open(); }
        onSpotMoved: (x, y) => { ViewPrefs.barSpotX = x; ViewPrefs.barSpotY = y; }
        onSessionSettingsRequested: {
            if (sessionSettings.opened) sessionSettings.close();
            else sessionSettings.open();
        }
        onEndRequested: view.endSession()
        onCollapsed: view.barCollapsed()
    }

    // Files dropped on the stream go to the remote computer.
    DropArea {
        anchors.fill: parent
        enabled: view.isStreamMode && !fileManager.visible
        keys: ["text/uri-list"]
        onEntered: (drag) => { dropHint.visible = view.filesAllowed; }
        onExited: dropHint.visible = false
        onDropped: (drop) => {
            dropHint.visible = false;
            if (!drop.hasUrls) return;
            if (!view.filesOffered) {
                view.showToast(view.byId ? I18n.t("That computer does not take files from someone who connects by its ID.") : I18n.t("Files cannot be sent to a computer of this type."));
                return;
            }
            if (!ViewPrefs.fileTransfer) {
                shareToast.text = I18n.t("File transfer is turned off in the session settings");
                shareToast.opacity = 1;
                shareToastTimer.restart();
                return;
            }
            // To the computer's Downloads/Lunaris, and named in the chat when
            // they are there (as on the web client).
            if (view.chatOffered) {
                chatPanel.open();
                chatPanel.sendFiles(drop.urls.map(function (u) { return u.toString(); }));
            } else {
                fileManager.open();
            }
            drop.accept();
        }
    }
    Rectangle {
        id: dropHint
        visible: false
        anchors.fill: parent
        anchors.margins: 16
        z: 900
        radius: 16
        color: Qt.rgba(37 / 255, 99 / 255, 235 / 255, 0.18)
        border.color: Theme.live.accent
        border.width: 2
        Text {
            anchors.centerIn: parent
            text: I18n.t("Drop to send to the remote computer (Downloads/Lunaris)")
            color: "#ffffff"
            font.pixelSize: 18
            font.weight: Font.DemiBold
        }
    }

    // Files of the remote computer (its own connection): from the session
    // menu, or files dropped on the stream.
    FileManager {
        id: fileManager
        anchors.fill: parent
        z: 960
    }

    // The chat of the computer shown (the bar's Chat button).
    ChatPanel {
        id: chatPanel
        objectName: "chatPanel"
        z: 955
        enabled: view.isStreamMode
        hostName: streamSettings.hostName
        filesAllowed: view.filesAllowed
        onBrowseRequested: fileManager.openCurrent()
        onClosed: if (view.isStreamMode) rootContainer.forceActiveFocus()
    }

    // This device's settings for the session (the menu's gear).
    SessionSettings {
        id: sessionSettings
        showStats: view.showStats
        renderBackend: view.renderBackend
        systemKeysKind: view.systemKeysKind
        vsyncSwitchable: view.vsyncSwitchable
        gameMouseOffered: view.gameMouseOffered
        coverOffered: view.shownThrough === 0 && (view.agentHostOs === "windows" || view.agentHostOs === "" || view.agentHostOs === "unknown")
        microphoneOffered: view.shownThrough === 0 && !view.byId
        gameMouseAvailability: view.gameMouseAvailability
        gameMouseInstalling: view.gameMouseInstalling
        gameMouseOn: view.gameMouseActive
        onGameMouseToggled: (on) => view.setGameMouse(on)
        onStatsToggled: (on) => view.keepStats(on)
        onRenderBackendPicked: (backend) => streamSettings.set("renderBackend", backend)
        onClosed: if (view.isStreamMode) rootContainer.forceActiveFocus()
    }

    // Clipboard/file sharing news (progress, saved, errors).
    Rectangle {
        id: shareToast
        objectName: "shareToast"
        property alias text: shareToastText.text
        visible: opacity > 0 && view.isStreamMode
        opacity: 0
        z: 950
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottomMargin: 72
        width: Math.min(parent.width - 48, shareToastText.implicitWidth + 36)
        height: 40
        radius: 20
        color: Qt.rgba(17 / 255, 17 / 255, 20 / 255, 0.92)
        border.color: Theme.live.borderStrong
        Behavior on opacity { NumberAnimation { duration: 200 } }
        Text {
            id: shareToastText
            textFormat: Text.PlainText
            anchors.centerIn: parent
            width: parent.width - 32
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideMiddle
            color: Theme.live.textStrong
            font.pixelSize: 13
        }
        Timer { id: shareToastTimer; interval: 4000; onTriggered: shareToast.opacity = 0 }
    }

    // Pointer Lock Banner Notification
    Rectangle {
        id: pointerLockBanner
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottomMargin: 32
        width: 320
        height: 36
        radius: 6
        color: Theme.live.surfaceA(0.9)
        border.color: Theme.live.accentFg
        border.width: 1
        visible: view.isPointerLocked && !view.isEscHeld && view.showLockBanner

        Text {
            anchors.centerIn: parent
            text: I18n.t("Pointer locked. Hold Esc to release it.")
            font.pixelSize: 11
            color: Theme.live.textStrong
        }
    }

    // ESC Hold Unlock Progress Bar (Glassmorphic)
    Rectangle {
        id: escUnlockProgress
        anchors.top: parent.top
        anchors.topMargin: 48
        anchors.horizontalCenter: parent.horizontalCenter
        width: 280
        height: 52
        radius: 10
        color: Theme.live.surfaceA(0.92)
        border.color: Theme.live.accentA(0.35)
        border.width: 1.2
        visible: view.isEscHeld && view.isPointerLocked
        z: 99999

        Column {
            anchors.centerIn: parent
            spacing: 6

            Text {
                text: I18n.t("Hold Esc a moment longer to release the pointer…")
                font.pixelSize: 11
                font.bold: true
                color: Theme.live.textStrong
                anchors.horizontalCenter: parent.horizontalCenter
            }

            Rectangle {
                width: 240
                height: 4
                color: Theme.live.ink(0.12)
                radius: 2
                anchors.horizontalCenter: parent.horizontalCenter

                Rectangle {
                    id: progressBarInner
                    width: 0
                    height: parent.height
                    color: Theme.live.accent
                    radius: 2

                    Behavior on width {
                        NumberAnimation { duration: 1200 }
                    }
                }
            }
        }

        onVisibleChanged: {
            if (visible) {
                progressBarInner.width = 240;
            } else {
                progressBarInner.width = 0;
            }
        }
    }
    }

    }

    property bool isStreamMode: false
    property int streamWidth: 1920
    property int streamHeight: 1080

    // ── App window mode ─────────────────────────────────────────────────
    // One window of an application on the host (`--app-id`, a `window:`
    // display): this window stands for it, as a window of this computer.
    // Its frame is this computer's; it has the host window's title and
    // size, and resizing, closing and focusing it do the same there. No
    // session bar, unless the application went fullscreen (a game).
    property bool appWindow: false
    // The current stream has shown a picture (the loading bar until then).
    property bool appPicture: false
    // The host's window covers its screen: this one is fullscreen too.
    property bool hostFullscreen: false
    // A session of the host's whole screen was opened for the window gone
    // full screen (openFullRemote): once until it leaves full screen.
    property bool fullRemoteOpened: false
    // Hidden while that session is open (fullRemoteWatch).
    property bool hiddenForFullRemote: false
    property int visibilityBeforeHostFullscreen: Window.Windowed
    readonly property bool sessionUiShown: !appWindow || hostFullscreen
    // The close button asked the host's window to close; a second click
    // closes this window anyway.
    property bool closeAsked: false
    // When this window last asked the host for a size (ms): the picture
    // sizes that come meanwhile do not resize the window under the hand.
    property double resizeAskedAt: 0
    property var pendingVideoSize: null
    // Dialogs of the application already open in windows of their own.
    property var openedPopups: ({})
    // The host's id of the application window shown ("window:<hwnd>").
    property string appWindowId: ""
    // The part of each window of the host under its pointer ("caption",
    // "min", "max", "close", a border, "client"), by id: the host's windows
    // draw their own title bars, these windows have no frame.
    property var windowHits: ({})
    property double captionPressedAt: 0

    // An application's window full screen or back (its button, F11). A
    // macOS host's window goes to its own full screen (the size of its
    // screen; maximised, macOS keeps it off the Dock), and this window
    // follows it (window_state). Others: this window full screen, the
    // host's maximised.
    property int visibilityBeforeAppFullscreen: Window.Windowed
    readonly property bool appFullscreen: view.appWindow && win.visibility === Window.FullScreen
    function toggleAppFullscreen() {
        if (!view.appWindow || !view.isStreamMode) return;
        if (view.agentHostOs === "macos") {
            bridge.sendWindowCommand(JSON.stringify({ type: "fullscreen_window", id: view.appWindowId, on: !view.hostFullscreen }));
            return;
        }
        if (win.visibility === Window.FullScreen) {
            win.visibility = view.visibilityBeforeAppFullscreen;
        } else {
            view.visibilityBeforeAppFullscreen = win.visibility === Window.Maximized ? Window.Maximized : Window.Windowed;
            win.visibility = Window.FullScreen;
            var dpr = Screen.devicePixelRatio || 1;
            bridge.sendWindowCommand(JSON.stringify({ type: "resize_window", id: view.appWindowId,
                width: Math.round(Screen.width * dpr), height: Math.round(Screen.height * dpr), maximized: true }));
        }
    }

    function toggleMaximized(target) {
        if (target.visibility === Window.Maximized) target.showNormal(); else target.showMaximized();
    }

    // A press on the host window's own frame (`windowHits`) does here what
    // it does there: moves, minimises, maximises, closes or resizes this
    // window. True when it was one (not sent to the host).
    function frameAction(target, id, mouse, resizable) {
        if (mouse.button !== Qt.LeftButton) return false;
        var hit = windowHits[id] || "client";
        switch (hit) {
        case "caption":
            // Twice: maximised or back, as on the host.
            if (Date.now() - captionPressedAt < 400 && resizable) {
                captionPressedAt = 0;
                toggleMaximized(target);
            } else {
                captionPressedAt = Date.now();
                target.startSystemMove();
            }
            return true;
        case "min": target.showMinimized(); return true;
        case "max": if (resizable) toggleMaximized(target); return true;
        case "close": target.close(); return true;
        }
        var edges = { left: Qt.LeftEdge, right: Qt.RightEdge, top: Qt.TopEdge, bottom: Qt.BottomEdge,
            topleft: Qt.TopEdge | Qt.LeftEdge, topright: Qt.TopEdge | Qt.RightEdge,
            bottomleft: Qt.BottomEdge | Qt.LeftEdge, bottomright: Qt.BottomEdge | Qt.RightEdge };
        if (edges[hit] !== undefined) {
            if (resizable && target.visibility !== Window.Maximized) target.startSystemResize(edges[hit]);
            return true;
        }
        return false;
    }
    // The press being handled by `frameAction`: its release is not sent.
    property bool framePress: false
    // The window (host id) the left button is held in, sent to the host.
    property string pressedWindowId: ""
    property var pressedWindow: null

    // The host's window is being moved by its application (its own title
    // bar, inside the window): while the button is held here, this window
    // is moved instead, and the host's lets go.
    function hostMovesWindow(id) {
        if (pressedWindowId !== id || !pressedWindow) return;
        var target = pressedWindow;
        pressedWindowId = "";
        pressedWindow = null;
        framePress = true;
        bridge.sendMouseClick(1, false);
        target.startSystemMove();
    }
    property int startingTries: 0

    function applyVideoSize(w, h) {
        if (!appWindow || hostFullscreen || win.visibility === Window.FullScreen
                || win.visibility === Window.Maximized) return;
        var dpr = Screen.devicePixelRatio || 1;
        var lw = Math.round(w / dpr), lh = Math.round(h / dpr);
        var first = !appWindowSized;
        // Already that size (the window's default): shown all the same.
        if (Math.abs(win.width - lw) <= 1 && Math.abs(win.height - lh) <= 1) {
            appWindowSized = true;
            return;
        }
        win.width = lw;
        win.height = lh;
        if (first) {
            win.x = Math.max(0, (Screen.width - lw) / 2);
            win.y = Math.max(0, (Screen.height - lh) / 2);
        }
        appWindowSized = true;
    }
    property bool appWindowSized: false

    Connections {
        target: bridge
        function onVideoSizeChanged(w, h) {
            view.streamWidth = w;
            view.streamHeight = h;
            // Only what "Native" comes to: a size asked for smaller is not the screen's.
            if (StreamOptions.named(streamSettings.resolution)) streamSettings.shownResolution = w + "x" + h;
            if (Date.now() - view.resizeAskedAt < 600) {
                view.pendingVideoSize = [w, h];
                videoSizeLater.restart();
            } else {
                view.applyVideoSize(w, h);
            }
        }
        function onWindowStateChanged(json) {
            if (!view.appWindow) return;
            var state = {};
            try { state = JSON.parse(json); } catch (e) { return; }
            if (state.type === "window_hit") {
                if (state.hit === "moving") view.hostMovesWindow(state.id);
                else view.windowHits[state.id] = state.hit;
                return;
            }
            if (state.closed) {
                // The application's window closed by itself (a launcher's,
                // which starts the program): its next window is asked for,
                // for a while.
                // Its application exited as well: nothing to wait for.
                if (bridge.opensApp() && !view.closeAsked && !appFollow.running && state.running !== false) {
                    console.log("App window closed by its application: waiting for its next window");
                    view.appWindowSized = false;
                    view.startingTries = 0;
                    appFollow.start();
                    bridge.startStream();
                    return;
                }
                // The host's window is gone: so is this one.
                win.exitRequested = true;
                bridge.stopStream();
                Qt.quit();
                return;
            }
            if (state.title !== undefined && state.title !== "") view.title = state.title;
            if (!view.hostStateKnown) {
                // Its first state: what it is now (maximised or not) is the
                // host's to say, not this window's first size (its picture's,
                // which may be cut to this screen).
                view.hostStateKnown = true;
                view.askedMaximized = state.maximized === true;
                view.hostSetSizeAt = Date.now();
            }
            // Full screen on the host (a game): played in a session of that
            // whole screen, opened once, with all a screen session has
            // (pointer lock, system shortcuts, the game mouse); this window
            // hides until that session is closed (shown, it would draw the
            // host's pointer a second time).
            if (state.fullscreen && state.monitor && !view.fullRemoteOpened) {
                view.fullRemoteOpened = true;
                bridge.openFullRemote(state.monitor.id, state.monitor.width, state.monitor.height);
                view.hiddenForFullRemote = true;
                win.hide();
                for (var p in view.openedPopups) {
                    if (view.openedPopups[p]) view.openedPopups[p].hide();
                }
            }
            if (!state.fullscreen) view.fullRemoteOpened = false;
            if (state.fullscreen && state.monitor) {
                // Shown in the screen session instead.
            } else if (state.fullscreen && !view.hostFullscreen) {
                view.visibilityBeforeHostFullscreen = win.visibility === Window.Maximized ? Window.Maximized : Window.Windowed;
                view.hostFullscreen = true;
                win.visibility = Window.FullScreen;
            } else if (!state.fullscreen && view.hostFullscreen) {
                view.hostFullscreen = false;
                win.visibility = view.visibilityBeforeHostFullscreen;
                view.applyVideoSize(view.streamWidth, view.streamHeight);
            }
            if (state.id) view.appWindowId = state.id;
            // Maximised or restored on the host (its own title bar's button,
            // inside the stream): this window does the same on this screen.
            // Only a change is followed (a state sent before the host did
            // what this window asked is not), and the size this window gets
            // is not asked of the host back for a while.
            if (state.maximized !== undefined && state.maximized !== view.hostMaximized) {
                view.hostMaximized = state.maximized;
                if (!view.hostFullscreen && win.visibility !== Window.FullScreen && win.visibility !== Window.Minimized) {
                    var here = win.visibility === Window.Maximized;
                    if (state.maximized !== here) {
                        view.hostSetSizeAt = Date.now();
                        view.askedMaximized = state.maximized;
                        if (state.maximized) {
                            win.showMaximized();
                        } else {
                            win.showNormal();
                            view.applyVideoSize(view.streamWidth, view.streamHeight);
                        }
                    }
                }
            }
            // Minimised on the host (macOS: the menu of the title bar's
            // sharing button; an application minimising itself): this
            // window is minimised too. Shown again, it is activated, which
            // shows the host's window again (FocusWindow). Only a change is
            // followed.
            if (state.minimized !== undefined && state.minimized !== view.hostMinimized) {
                view.hostMinimized = state.minimized;
                if (state.minimized && win.visibility !== Window.Minimized && !view.hostFullscreen)
                    win.showMinimized();
            }
            // Its dialogs, each on an extra track of this session: a window
            // each, opened when the host says the dialog's size.
            var slots = state.slots || [];
            var listed = {};
            for (var i = 0; i < slots.length; i++) {
                var info = slots[i];
                listed[info.slot] = true;
                var w = view.openedPopups[info.slot];
                if (w && w.windowId !== info.id) {
                    w.destroy();
                    w = null;
                }
                if (!w) {
                    w = popupWindowComponent.createObject(null, { slot: info.slot, windowId: info.id, resizable: info.kind === "window" });
                    view.openedPopups[info.slot] = w;
                }
                w.title = info.title;
                w.setPictureSize(info.width, info.height);
            }
            for (var key in view.openedPopups) {
                if (!listed[key] && view.openedPopups[key]) {
                    view.openedPopups[key].destroy();
                    delete view.openedPopups[key];
                }
            }
        }
    }
    // A dialog of the host's application: a window of this computer showing
    // the dialog's track, with its own pointer and keys.
    Component {
        id: popupWindowComponent
        Window {
            id: popup
            property int slot: 0
            property string windowId: ""
            // Another window of the application (not a dialog): resized
            // here, the host's window follows.
            property bool resizable: false
            property double resizedAt: 0
            property bool sizing: false
            // Placed and shown once (setPictureSize).
            property bool placed: false
            // The host's window draws its own frame and title bar.
            flags: (resizable ? Qt.Window : Qt.Dialog) | Qt.FramelessWindowHint
            // Another window of a macOS host's application: round corners
            // as the main window's (RoundCorners below).
            readonly property bool roundCorners: resizable && view.agentHostOs === "macos"
                && popup.visibility !== Window.FullScreen
            color: roundCorners ? "transparent" : "#000000"
            visible: false
            function setPictureSize(w, h) {
                var dpr = Screen.devicePixelRatio || 1;
                var lw = Math.round(w / dpr), lh = Math.round(h / dpr);
                var first = !visible;
                if (resizable) {
                    // The person's own resize wins while it settles.
                    if (!first && Date.now() - resizedAt < 1500) return;
                    sizing = true;
                    width = lw; height = lh;
                    sizing = false;
                    minimumWidth = 120; minimumHeight = 80;
                } else {
                    width = lw; height = lh;
                    minimumWidth = lw; maximumWidth = lw;
                    minimumHeight = lh; maximumHeight = lh;
                }
                if (first && !placed) {
                    // Where the host shows it, over the main window.
                    x = win.x + Math.max(0, (win.width - lw) / 2);
                    y = win.y + Math.max(0, (win.height - lh) / 2);
                    // A dialog goes with the main window (minimised with
                    // it, kept above it); another window of the
                    // application is a window of its own.
                    if (!resizable) transientParent = win;
                    placed = true;
                    // Not while the session of the whole screen is open.
                    if (view.hiddenForFullRemote) return;
                    visible = true;
                    requestActivate();
                }
            }
            function command(type) {
                bridge.sendWindowCommand(JSON.stringify({ type: type, id: popup.windowId }));
            }
            Component.onCompleted: bridge.setPopupSink(slot, popupVideo.videoSink)
            // Not when a window for the slot's next dialog has its sink already.
            Component.onDestruction: if (!view.openedPopups[slot]) bridge.setPopupSink(slot, null)
            onActiveChanged: if (active) command("focus_window")
            onWidthChanged: popupResize()
            onHeightChanged: popupResize()
            function popupResize() {
                if (!resizable || sizing || !visible) return;
                resizedAt = Date.now();
                popupResizeLater.restart();
            }
            Timer {
                id: popupResizeLater
                interval: 150
                onTriggered: {
                    var dpr = Screen.devicePixelRatio || 1;
                    bridge.sendWindowCommand(JSON.stringify({ type: "resize_window", id: popup.windowId,
                        width: Math.round(popup.width * dpr), height: Math.round(popup.height * dpr),
                        maximized: popup.visibility === Window.Maximized }));
                }
            }
            onClosing: (close) => {
                // As its own close button: the host closes it, and this
                // window goes when the host says so.
                close.accepted = false;
                command("close_window");
            }
            VideoOutput {
                id: popupVideo
                anchors.fill: parent
                fillMode: VideoOutput.Stretch
            }
            RoundCorners {
                anchors.fill: parent
                z: 10
                // 10 points: one point a stream pixel, drawn one stream
                // pixel a device pixel.
                radius: popup.roundCorners ? 10 / (Screen.devicePixelRatio || 1) : 0
            }
            Item {
                anchors.fill: parent
                focus: true
                Keys.onPressed: (event) => {
                    bridge.sendKeyEventAt(event.key, event.modifiers, event.nativeScanCode, true, event.isAutoRepeat);
                    event.accepted = true;
                }
                Keys.onReleased: (event) => {
                    bridge.sendKeyEventAt(event.key, event.modifiers, event.nativeScanCode, false, event.isAutoRepeat);
                    event.accepted = true;
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                    function button(b) {
                        return b === Qt.LeftButton ? 1 : b === Qt.MiddleButton ? 2 : b === Qt.RightButton ? 3 : 0;
                    }
                    function move(mouse) {
                        bridge.sendMouseMove(Math.round(mouse.x), Math.round(mouse.y), width, height, 0, 0, false);
                    }
                    onEntered: popup.command("pointer_window")
                    onPositionChanged: (mouse) => move(mouse)
                    onPressed: (mouse) => {
                        popup.command("pointer_window");
                        move(mouse);
                        parent.forceActiveFocus();
                        view.framePress = view.frameAction(popup, popup.windowId, mouse, popup.resizable);
                        if (view.framePress) return;
                        if (mouse.button === Qt.LeftButton) {
                            view.pressedWindowId = popup.windowId;
                            view.pressedWindow = popup;
                        }
                        bridge.sendMouseClick(button(mouse.button), true);
                    }
                    onReleased: (mouse) => {
                        if (mouse.button === Qt.LeftButton) {
                            view.pressedWindowId = "";
                            view.pressedWindow = null;
                        }
                        if (view.framePress) { view.framePress = false; return; }
                        bridge.sendMouseClick(button(mouse.button), false);
                    }
                    onWheel: (wheel) => bridge.sendMouseWheel(wheel.angleDelta.x, wheel.angleDelta.y)
                }
            }
            ResizeEdges {
                target: popup
                visible: popup.resizable && popup.visibility === Window.Windowed
            }
        }
    }
    // App window mode: this window has no frame (the host's window draws
    // its own); its borders still resize it.
    ResizeEdges {
        target: win
        visible: view.appWindow && view.isStreamMode && !view.hostFullscreen && win.visibility === Window.Windowed
    }
    Timer {
        id: videoSizeLater
        interval: 600
        onTriggered: if (view.pendingVideoSize) view.applyVideoSize(view.pendingVideoSize[0], view.pendingVideoSize[1])
    }
    // This window was resized (by hand, maximized): the host's follows.
    property bool askedMaximized: false
    // The host's window is maximised (window_state), and when this window
    // last followed a change of it.
    property bool hostMaximized: false
    property bool hostMinimized: false
    property double hostSetSizeAt: 0
    // A window_state came: nothing is asked of the host's window before.
    property bool hostStateKnown: false
    Connections {
        target: view.win
        enabled: view.appWindow
        function onVisibilityChanged() { if (view.isStreamMode) resizeAsk.restart(); }
        function onWidthChanged() { resizeAsk.restart(); }
        function onHeightChanged() { resizeAsk.restart(); }
        function onActiveChanged() {
            if (view.win.active && view.isStreamMode) bridge.sendWindowCommand(JSON.stringify({ type: "focus_window", id: view.appWindowId }));
        }
        function onClosing(close) {
            // Not before the host's window is shown (a failed start): closes.
            // Quitting (the host's window went): never held back.
            if (view.win.exitRequested) return;
            if (view.isStreamMode && view.appWindowSized && !view.closeAsked) {
                // As the application's close button: it may ask to save first
                // (its dialog opens in a window of its own). The window goes
                // when the host's does.
                close.accepted = false;
                view.closeAsked = true;
                closeAskedReset.restart();
                bridge.sendWindowCommand(JSON.stringify({ type: "close_window", id: view.appWindowId }));
            }
        }
    }
    Timer {
        id: resizeAsk
        interval: 150
        onTriggered: {
            if (!view.appWindow || !view.isStreamMode || !view.appWindowSized || !view.hostStateKnown || view.hostFullscreen
                    || win.visibility === Window.FullScreen || win.visibility === Window.Minimized) return;
            var dpr = Screen.devicePixelRatio || 1;
            var w = Math.round(win.width * dpr), h = Math.round(win.height * dpr);
            // Maximised here, maximised there (drawn as the host draws it).
            var maximized = win.visibility === Window.Maximized;
            // Maximised or restored by the host just now: its size is the host's to say.
            if (Date.now() - view.hostSetSizeAt < 1500) {
                view.askedMaximized = maximized;
                return;
            }
            if (maximized === view.askedMaximized
                    && Math.abs(w - view.streamWidth) <= 2 && Math.abs(h - view.streamHeight) <= 2) return;
            view.resizeAskedAt = Date.now();
            view.askedMaximized = maximized;
            bridge.sendWindowCommand(JSON.stringify({ type: "resize_window", id: view.appWindowId, width: w, height: h, maximized: maximized }));
        }
    }
    // The screen session opened for a full-screen window closed: this
    // window is back.
    Timer {
        id: fullRemoteWatch
        interval: 1000
        repeat: true
        running: view.hiddenForFullRemote
        onTriggered: {
            if (bridge.fullRemoteOpen()) return;
            view.hiddenForFullRemote = false;
            win.show();
            for (var p in view.openedPopups) {
                var w = view.openedPopups[p];
                if (w && w.placed) w.show();
            }
            win.raise();
            win.requestActivate();
        }
    }
    // A window of the host that never showed (it could not be captured):
    // nothing to show, this window goes.
    Timer {
        interval: 20000
        running: view.appWindow && view.isStreamMode && !view.appWindowSized && view.startingTries === 0
        onTriggered: { win.exitRequested = true; Qt.quit(); }
    }
    // Waiting for the application's next window: given up after this.
    Timer {
        id: appFollow
        interval: 20000
        onTriggered: if (!view.appWindowSized) { win.exitRequested = true; bridge.stopStream(); Qt.quit(); }
    }
    onAppWindowSizedChanged: if (appWindowSized) appFollow.stop()
    Timer {
        id: closeAskedReset
        interval: 5000
        onTriggered: view.closeAsked = false
    }
    // The application is being started on the host: asked again until it
    // has a window.
    Timer {
        id: startingRetry
        interval: 1000
        onTriggered: bridge.startStream()
    }
}
