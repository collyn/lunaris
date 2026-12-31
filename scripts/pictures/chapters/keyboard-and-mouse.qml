import QtQuick
import "../kit"
import "../../../client-qml/qml"

// The app's pictures of the page "Keyboard, mouse and gamepad".
Item {
    width: 200
    height: 100
    QtObject {
        id: pads
        function gamepadsJson() {
            return JSON.stringify({ pads: [{ slot: 0, name: "Xbox Wireless Controller", kind: "xbox", buttons: 1, lt: 0, rt: 160, lx: 18000, ly: -9000, rx: 0, ry: 0, rumble: true }] });
        }
        function vibrateGamepad(slot) {}
    }
    Shots {
        chapter: "keyboard-and-mouse"
        function start(h) {
            ViewPrefs.barPlace = "top"; ViewPrefs.barPinned = true;
            size(1120, h);
            var view = session(1, "Office PC", "work");
            var bridge = findChild(view, "bridge");
            bridge.settingsLoaded("1920x1080", 60, "auto", 0, 256, "Office PC", false, "webrtc", "auto_gpu");
            bridge.capabilitiesUpdated("[]", "[]", "", "windows", "[]");
            bridge.hostOsUpdated("windows");
            bridge.gameMouseUpdated("usbip");
            view.pingMs = 8;
            wait(600);
            return view;
        }
        function test_keys() { var v = start(460); mouseClick(findChild(v, "simpleKeysButton")); wait(300); shot("app-keys"); }
        function test_mouse() { var v = start(560); mouseClick(findChild(v, "simpleMouseButton")); wait(300); shot("app-mouse"); }
        function test_pad() {
            size(1100, 860);
            findChild(app, "homeView").streamSettings("a", "Office PC");
            var d = findChild(app, "hostStream");
            tryVerify(function () { return d.opened; });
            d.part = "controllers"; wait(400);
            var t = findChild(app.contentItem || app, "hostStreamTester") || findChild(d.contentItem, "hostStreamTester");
            verify(t !== null);
            t.source = pads; wait(700);
            shot("app-pad", d.contentItem.parent);
            d.close();
        }
    }
}
