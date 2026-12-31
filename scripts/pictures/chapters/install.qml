import QtQuick
import "../kit"

// What the app shows after it was installed, and its updates.
Item {
    width: 200
    height: 100
    Shots {
        chapter: "install"
        signedIn: false
        function test_first() {
            size(900, 440);
            home.putHere({ enabled: false, online: false });
            home.putId({ welcome: true });
            shot("first-start");
        }
        function test_update() {
            size(1300, 860);
            page("here");
            home.putMachine({ version: "0.13.1", update: { latest: "0.13.2", newer: true, how: "deb", page: "" } });
            crop("update", [part("hereAgent")], 14);
        }
        function test_mac() {
            size(1000, 720);
            page("here");
            home.putMachine({ missing: ["screen_recording", "accessibility"], name: "Studio Mac" });
            wait(300);
            mark([part("hereAllow-screen_recording"), part("hereAllow-accessibility")]);
            crop("mac-permissions", [part("herePermissions")], 14);
        }
        /// The part of the window that `items` cover, with `pad` around.
        function crop(name, items, pad) {
            wait(400);
            var over = app.contentItem.parent, x0 = 1e6, y0 = 1e6, x1 = 0, y1 = 0;
            items.forEach(function (it) {
                var p = it.mapToItem(over, 0, 0);
                x0 = Math.min(x0, p.x); y0 = Math.min(y0, p.y);
                x1 = Math.max(x1, p.x + it.width); y1 = Math.max(y1, p.y + it.height);
            });
            x0 = Math.max(0, Math.round(x0 - pad)); y0 = Math.max(0, Math.round(y0 - pad));
            var frame = frameComponent.createObject(over, { x: x0, y: y0, width: Math.min(over.width, x1 + pad) - x0, height: Math.min(over.height, y1 + pad) - y0 });
            shot(name, frame);
            frame.destroy();
        }
        property Component frameComponent: Component { Item {} }
    }
}
