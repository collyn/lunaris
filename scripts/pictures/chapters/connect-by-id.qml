import QtQuick
import "../kit"

// Connecting by ID: both computers.
Item {
    width: 200
    height: 100
    Shots {
        chapter: "connect-by-id"
        signedIn: false
        function test_panel() {
            size(1280, 600);
            home.putHere({ enabled: false, online: false });
            wait(100);
            crop("off", [part("navPanel")], 20);
            home.putHere({ enabled: true, online: true });
            wait(100);
            mark([here("idShare"), here("idCopy"), here("idCopyPassword"), here("idEye"), here("idMore")]);
            crop("on", [part("navPanel")], 20);
            unmark();
            mouseClick(here("idMore"));
            tryVerify(function () { return part("idCopyBoth").visible; });
            crop("menu", [part("navPanel"), part("idConnect"), part("idHereSettings")], 20);
        }
        function test_choose() {
            size(1000, 560);
            mouseClick(here("idMore"));
            tryVerify(function () { return part("idChoose").visible; });
            wait(200);
            mouseClick(part("idChoose"));
            tryVerify(function () { return part("idChooser").opened; });
            part("idChosen").text = "three green boats 7";
            crop("choose", [part("idChooser").contentItem], 20);
        }
        function test_connect() {
            size(1280, 560);
            used();
            wait(300);
            part("idField").text = "258 640 917 385";
            mark([part("idField"), part("idConnect"), part("idWeb")]);
            shot("app");
            unmark();
            home.putId({ recent: [] });
            wait(200);
            mouseClick(part("idConnect"));
            tryVerify(function () { return part("idPasswordDialog").opened; });
            part("idPasswordField").text = "h3vw 8ntc p6ye";
            crop("password", [part("idPasswordDialog").contentItem], 20);
        }
        function test_list() {
            size(1280, 560);
            used();
            wait(300);
            mouseClick(part("more-258640917385"));
            tryVerify(function () { return part("idRename").visible; });
            crop("list", [part("connect-730158492616"), part("homeSignIn"), part("idForget")], 14);
        }
        function test_who() {
            size(1300, 900);
            page("here");
            home.putHere({ guests: false, accountList: ["abcdefgh23456723"], blocked: [{ id: "615203948177", shown: "615 203 948 177" }] });
            wait(300);
            mark([part("hereGuests"), part("hereClaim"), part("hereForget-abcdefgh23456723"), part("hereUnblock-615203948177")]);
            crop("who", [part("hereId")], 14);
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
