import QtQuick
import "../kit"
import "../../../client-qml/qml"

// The app's pictures of the page "Controlling a computer".
Item {
    width: 200
    height: 100
    Shots {
        id: shots
        chapter: "session"
        property var view: null
        property var bridge: null
        property var bar: null

        function start(w, h, name, screen) {
            ViewPrefs.barPlace = "top"; ViewPrefs.barPinned = true; ViewPrefs.showStats = false;
            size(w, h);
            view = session(1, name || "Office PC", screen || "work");
            bridge = findChild(view, "bridge");
            bar = findChild(view, "simpleBar");
            bridge.settingsLoaded("1920x1080", 60, "auto", 0, 256, name || "Office PC", false, "webrtc", "auto_gpu");
            bridge.capabilitiesUpdated(JSON.stringify([
                { id: "0", name: "DP-1", width: 2560, height: 1440, refresh_rate: 144, is_primary: true },
                { id: "1", name: "HDMI-1", width: 1920, height: 1080, refresh_rate: 60, is_primary: false },
                { id: "virtual", name: "virtual", width: 0, height: 0, refresh_rate: 0, is_primary: false }]), "[]", "", screen === "server" ? "linux" : "windows", "[]");
            bridge.gameMouseUpdated("usbip");
            view.pingMs = 8;
            wait(700);
        }
        function inBar(name) { var p = findChild(view, name); verify(p !== null, name); return p; }
        function press(name) { mouseClick(inBar(name)); wait(250); }

        function test_bar() {
            start(1180, 480);
            mark(["simpleChatButton", "simpleFilesButton", "simpleKeysButton", "simpleMouseButton", "simpleScreenButton", "simplePictureButton",
                  "simpleMoreButton", "simpleFullscreenButton", "simpleEndButton"].map(inBar));
            shot("app-bar");
        }
        function test_more() { start(1120, 480); press("simpleMoreButton"); shot("app-more"); }
        function test_round() {
            start(900, 620);
            ViewPrefs.barPlace = "float"; ViewPrefs.barSpotX = 0; ViewPrefs.barSpotY = 0;
            wait(400); press("simpleFab"); shot("app-round");
            ViewPrefs.barPlace = "top";
        }
        function test_screens() { start(1120, 480); press("simpleScreenButton"); shot("app-screens"); }
        function test_virtual() { start(1120, 720); press("simpleScreenButton"); bar.openVirtualPage(); wait(200); shot("app-virtual"); }
        function test_sessions() {
            start(1120, 480);
            press("simpleMoreButton"); bar.openSessions();
            var now = Date.now();
            bridge.viewersUpdated(JSON.stringify({ can_end: true, viewers: [
                { id: "1", name: "alice", client: "app", ip: "192.168.1.52", started_ms: now - 1500000, you: true },
                { id: "2", name: "ben", client: "web", ip: "192.168.1.77", started_ms: now - 300000, you: false }] }));
            wait(200); shot("app-sessions");
        }
        function test_details() {
            start(900, 420, "Web server", "server");
            view.showStats = true;
            bridge.statsUpdated(8, 1.4, 60, 14200, "auto", "h265", "D3D11", "D3D11", true, "None", 0, 0, 0, 0, "LAN");
            bridge.encoderStatusUpdated("hevc_nvenc", "NVENC", "NVIDIA GeForce RTX 4060", "auto", "windows", "", "");
            wait(500); shot("app-details");
        }
    }
}
