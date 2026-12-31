import QtQuick
import "../kit"

// From nothing to a computer controlled by its ID.
Item {
    width: 200
    height: 100
    Shots {
        chapter: "quick-start"
        signedIn: false
        function test_welcome() {
            size(900, 520);
            home.putHere({ enabled: false, online: false });
            home.putId({ welcome: true });
            wait(300);
            mark([part("idWelcomeHelp"), part("idWelcomeControl")]);
            crop("welcome", [part("idWelcome")], 24);
        }
        function test_allow() {
            size(1280, 600);
            mouseClick(here("idEye"));
            wait(200);
            mark([here("idShare"), here("idCopy"), here("idEye")]);
            crop("allow", [part("navPanel")], 20);
        }
        function test_connect() {
            size(1280, 520);
            part("idField").text = "730 158 492 616";
            mark([part("idField"), part("idConnect")]);
            shot("connect");
            unmark();
            mouseClick(part("idConnect"));
            tryVerify(function () { return part("idPasswordDialog").opened; });
            part("idPasswordField").text = "h3vw 8ntc p6ye";
            crop("password", [part("idPasswordDialog").contentItem], 21);
        }
        function test_session() {
            size(1100, 640);
            session(1, lang === "vi" ? "Máy của mẹ" : "Mum's PC", "work");
            shot("session");
        }
        /// A part of the ID panel in the menu.
        function here(name) { var p = findChild(part("navPanel"), name); verify(p !== null, name); return p; }
        /// Computers used by their ID before.
        function used() {
            var now = Math.floor(Date.now() / 1000);
            home.putId({ recent: [
                { id: "730158492616", shown: "730 158 492 616", name: lang === "vi" ? "Máy của mẹ" : "Mum's PC", lastUsed: now - 3600, remembered: true },
                { id: "258640917385", shown: "258 640 917 385", name: "", lastUsed: now - 4 * 86400, remembered: false }] });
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
