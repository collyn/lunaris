import QtQuick
import "../kit"
import "../../../client-qml/qml"

// Computers as tabs of the window.
Item {
    width: 200
    height: 100
    Shots {
        id: shots
        chapter: "tabs-and-windows"
        function tab(name) {
            var row = part("tabRow");
            tryVerify(function () { return findChild(row.contentItem, name) !== null; }, 2000, name);
            return findChild(row.contentItem, name);
        }
        function three() {
            session(1, "Studio Mac", "design");
            session(3, "Web server", "server");
            session(2, "Office PC", "work");
            tab("tab-2");
            wait(400);
        }
        function test_tabs() {
            size(1200, 715);
            three();
            mark([part("tabHome"), tab("tab-1"), tab("tab-2"), tab("tabClose-2")]);
            shot("tabs");
        }
        function test_home() {
            size(1200, 560);
            home.put({ open: ["a", "b", "c"] });
            three();
            mouseClick(part("tabHome"));
            wait(300);
            shot("home");
        }
        function test_close() {
            size(1000, 603);
            three();
            app.close();
            tryCompare(part("closeTabsDialog"), "opened", true);
            shot("close");
        }
        function test_choose() {
            size(1280, 760);
            page("settings");
            mouseClick(part("setOpenIn"));
            var top = part("setOpenIn"), card = top;
            while (card.parent && card.title !== I18n.t("Sessions")) card = card.parent;
            crop("choose", [card], 12);
        }
        function test_link() {
            size(900, 480);
            part("bridge").pendingLink = JSON.stringify({ server: "desk.example", computer: "Office PC", encrypted: true, account: "", knownAccount: "" });
            verify(part("linkDialog").openIfPending());
            tryCompare(part("linkDialog"), "opened", true);
            crop("link", [part("linkDialog").contentItem], 44);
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
