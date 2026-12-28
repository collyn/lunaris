import QtQuick
import QtTest
import com.lunaris.client
import "../../qml"

// HomeView.qml off screen with the stand-in HomeBridge of stubs/: the
// computers of the signed-in account as cards; search, All computers /
// Favourites / Recent; what Connect, Files, Wake and the star ask of the
// bridge; the sentences shown when there is nothing to list; a list that
// could not be loaded; 200 computers; a 360x480 window. Pictures to out/.
Item {
    id: root
    width: 1600
    height: 900

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    Component {
        id: bridgeComponent
        HomeBridge {}
    }
    Component {
        id: viewComponent
        HomeView {}
    }
    // The window the view fills: a test gives it its size.
    Item {
        id: frame
        width: 1100
        height: 720
    }

    TestCase {
        name: "Home"
        when: windowShown

        property var home: null
        property var view: null

        // Online, busy, offline that can be woken, offline that cannot;
        // two favourites; three used before (b last, then e, then a).
        readonly property var six: [
            { id: "a", name: "Office PC", status: "Online", os: "windows", version: "0.11.0", addresses: ["10.0.0.2", "192.168.1.20", "fd00::2"],
              favourite: true, lastUsed: 1000, canWake: false, needsApproval: false },
            { id: "b", name: "Build server", status: "Busy", os: "linux", version: "0.11.0", addresses: ["10.0.0.3"],
              favourite: false, lastUsed: 3000, canWake: false, needsApproval: false },
            { id: "c", name: "Living room", status: "Offline", os: "windows", version: "0.10.2", addresses: ["10.0.0.4"],
              favourite: false, lastUsed: 0, canWake: true, needsApproval: false },
            { id: "d", name: "MacBook", status: "Online", os: "macos", version: "0.11.0", addresses: ["172.16.5.9", "10.0.0.5"],
              favourite: true, lastUsed: 0, canWake: false, needsApproval: false },
            { id: "e", name: "Old laptop", status: "Offline", os: "linux", version: "0.9.0", addresses: [],
              favourite: false, lastUsed: 2000, canWake: false, needsApproval: false },
            { id: "f", name: "Reception", status: "Online", os: "", version: "", addresses: ["10.0.0.7"],
              favourite: false, lastUsed: 0, canWake: false, needsApproval: true }
        ]

        function init() {
            I18n.lang = "en";
            frame.width = 1100;
            frame.height = 720;
            home = bridgeComponent.createObject(root);
            home.st = { server: "https://desk.example:8443", signedIn: true, username: "alice", role: "user", busy: false, error: "",
                        signIn: { step: "idle", code: "", qr: "", link: "", expiresIn: 0, error: "" },
                        hosts: six, hostsLoading: false, hostsError: "" };
            view = viewComponent.createObject(frame, { home: home });
            verify(view !== null);
            view.anchors.fill = frame;
            view.forceActiveFocus();
            wait(100);
        }

        function cleanup() {
            if (view) view.destroy();
            if (home) home.destroy();
            view = null;
            home = null;
            I18n.lang = "en";
        }

        function shot(name) {
            wait(200);
            grabImage(frame).save(root.outDir + "/home-" + name + ".png");
        }
        function grid() { return findChild(view, "homeGrid"); }
        // The cards that exist now (a GridView makes only those in view),
        // in the order they are laid out.
        function cardItems() {
            var items = grid().contentItem.children;
            var out = [];
            for (var i = 0; i < items.length; i++) {
                var cell = items[i];
                if (cell.hostId !== undefined) out.push(cell);
            }
            out.sort(function (a, b) { return a.index - b.index; });
            return out;
        }
        // The ids listed, from the first card to the last.
        function ids() {
            var n = grid().count;
            var out = [];
            for (var i = 0; i < n; i++) out.push(grid().model.get(i).hostId);
            return out;
        }
        function part(name) {
            var cells = cardItems();
            for (var i = 0; i < cells.length; i++) {
                var item = findChild(cells[i], name);
                if (item) return item;
            }
            fail("no " + name);
            return null;
        }
        function press(name) {
            var b = name.indexOf("-") > 0 ? part(name) : findChild(view, name);
            verify(b !== null, name);
            verify(b.visible, name + " is shown");
            mouseClick(b);
            wait(50);
        }
        function type(text) {
            var box = findChild(view, "homeSearch");
            mouseClick(box);
            for (var i = 0; i < text.length; i++) keyClick(text[i]);
            wait(50);
        }
        // Whether `item` lies wholly inside `outer` (both shown).
        function inside(item, outer) {
            var p = item.mapToItem(outer, 0, 0);
            return p.x >= -0.5 && p.y >= -0.5 && p.x + item.width <= outer.width + 0.5 && p.y + item.height <= outer.height + 0.5;
        }

        function test_cards_in_the_given_order() {
            compare(ids(), ["a", "b", "c", "d", "e", "f"]);
            compare(cardItems().length, 6);
            compare(findChild(view, "homeServer").text, "desk.example:8443");
            compare(findChild(view, "homeAccount").text, "alice");
            compare(part("name-a").text, "Office PC");
            compare(part("status-a").text, "Online");
            compare(part("status-b").text, "Busy");
            compare(part("status-c").text, "Offline");
            compare(part("address-a").text, "10.0.0.2  +2 more");
            compare(part("address-b").text, "10.0.0.3");
            // Three columns at this width: a, b, c on the first row.
            compare(grid().columns, 3);
            compare(part("host-a").mapToItem(frame, 0, 0).y, part("host-c").mapToItem(frame, 0, 0).y);
            verify(part("host-d").mapToItem(frame, 0, 0).y > part("host-a").mapToItem(frame, 0, 0).y);
            compare(findChild(view, "homeTabAll").count, 6);
            compare(findChild(view, "homeTabFavourites").count, 2);
            compare(findChild(view, "homeTabRecent").count, 3);
            verify(!findChild(view, "homeEmpty").visible);
            verify(!findChild(view, "homeError").visible);
            verify(!findChild(view, "homeLoading").visible);
            shot("cards");
            Theme.mode = "light";
            shot("cards-light");
            Theme.mode = "system";
            I18n.lang = "vi";
            shot("cards-vi");
        }

        function test_other_kinds_of_computers_and_open_ones() {
            home.put({ open: ["d"], hosts: six.concat([
                { id: "a/mac-1", name: "mac", status: "Online", os: "", version: "", addresses: [], favourite: false, lastUsed: 0, canWake: false,
                  needsApproval: false, kind: "VNC", via: "Office PC", canFiles: false }]) });
            wait(50);
            compare(findChild(view, "kind-a/mac-1").text, "·  VNC");
            compare(findChild(view, "address-a/mac-1").text, "Through Office PC");
            verify(!findChild(view, "files-a/mac-1").visible);
            verify(findChild(view, "files-d").visible);
            compare(findChild(view, "connect-d").text, "Show window");
            compare(findChild(view, "connect-a").text, "Connect");
            wait(250);
            grabImage(root).save(root.outDir + "/home-kinds.png");
            // The same computers in the server's web page.
            var links = [];
            view.openLink = function (link) { links.push(link); };
            mouseClick(findChild(view, "web-a/mac-1"));
            mouseClick(findChild(view, "web-d"));
            compare(links, ["https://desk.example:8443/#open=a%2Fmac-1", "https://desk.example:8443/#open=d"]);
            verify(!findChild(view, "web-e").visible);
            view.query = "vnc";
            compare(view.shownCount, 1);
        }

        function test_search_filters() {
            type("office");
            compare(ids(), ["a"]);
            shot("search");
            // By address, and by id; the case does not matter.
            view.query = "172.16";
            compare(ids(), ["d"]);
            view.query = "10.0.0.";
            compare(ids(), ["a", "b", "c", "d", "f"]);
            view.query = "E";
            compare(ids(), ["a", "b", "e", "f"]);   // Offic-e, s-e-rver, the id e, R-e-ception
            view.query = "RECEPTION";
            compare(ids(), ["f"]);
            view.query = "  ";
            compare(ids().length, 6);
            // The cross empties the box.
            view.query = "mac";
            press("homeSearchClear");
            compare(view.query, "");
            compare(ids().length, 6);
        }

        function test_favourites_and_recent() {
            press("homeTabFavourites");
            compare(view.show, "favourites");
            compare(ids(), ["a", "d"]);
            shot("favourites");
            press("homeTabRecent");
            // The one used last comes first.
            compare(ids(), ["b", "e", "a"]);
            shot("recent");
            // The search goes on within the tab.
            view.query = "o";
            compare(ids(), ["e", "a"]);
            view.query = "";
            press("homeTabAll");
            compare(ids(), ["a", "b", "c", "d", "e", "f"]);
        }

        function test_buttons_ask_the_bridge() {
            press("connect-b");
            press("files-a");
            press("wake-c");
            press("star-b");
            press("star-a");
            compare(home.calls, [["connectTo", "b"], ["openFiles", "a"], ["wake", "c"],
                                 ["setFavourite", "b", true], ["setFavourite", "a", false]]);
            // The bridge then says who is a favourite: the star and the count follow.
            var hosts = JSON.parse(JSON.stringify(six));
            hosts[1].favourite = true;
            home.put({ hosts: hosts });
            verify(part("star-b").on);
            compare(findChild(view, "homeTabFavourites").count, 3);
            press("homeRefresh");
            press("homeSignOut");
            compare(home.calls.slice(5), [["refreshHosts"], ["signOut"]]);
        }

        function test_offline_cannot_connect() {
            verify(!part("connect-c").enabled);
            verify(!part("files-c").enabled);
            verify(part("wake-c").visible);
            // Offline without Wake-on-LAN: no Wake button; online: none either.
            verify(!part("wake-e").visible);
            verify(!part("wake-a").visible);
            verify(part("connect-a").enabled);
            verify(part("connect-b").enabled);
            mouseClick(part("connect-c"));
            mouseDoubleClickSequence(part("host-c"), 20, 60);
            compare(home.calls, []);
        }

        function test_double_click_connects() {
            // On the card itself, away from its buttons.
            mouseDoubleClickSequence(part("host-d"), 150, 62);
            compare(home.calls, [["connectTo", "d"]]);
            verify(part("host-d").current);
        }

        function test_keys() {
            mouseClick(part("host-a"), 150, 62);
            verify(grid().activeFocus);
            compare(grid().currentIndex, 0);
            keyClick(Qt.Key_Right);
            compare(grid().currentIndex, 1);
            keyClick(Qt.Key_Down);
            compare(grid().currentIndex, 4);
            keyClick(Qt.Key_Left);
            compare(grid().currentIndex, 3);
            shot("keys");
            keyClick(Qt.Key_Return);
            compare(home.calls, [["connectTo", "d"]]);
            // Enter on a computer that is off does nothing.
            keyClick(Qt.Key_Right);
            keyClick(Qt.Key_Return);
            compare(home.calls.length, 1);
            // Typing goes to the search box.
            keyClick("m");
            keyClick("a");
            keyClick("c");
            compare(view.query, "mac");
            verify(findChild(view, "homeSearch").input.activeFocus);
            compare(ids(), ["d"]);
            // Enter with one computer left connects to it.
            keyClick(Qt.Key_Return);
            compare(home.calls, [["connectTo", "d"], ["connectTo", "d"]]);
            // Escape empties the box; Down goes into the cards.
            keyClick(Qt.Key_Escape);
            compare(view.query, "");
            keyClick(Qt.Key_Down);
            verify(grid().activeFocus);
        }

        function test_refresh_keeps_the_place() {
            mouseClick(part("host-e"), 150, 62);
            compare(grid().currentIndex, 4);
            var card = part("host-e");
            // The same computers again, one changed: the cards stay, and the chosen one.
            var hosts = JSON.parse(JSON.stringify(six));
            hosts[4].status = "Online";
            home.put({ hosts: hosts, hostsLoading: true });
            compare(grid().currentIndex, 4);
            verify(part("host-e") === card);
            compare(part("status-e").text, "Online");
            verify(part("connect-e").enabled);
            // Loading: a line under the header, the list as it was.
            verify(findChild(view, "homeLoading").visible);
            compare(cardItems().length, 6);
            shot("loading");
            // One computer gone: the chosen one is still chosen.
            hosts.splice(0, 1);
            home.put({ hosts: hosts, hostsLoading: false });
            compare(ids(), ["b", "c", "d", "e", "f"]);
            compare(grid().currentIndex, 3);
        }

        function test_empty_states() {
            var empty = findChild(view, "homeEmpty");
            var title = findChild(view, "homeEmptyTitle");
            var hint = findChild(view, "homeEmptyHint");
            // Nothing matches the search.
            view.query = "zzz";
            compare(ids(), []);
            verify(empty.visible);
            compare(empty.kind, "search");
            compare(title.text, "No computer matches");
            shot("empty-search");
            press("homeEmptyClear");
            compare(view.query, "");
            verify(!empty.visible);
            // No favourites, none used.
            var hosts = JSON.parse(JSON.stringify(six));
            for (var i = 0; i < hosts.length; i++) { hosts[i].favourite = false; hosts[i].lastUsed = 0; }
            home.put({ hosts: hosts });
            press("homeTabFavourites");
            compare(empty.kind, "favourites");
            compare(title.text, "No favourites yet");
            verify(hint.text.indexOf("star") > 0);
            shot("empty-favourites");
            press("homeTabRecent");
            compare(empty.kind, "recent");
            compare(title.text, "No computer used yet");
            shot("empty-recent");
            // No computers on the server: where they come from.
            home.put({ hosts: [] });
            compare(empty.kind, "none");
            compare(title.text, "No computers yet");
            verify(hint.text.indexOf("web page") > 0);
            verify(!findChild(view, "homeSearch").visible);
            shot("empty-none");
            // The first load.
            home.put({ hosts: [], hostsLoading: true });
            compare(empty.kind, "loading");
            compare(title.text, "Loading computers…");
            verify(findChild(view, "homeLoading").visible);
            shot("empty-loading");
        }

        function test_error_and_retry() {
            home.put({ hostsError: "The server did not answer." });
            var box = findChild(view, "homeError");
            verify(box.visible);
            var text = findChild(view, "homeErrorText");
            compare(text.text, "The server did not answer.");
            verify(Qt.colorEqual(text.color, Theme.danger));
            // The list shown before stays.
            compare(cardItems().length, 6);
            shot("error");
            press("homeRetry");
            compare(home.calls, [["refreshHosts"]]);
            // Nothing loaded at all: the error alone, no second sentence.
            home.put({ hosts: [], hostsError: "The server did not answer." });
            verify(box.visible);
            verify(!findChild(view, "homeEmpty").visible);
            shot("error-no-list");
            home.put({ hosts: six, hostsError: "" });
            verify(!box.visible);
        }

        function many(n) {
            var hosts = [];
            for (var i = 0; i < n; i++) {
                hosts.push({ id: "h" + i, name: "Computer " + (i + 1), status: i % 5 === 0 ? "Offline" : i % 7 === 0 ? "Busy" : "Online",
                             os: ["windows", "linux", "macos"][i % 3], version: "0.11.0", addresses: ["10.1." + Math.floor(i / 250) + "." + (i % 250 + 1)],
                             favourite: i % 10 === 0, lastUsed: i % 4 === 0 ? 1000 + i : 0, canWake: i % 2 === 0, needsApproval: false });
            }
            return hosts;
        }

        function test_two_hundred_computers() {
            home.put({ hosts: many(200) });
            compare(grid().count, 200);
            compare(findChild(view, "homeTabAll").count, 200);
            wait(100);
            // Only the cards in view and a few rows around them exist.
            var made = cardItems().length;
            verify(made >= 9, "cards made: " + made);
            verify(made <= 40, "cards made: " + made);
            shot("200");
            // The end of the list is reached, with as few cards.
            grid().positionViewAtEnd();
            wait(100);
            verify(cardItems().length <= 40, "cards made at the end: " + cardItems().length);
            compare(part("name-h199").text, "Computer 200");
            verify(inside(part("host-h199"), grid()));
            shot("200-end");
            // A key moves through them and the view follows.
            grid().positionViewAtBeginning();
            mouseClick(part("host-h0"), 150, 62);
            for (var i = 0; i < 30; i++) keyClick(Qt.Key_Down);
            compare(grid().currentIndex, 90);
            tryVerify(function () { return inside(part("host-h90"), grid()); });
            // 1000 are no heavier.
            home.put({ hosts: many(1000) });
            wait(100);
            verify(cardItems().length <= 40);
        }

        function test_small_window() {
            frame.width = 360;
            frame.height = 480;
            wait(150);
            verify(view.compact);
            compare(grid().columns, 1);
            // The header and the tabs fit.
            var names = ["homeServer", "homeRefresh", "homeSignOut", "homeSearch", "homeTabAll", "homeTabFavourites", "homeTabRecent"];
            for (var i = 0; i < names.length; i++) {
                var item = findChild(view, names[i]);
                verify(item.visible, names[i]);
                verify(inside(item, view), names[i] + " is inside the window");
            }
            verify(!findChild(view, "homeServer").truncated);
            // Each card that is made is as wide as the list allows, and its
            // parts are inside it, none over another.
            var cells = cardItems();
            verify(cells.length >= 2);
            for (var c = 0; c < cells.length; c++) {
                var id = cells[c].hostId;
                var card = part("host-" + id);
                verify(card.mapToItem(view, 0, 0).x >= 0 && card.mapToItem(view, card.width, 0).x <= 360, "card " + id);
                var parts = ["name-", "status-", "address-", "star-", "connect-", "files-", "wake-"];
                for (var p = 0; p < parts.length; p++) {
                    var it = part(parts[p] + id);
                    if (it.visible) verify(inside(it, card), parts[p] + id + " is inside its card");
                }
                verify(!part("name-" + id).truncated, "name of " + id);
                verify(!part("address-" + id).truncated, "address of " + id);
                var files = part("files-" + id);
                var wake = part("wake-" + id);
                if (wake.visible) verify(files.mapToItem(card, files.width, 0).x <= wake.mapToItem(card, 0, 0).x, "Files and Wake of " + id);
            }
            shot("small");
            // The offline computer with its Wake button, scrolled to.
            grid().positionViewAtIndex(2, GridView.Beginning);
            shot("small-wake");
            I18n.lang = "vi";
            wait(100);
            for (var k = 0; k < names.length; k++)
                verify(inside(findChild(view, names[k]), view), names[k] + " is inside the window (vi)");
            shot("small-vi");
            I18n.lang = "en";
            // An error and a search with no match, in the same room.
            home.put({ hostsError: "The server did not answer. Check the network of this computer, then try again." });
            view.query = "zzz";
            wait(100);
            verify(inside(findChild(view, "homeRetry"), view));
            verify(inside(findChild(view, "homeEmptyClear"), view));
            shot("small-error-empty");
        }

        function test_a_sentence_is_shown_until_dismissed() {
            verify(!findChild(view, "homeNotice").visible);
            // Something failed (a computer that could not be opened).
            home.put({ error: "This computer is offline." });
            wait(50);
            var line = findChild(view, "homeNotice");
            verify(line.visible);
            verify(line.failed);
            compare(findChild(view, "homeNoticeText").text, "This computer is offline.");
            shot("error-line");
            press("homeNoticeClose");
            compare(home.calls, [["dismiss"]]);
            verify(!line.visible);
            // Something was done: the wake-up, with the computers it went through.
            home.put({ notice: "Wake-up sent (also through Office PC, NAS). It can take a minute to come online." });
            wait(50);
            verify(line.visible);
            verify(!line.failed);
            I18n.lang = "vi";
            compare(findChild(view, "homeNoticeText").text, "Đã gửi lệnh bật máy (kèm qua Office PC, NAS). Máy có thể mất khoảng một phút để online.");
            shot("notice-line-vi");
            // In a small window the sentence wraps inside it.
            I18n.lang = "en";
            frame.width = 360;
            frame.height = 480;
            wait(100);
            verify(inside(findChild(view, "homeNoticeText"), view));
            verify(inside(findChild(view, "homeNoticeClose"), view));
        }

        function test_the_card_being_opened_says_so() {
            compare(part("connect-b").text, "Connect");
            home.put({ connecting: "b" });
            wait(50);
            compare(part("connect-b").text, "Connecting…");
            compare(part("connect-a").text, "Connect");
            // Nothing else is opened meanwhile.
            verify(!part("connect-a").enabled);
            verify(!part("files-a").enabled);
            mouseDoubleClickSequence(part("host-d"), 150, 62);
            compare(home.calls, []);
            shot("connecting");
            home.put({ connecting: "" });
            wait(50);
            compare(part("connect-b").text, "Connect");
            verify(part("connect-a").enabled);
        }

        function test_large_window() {
            frame.width = 1600;
            frame.height = 900;
            home.put({ hosts: many(40) });
            wait(150);
            compare(grid().columns, 5);
            shot("large");
        }
    }
}
