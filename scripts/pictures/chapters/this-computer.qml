import QtQuick
import "../kit"

// The page This computer and the ID panel, part by part.
Item {
    width: 200
    height: 100
    Shots {
        chapter: "this-computer"
        signedIn: false
        function test_page() {
            size(1300, 790);
            page("here");
            wait(300);
            mark([part("herePeople"), part("hereId"), part("hereServer"), part("hereOwnServer"), part("hereAgent")]);
            shot("page");
        }
        function test_people() {
            size(1300, 860);
            page("here");
            var now = Date.now() / 1000;
            home.putMachine({ people: [{ id: "x1", name: "Anna", since: now - 320, viewerId: "730 158 492 616" }, { id: "x2", name: "", since: now - 20, viewerId: "258 640 917 385" }] });
            crop("people", [part("herePeople")], 14);
        }
        function test_by_id() {
            size(1300, 900);
            page("here");
            home.putHere({ accountList: ["abcdefgh23456723"], blocked: [{ id: "615203948177", shown: "615 203 948 177" }] });
            wait(200);
            mark([part("hereShare"), part("hereChoose"), part("hereGuests"), part("hereClipboard"), part("hereFiles"), part("hereAskNew"), part("hereClaim"), part("hereUnblock-615203948177")]);
            crop("by-id", [part("hereId")], 14);
        }
        function test_server() {
            size(1300, 860);
            page("here");
            joined();
            home.putMachine({ lunadesk: { address: "https://quiet-river-4821.lunadesk.link", name: "quiet-river-4821", phase: "connected", error: "", twoStep: true, qr: "" } });
            crop("server", [part("hereServer")], 14);
        }
        function test_join() {
            size(1300, 860);
            page("here");
            mouseClick(part("hereJoin"));
            wait(200);
            part("hereAddress").text = "desk.example";
            part("hereUser").text = "alice";
            part("herePassword").text = "sample-pass";
            crop("join", [part("hereServer")], 14);
        }
        function test_own_server() {
            size(1300, 860);
            page("here");
            home.putMachine({ ownServer: { installed: true, canSetUp: false, is: "on", page: "http://localhost:8090/", answers: true, setup: false } });
            crop("own-server", [part("hereOwnServer")], 14);
        }
        function test_lunaris() {
            size(1300, 860);
            page("here");
            mark([part("hereCheck"), part("hereAutostart"), part("hereRestart")]);
            crop("lunaris", [part("hereAgent")], 14);
        }
        function test_panel_of_a_server() {
            size(1280, 600);
            joined();
            home.putHere({ enabled: false });
            wait(100);
            crop("panel-server", [part("navPanel")], 20);
            mouseClick(here("idShare"));
            tryVerify(function () { return findChild(part("navPanel"), "idOffDialog").opened; });
            crop("turn-off", [findChild(part("navPanel"), "idOffDialog").contentItem], 21);
        }
        function test_all_off() {
            size(1300, 560);
            joined();
            home.putHere({ enabled: false, allOff: true });
            page("here");
            crop("all-off", [part("hereAllOff")], 14);
        }
        function test_mac() {
            size(1000, 720);
            page("here");
            home.putMachine({ missing: ["accessibility"], name: "Studio Mac" });
            crop("mac", [part("herePermissions")], 14);
        }
        function joined() { home.putMachine({ joined: true, connected: true, server: "https://desk.example/" }); }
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
