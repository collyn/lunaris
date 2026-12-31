import QtQuick
import "../kit"

// The list of computers in the app.
Item {
    width: 200
    height: 100
    Shots {
        id: shots
        chapter: "computers"
        function more() {
            home.put({ hosts: home.st.hosts.map(function (h) { return Object.assign({}, h, { canRestart: true, canGameMouse: h.os === "windows" }); }) });
            wait(200);
        }
        function test_list() {
            size(1280, 560);
            mark([part("homeSearch"), part("homeTabAll"), part("homeOrder"), part("homeLook-grid"), part("homeAdd"), part("homeRefresh"), part("homeSignOut")]);
            shot("app-list");
        }
        function test_card() {
            size(1280, 560);
            mark([part("tile-a"), part("star-a"), part("more-a"), part("connect-a"), part("ways-a"), part("files-a"), part("wake-d")]);
            crop("app-card", [part("host-a"), part("host-d")], 12);
        }
        function test_ways() {
            size(1280, 560);
            mouseClick(part("ways-e"));
            crop("app-ways", [part("host-e"), part("waysMenu").contentItem], 14);
        }
        function test_menu() {
            size(1280, 900);
            more();
            mouseClick(part("more-f"));
            crop("app-menu", [part("host-f"), part("hostMenuFiles"), part("hostMenuCare-remove")], 14);
        }
        function test_lines() {
            size(1280, 560);
            mouseClick(part("homeLook-list"));
            wait(200);
            mouseClick(part("homeOrder"));
            shot("app-lines");
        }
        /// A part of the window with its marks: what `items` cover, and `pad` around.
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
