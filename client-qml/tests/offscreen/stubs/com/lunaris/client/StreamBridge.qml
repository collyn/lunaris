import QtQuick
import "../../../.."

// Stands in for the Rust StreamBridge type so that main.qml itself loads
// off screen: StubBridge plus the stream side, which does nothing but note
// what was asked for. A test finds it by its object name and plays the
// host's part by emitting its signals.
StubBridge {
    id: stub
    objectName: "bridge"

    property int stopped: 0

    signal statsUpdated(real ping, real decode, real frames, real bit, string requestedCodec, string negotiatedCodec, string decodeBackend, string presentBackend, bool gpuDecodeEnabled, string fallbackReason, int packetLossEvents, int packetsLost, int queueLagEvents, int maxQueueLag, string connectionType)
    signal hostCursorUpdated(int x, int y, bool visible, string kind, bool inWindowMoveSize)
    signal pointerInPictureUpdated(bool maybe, bool found)
    signal pointerAlwaysInPictureUpdated(bool always)
    signal hostCursorImageUpdated(string kind, string source, int width, int height, int hotspotX, int hotspotY)
    signal hostOsUpdated(string hostOs)
    signal gameMouseUpdated(string availability)
    signal hostInfoUpdated(string gpuInfo, string hostOs)
    signal encoderStatusUpdated(string encoder, string hwType, string gpuInfo, string requestedEncoder, string hostOs, string displayId, string displayName)
    signal localCursorDelta(int rx, int ry)
    signal lockedCursorMoved(int x, int y)
    signal gameMouseInstallDone(string error)
    signal newVersionAvailable(string version, string url)
    signal settingsLoaded(string res, int fps, string codec, int bitrate, int queueLimit, string hostName, bool disableCuda, string inputProtocol, string renderBackend)
    signal deeplinkReceived(string url)
    signal shareStatus(string message)
    signal streamFailed(string message)
    signal sourceStatus(string status, string reason)
    signal sourceDisplaysUpdated(string displaysJson, string current)

    property int started: 0
    function startStream() { stub.started += 1; }
    function stopStream() { stub.stopped += 1; }
    function setVideoSink(sink) {}
    function requestSettings() {}
    // The stream settings asked for, newest last: { res, fps, codec, bitrate, queueLimit, renderBackend, inputProtocol }.
    property var configs: []
    // The screens asked for (setStreamDisplay), the last one being shown.
    property var displaysAsked: []
    property string display: ""
    function streamDisplay() { return stub.display; }
    // The codecs that can be chosen, as the bridge's JSON list.
    property var codecsUsable: []
    function usableCodecs() { return JSON.stringify(stub.codecsUsable); }
    // The Sessions list: how often it was asked for, the sessions ended.
    signal viewersUpdated(string json)
    property int viewersAsked: 0
    property var viewersEnded: []
    function requestViewers() { stub.viewersAsked += 1; return true; }
    function endViewer(id) { stub.viewersEnded = stub.viewersEnded.concat([id]); return true; }
    function setStreamDisplay(id, fps) {
        stub.display = id;
        stub.displaysAsked = stub.displaysAsked.concat([{ id: id, fps: fps }]);
    }
    function updateStreamConfigWithBackend(res, fps, codec, bitrate, queueLimit, disableCuda, renderBackend, inputProtocol) {
        stub.configs = stub.configs.concat([{ res: res, fps: fps, codec: codec, bitrate: bitrate, queueLimit: queueLimit, disableCuda: disableCuda, renderBackend: renderBackend, inputProtocol: inputProtocol }]);
    }
    function pollStats() {}
    function pollCursor() {}
    function pollEvents() {}
    function hasConnectionArgs() { return false; }
    // The link waiting for an answer, as the bridge describes it ("" for none).
    property string pendingLink: ""
    // The answers given, newest last: [accept, trustAlways].
    property var linkAnswers: []
    function pendingLinkInfo() { return stub.pendingLink; }
    function answerPendingLink(accept, trustAlways) {
        stub.linkAnswers = stub.linkAnswers.concat([[accept, trustAlways === true]]);
        stub.pendingLink = "";
        return accept;
    }
    function sendMouseMove(x, y, w, h, rx, ry, locked) {}
    function sendMouseClick(button, down) {}
    function sendMouseWheel(x, y) {}
    // The key events sent by Qt key code, newest last: [key, down].
    property var keyEvents: []
    function sendKeyEvent(key, modifiers, down) { stub.keyEvents = stub.keyEvents.concat([[key, down]]); }
    function sendKeyEventAt(key, modifiers, nativeScanCode, down, autoRepeat) {}
    // How often the held keys were let go on the remote computer.
    property int keysReleased: 0
    function releaseAllKeys() { stub.keysReleased += 1; }
    // What was asked of the window system, newest last (true: the system's shortcuts).
    property var keyboardGrabs: []
    property string systemKeys: "grab"
    function systemKeysSupport() { return stub.systemKeys; }
    function warpCursor(x, y) {}
    function setKeyboardGrab(grab) { stub.keyboardGrabs = stub.keyboardGrabs.concat([grab]); }
    function setPointerLocked(locked) {}
    function currentHostId() { return "stub-host"; }
    // Opened by an ID.
    property bool byId: false
    function sessionById() { return byId; }
    // Another computer through the host: 1 without files, 2 with.
    property int source: 0
    function sessionSource() { return source; }
    property int offers: 0
    function sessionOffers() { return offers; }
    // The game mouse packets "sent" (true: on).
    property var gameMice: []
    function sendGameMouse(on) { stub.gameMice = stub.gameMice.concat([on]); }
    // The chat (chat.rs): what was sent, and the state the panel reads.
    property var chatSent: []
    property var chatFilesSent: []
    property var chatLines: []
    property int chatSeq: 1
    property bool chatConnected: true
    function chatSend(text) { if (!stub.chatConnected) return false; stub.chatSent = stub.chatSent.concat([text]); return true; }
    function chatSendFile(name, size, path) { stub.chatFilesSent = stub.chatFilesSent.concat([{ name: name, size: size, path: path }]); return true; }
    function chatVersion() { return stub.chatSeq; }
    function chatState() { return JSON.stringify({ connected: stub.chatConnected, lines: stub.chatLines }); }
    // A line as the server passes it on.
    function chatReceive(line) { stub.chatLines = stub.chatLines.concat([line]); stub.chatSeq += 1; }
    // Full screen on X11 skips the compositor; V-Sync of the picture.
    property var compositorBypasses: []
    property var vsyncs: []
    function setCompositorBypass(bypass) { stub.compositorBypasses = stub.compositorBypasses.concat([bypass]); }
    function setStreamVsync(vsync) { stub.vsyncs = stub.vsyncs.concat([vsync]); }
    // What the session settings applied last.
    property var audio: ({ on: true, volume: 100 })
    property bool microphone: false
    property var share: ({ clipboard: true, files: true })
    property bool gamepad: true
    function setAudio(on, volume) { stub.audio = { on: on, volume: volume }; }
    function setRecordMicrophone(on) { stub.microphone = on; }
    property bool hostMute: false
    function setHostMute(on) { stub.hostMute = on; }
    property bool hostPrivacy: false
    function setHostPrivacy(on) { stub.hostPrivacy = on; }
    function setPictureArea(width, height) {}
    function setShareOptions(clipboard, files) { stub.share = { clipboard: clipboard, files: files }; }
    function setGamepadEnabled(on) { stub.gamepad = on; }
    // One application window of the host (`--app-id`): not in these tests.
    function appWindowMode() { return false; }
    signal videoSizeChanged(int width, int height)
    signal windowStateChanged(string json)
    property int mouseSpeed: 100
    function setMouseSpeed(percent) { stub.mouseSpeed = percent; }
    function gamepadsJson() { return "[]"; }
    function vibrateGamepad(slot) {}
    // The file connection (files.rs), as far as the chat needs it.
    property bool filesOpen: false
    property int filesSeq: 0
    property var filesJobs: []
    property var filesUploads: []
    property var filesDownloads: []
    property var filesCancelled: []
    function filesOpenCurrent() { return stub.filesOpen; }
    function filesClose() {}
    function filesVersion() { return stub.filesSeq; }
    // The file manager's side (tst_file_manager.qml): the rest of the state
    // (host, connected, hello, remote ...), this computer's folders by path
    // ({ path: { path, parent, entries } }), and what was asked for.
    property var filesExtra: ({})
    property var filesLocal: ({})
    property var filesUploadCalls: []
    property var filesRemoteLists: []
    property var filesRemoteOps: []
    property var filesLocalOps: []
    function filesSetState(extra) { stub.filesExtra = extra; stub.filesSeq += 1; }
    function filesState() { return JSON.stringify(Object.assign({ jobs: stub.filesJobs }, stub.filesExtra)); }
    function filesSetJobs(jobs) { stub.filesJobs = jobs; stub.filesSeq += 1; }
    function filesListRemote(path, hidden) { stub.filesRemoteLists = stub.filesRemoteLists.concat([{ path: path, hidden: hidden }]); }
    function filesRemoteOp(op, path, name) { stub.filesRemoteOps = stub.filesRemoteOps.concat([{ op: op, path: path, name: name }]); }
    function filesLocalPlaces() { return JSON.stringify({ home: "/home/me", sep: "/", roots: [{ name: "Home", path: "/home/me" }, { name: "Downloads", path: "/home/me/Downloads" }] }); }
    function filesListLocal(path, hidden) { return stub.filesLocal[path] ? JSON.stringify(stub.filesLocal[path]) : "[]"; }
    function filesLocalOp(op, path, name) { stub.filesLocalOps = stub.filesLocalOps.concat([{ op: op, path: path, name: name }]); return ""; }
    function filesUpload(paths, dir) { stub.filesUploadCalls = stub.filesUploadCalls.concat([{ paths: paths, dir: dir }]); }
    function filesUploadDropped(paths) { stub.filesUploads = stub.filesUploads.concat([paths]); }
    function filesDownload(names, remoteDir, localDir) { stub.filesDownloads = stub.filesDownloads.concat([{ names: names, remoteDir: remoteDir, localDir: localDir }]); }
    function filesCancel(id) { stub.filesCancelled = stub.filesCancelled.concat([id]); }
    function filesClearFinished() {}

    // Later parts of the bridge (app windows, full screen, stores): what a
    // plain whole-screen session answers.
    function hasPicture() { return true; }
    function startsFullScreen() { return false; }
    function opensApp() { return false; }
    function fullRemoteOpen() { return false; }
    function openFullRemote() {}
    function screenRefreshRate() { return 60; }
    function sendWindowCommand(json) {}
    function setPopupSink(slot, sink) {}
    property var stores: ({})
    function loadStore(name) { return stub.stores[name] || ""; }
    function saveStore(name, json) { var s = stub.stores; s[name] = json; stub.stores = s; }
    function useSession(n) { session = n; }
    property int session: 0
    property int cameToFront: 0
    function comeToFront() { cameToFront += 1; }
}
