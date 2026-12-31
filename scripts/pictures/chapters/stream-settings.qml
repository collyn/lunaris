import QtQuick
import "../kit"
import "../../../client-qml/qml"

// The app's pictures of the page "Picture, sound and stream settings".
Item {
    width: 200
    height: 100
    Shots {
        chapter: "stream-settings"
        function dialogOf() {
            size(1100, 780);
            findChild(app, "homeView").streamSettings("a", "Office PC");
            var d = findChild(app, "hostStream");
            tryVerify(function () { return d.opened; });
            home.putLists({ asking: false, os: "windows", gpu: "NVIDIA GeForce RTX 4060", encoders: ["nvenc", "software"],
                displays: [{ id: "0", name: "DP-1", width: 2560, height: 1440, refresh_rate: 144, is_primary: true }] });
            wait(400);
            return d;
        }
        function test_dialog() {
            ViewPrefs.advancedStream = false;
            var d = dialogOf();
            shot("app-dialog", d.contentItem.parent);
            ViewPrefs.advancedStream = true;
            wait(300); d.part = "network"; wait(300);
            shot("app-advanced", d.contentItem.parent);
            ViewPrefs.advancedStream = false;
            d.close(); wait(300);
        }
        function test_session() {
            ViewPrefs.barPlace = "top"; ViewPrefs.barPinned = true;
            size(1120, 620);
            var view = session(1, "Studio Mac", "design");
            var bridge = findChild(view, "bridge");
            bridge.settingsLoaded("1920x1080", 0, "h264", 0, 256, "Studio Mac", false, "webrtc", "auto_gpu");
            view.pingMs = 8;
            wait(600);
            mouseClick(findChild(view, "simplePictureButton")); wait(300);
            shot("app-picture");
        }
        function test_session_settings() {
            ViewPrefs.barPlace = "top"; ViewPrefs.barPinned = true;
            size(900, 760);
            var view = session(1, "Studio Mac", "design");
            view.pingMs = 8;
            mouseMove(view, 100, 500);
            findChild(view, "simpleBar").sessionSettingsRequested(); wait(500);
            shot("app-session");
        }
    }
}
