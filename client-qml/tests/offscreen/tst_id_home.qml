import QtQuick
import QtTest
import com.lunaris.client
import "../../qml"

// IdHome.qml off screen with the stand-in HomeBridge of stubs/: this
// computer's ID and its switch, the box for another computer's ID, the
// password's dialog, the computers used before, the very first screen.
// Pictures to out/.
Item {
    id: root
    width: 1300
    height: 760

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    Component { id: bridgeComponent; HomeBridge {} }
    Component { id: viewComponent; IdHome {} }
    Item { id: frame; width: 960; height: 620 }
    TextEdit { id: paste; visible: false }
    SignalSpy { id: serverAsked; signalName: "serverRequested" }

    TestCase {
        name: "IdHome"
        when: windowShown

        property var home: null
        property var view: null
        readonly property int now: Math.floor(Date.now() / 1000)
        readonly property var two: [
            { id: "730158492616", shown: "730 158 492 616", name: "Mum's PC", lastUsed: now - 90000, remembered: false },
            { id: "111222333444", shown: "111 222 333 444", name: "", lastUsed: now - 4 * 86400, remembered: true }
        ]

        function init() {
            I18n.lang = "en";
            frame.width = 960;
            frame.height = 620;
            home = bridgeComponent.createObject(root);
            view = viewComponent.createObject(frame, { home: home });
            verify(view !== null);
            view.anchors.fill = frame;
            serverAsked.target = view;
            serverAsked.clear();
            wait(50);
        }
        function cleanup() {
            if (view) view.destroy();
            if (home) home.destroy();
            view = null;
            home = null;
            I18n.lang = "en";
            wait(0);
        }
        function shot(name) { wait(250); grabImage(root).save(root.outDir + "/id-home-" + name + ".png"); }
        function part(name) { var p = findChild(root.Window.window.contentItem, name) || findChild(view, name); verify(p !== null, name); return p; }
        // Brings a card's part into the window, as a person scrolls to it.
        function shown(id) {
            var grid = findChild(view, "homeGrid");
            for (var i = 0; i < grid.count; i++) if (grid.model.get(i).hostId === id) grid.positionViewAtIndex(i, GridView.Contain);
            wait(20);
        }
        function pressOn(what, id) { shown(id); mouseClick(part(what + id)); }
        function fromMenu(name) {
            mouseClick(part("idMore"));
            tryVerify(function () { return part(name).visible; });
            mouseClick(part(name));
        }
        function linkOff() { part("linkSaid").link = ""; }
        function dialog() { return findChild(view, "idPasswordDialog"); }

        function test_the_switch_says_what_the_computer_does() {
            verify(!part("idShare").checked);
            verify(part("idOffText").visible);
            shot("off");
            mouseClick(part("idShare"));
            compare(home.calls, [["idShare", true]]);
            // Not on before the agent says so.
            verify(!part("idShare").checked);
            home.putHere({ busy: true });
            verify(!part("idShare").enabled);
            home.putHere({ busy: false, enabled: true });
            verify(part("idShare").checked);
            compare(part("idHere").text, "482 913 067 251");
            compare(part("idPassword").text, "••••••••");
            compare(part("idOnline").text, "Connecting to Lunadesk…");
            home.putHere({ online: true });
            compare(part("idOnline").text, "Ready for connections");
            // macOS does not allow it yet: said here, with the way to the page.
            verify(!part("idAllow").visible);
            home.putMachine({ missing: ["accessibility"] });
            tryCompare(part("idOnline"), "text", "macOS does not allow it yet.");
            verify(part("idAllow").visible);
            home.putMachine({ missing: [] });
            tryCompare(part("idOnline"), "text", "Ready for connections");
            verify(!part("idAccountsOnly").visible);
            home.putId({ recent: two });
            shot("on");
            I18n.lang = "vi";
            shot("on-vi");
            I18n.lang = "en";
            mouseClick(part("idShare"));
            compare(home.calls[1], ["idShare", false]);
        }

        // Used by its ID before and on the server signed in to: one card,
        // the server's, and its ID when the server does not reach it.
        function test_one_computer_is_one_card() {
            function pc(status) { return { id: "h1", name: "Office", status: status, os: "windows", addresses: ["10.0.0.5"], lastUsed: 0, kind: "", lunadeskId: "730158492616" }; }
            home.put({ signedIn: true, server: "https://desk.example/", username: "huy" });
            home.putId({ recent: two });
            var grid = findChild(view, "homeGrid");
            compare(grid.count, 2);
            home.put({ hosts: [pc("Online")] });
            compare(grid.count, 2, "Office once, and the other ID");
            wait(50);
            // Its button, and its ID typed, go through the server.
            pressOn("connect-", "h1");
            compare(home.calls.pop(), ["connectTo", "h1"]);
            part("idField").text = "730 158 492 616";
            mouseClick(part("idConnect"));
            compare(home.calls.pop(), ["connectTo", "h1"]);
            verify(!dialog().visible);
            // By its ID all the same, at the arrow.
            pressOn("ways-", "h1");
            tryVerify(function () { return part("wayId").visible; });
            shot("one-card");
            wait(250);
            mouseClick(part("wayId"));
            tryVerify(function () { return dialog().visible; });
            compare(dialog().computerId, "730158492616");
            dialog().close();
            wait(300);
            // The server does not reach it: its ID may.
            home.put({ hosts: [pc("Offline")] });
            compare(grid.count, 2);
            wait(50);
            home.calls = [];
            pressOn("connect-", "h1");
            tryVerify(function () { return dialog().visible; });
            verify(home.calls.every(function (c) { return c[0] !== "connectTo"; }));
            dialog().close();
            wait(300);
            // Signed out, only the ID is left.
            home.put({ signedIn: false, hosts: [] });
            compare(grid.count, 2);
            verify(findChild(view, "connect-730158492616") !== null);
        }

        // A server's computer: the switch is for its people too.
        function test_the_switch_of_a_computer_of_a_server() {
            home.putMachine({ running: true, joined: true, connected: true, server: "https://desk.example:8443/" });
            home.putHere({ agent: "here", enabled: false, allOff: false });
            tryVerify(function () { return part("idShare").checked; });
            verify(part("idOffText").text.indexOf("desk.example:8443") > 0);
            mouseClick(part("idAlso"));
            compare(home.calls.pop(), ["idShare", true]);
            mouseClick(part("idShare"));
            tryVerify(function () { return part("idOffYes").visible; });
            verify(part("idOffDialogText").text.indexOf("desk.example:8443") > 0);
            compare(home.calls.length, 0, "said before it is done");
            wait(200);
            shot("off-server");
            mouseClick(part("idOffYes"));
            compare(home.calls.pop(), ["machineId", "remote-off", ""]);
            home.putHere({ allOff: true });
            tryVerify(function () { return !part("idShare").checked; });
            wait(200);
            mouseClick(part("idShare"));
            compare(home.calls.pop(), ["machineId", "remote-on", ""]);
        }

        function test_the_password_can_be_hidden_and_changed_and_copied() {
            home.putHere({ enabled: true, online: true });
            compare(part("idPassword").text, "••••••••", "hidden until it is asked for");
            compare(part("idEye").iconName, "eye");
            mouseClick(part("idEye"));
            compare(part("idPassword").text, "k7m4 x9qp 2rdz");
            compare(part("idEye").iconName, "eyeOff");
            shot("password-shown");
            mouseClick(part("idEye"));
            compare(part("idPassword").text, "••••••••");
            // By itself after a while, and when the page is left.
            view.passwordHides = 100;
            mouseClick(part("idEye"));
            verify(view.passwordShown);
            tryCompare(view, "passwordShown", false);
            view.passwordHides = 30000;
            mouseClick(part("idEye"));
            view.visible = false;
            view.visible = true;
            compare(part("idPassword").text, "••••••••");
            fromMenu("idNewPassword");
            tryVerify(function () { return home.calls.length === 1; });
            compare(home.calls, [["idNewPassword"]]);
            mouseClick(part("idCopy"));
            compare(part("idOnline").text, "ID copied");
            mouseClick(part("idCopyPassword"));
            compare(part("idOnline").text, "Password copied");
            paste.text = "";
            paste.paste();
            compare(paste.text, "k7m4 x9qp 2rdz");
            mouseClick(part("idMore"));
            tryVerify(function () { return part("idCopyBoth").visible; });
            shot("more");
            mouseClick(part("idCopyBoth"));
            tryCompare(part("idOnline"), "text", "ID and password copied");
            compare(view.invitation(), "My Lunaris ID: 482 913 067 251\nPassword: k7m4 x9qp 2rdz");
        }

        function test_a_password_of_ones_own() {
            home.putHere({ enabled: true, online: true });
            fromMenu("idChoose");
            tryVerify(function () { return part("idChooser").opened; });
            part("idChosen").text = "three green boats 7";
            shot("choose");
            mouseClick(part("idChooseKeep"));
            compare(home.calls, [["machineId", "password", "three green boats 7"]]);
            tryVerify(function () { return !part("idChooser").visible; });
            compare(part("idChosen").text, "");
            home.put({ machine: { about: "id", bad: true, said: "Too short." } });
            compare(part("idHereError").text, "Too short.");
            // Who may connect is on the page of this computer.
            var asked = 0;
            view.settingsRequested.connect(function () { asked++; });
            mouseClick(part("idMore"));
            tryVerify(function () { return part("idHereSettings").visible; });
            mouseClick(part("idHereSettings"));
            tryVerify(function () { return asked === 1; });
        }

        function test_an_id_opens_in_the_browser_too() {
            var links = [];
            view.openLink = function (link) { links.push(link); };
            mouseClick(part("idWeb"));
            part("idField").text = "730 158 492 616";
            mouseClick(part("idWeb"));
            compare(links, ["https://app.lunadesk.net/remote", "https://app.lunadesk.net/remote#id=730158492616"]);
        }

        function test_a_computer_that_is_open_comes_forward() {
            home.put({ open: ["730158492616"] });
            home.putId({ recent: two });
            wait(50);
            compare(part("connect-730158492616").text, "Show window");
            compare(part("connect-111222333444").text, "Connect");
            pressOn("connect-", "730158492616");
            compare(home.calls, [["showWindow", "730158492616"]]);
            verify(!dialog().visible);
        }

        function test_a_computer_for_accounts_only_says_so() {
            home.putHere({ enabled: true, online: true, guests: false, accounts: 1 });
            verify(part("idAccountsOnly").visible);
            wait(50);
            mouseClick(part("idLetAnyone"));
            compare(home.calls, [["idLetAnyone"]]);
            home.putHere({ error: "This setting could not be changed." });
            compare(part("idHereError").text, "This setting could not be changed.");
        }

        function test_an_id_is_grouped_and_checked() {
            var field = part("idField");
            field.input.forceActiveFocus();
            var typed = "7301584";
            for (var i = 0; i < typed.length; i++) keyClick(typed[i]);
            compare(field.text, "730 158 4");
            mouseClick(part("idConnect"));
            compare(part("idNoticeText").text, "An ID has 12 digits.");
            verify(!dialog().visible);
            typed = "92616";
            for (i = 0; i < typed.length; i++) keyClick(typed[i]);
            compare(field.text, "730 158 492 616");
            verify(!part("idNotice").visible);
            keyClick(Qt.Key_Return);
            tryCompare(dialog(), "opened", true);
            compare(findChild(dialog().contentItem, "idPasswordTitle").text, "Connect to 730 158 492 616");
        }

        function test_the_password_is_asked_and_sent() {
            home.putId({ recent: two });
            wait(50);
            pressOn("connect-", "730158492616");
            tryCompare(dialog(), "opened", true);
            var inside = dialog().contentItem;
            compare(findChild(inside, "idPasswordTitle").text, "Connect to Mum's PC");
            shot("password");
            var field = findChild(inside, "idPasswordField");
            verify(field.input.activeFocus);
            home.idAnswer = "Enter the password shown on that computer.";
            keyClick(Qt.Key_Return);
            compare(findChild(inside, "idPasswordWhy").text, "Enter the password shown on that computer.");
            verify(dialog().visible);
            home.idAnswer = "";
            field.text = "h3vw 8ntc p6ye";
            mouseClick(findChild(inside, "idRemember"));
            mouseClick(findChild(inside, "idPasswordConnect"));
            compare(home.calls[home.calls.length - 1], ["idConnect", "730158492616", "h3vw 8ntc p6ye", true]);
            tryCompare(dialog(), "visible", false);
            // Nothing typed stays behind.
            compare(field.text, "");
        }

        function test_a_remembered_password_is_not_asked_until_it_is_wrong() {
            home.putId({ recent: two });
            wait(50);
            pressOn("connect-", "111222333444");
            compare(home.calls[home.calls.length - 1], ["idConnect", "111222333444", "", false]);
            verify(!dialog().visible);
            home.putId({ askAgain: "111222333444" });
            tryCompare(dialog(), "opened", true);
            compare(findChild(dialog().contentItem, "idPasswordWhy").text, "Wrong password.");
            compare(home.calls[home.calls.length - 1], ["idAskedAgain"]);
            shot("wrong-password");
        }

        function test_the_first_screen_asks_what_for() {
            home.putId({ welcome: true });
            verify(part("idWelcome").visible);
            verify(!part("idField").visible);
            shot("welcome");
            I18n.lang = "vi";
            shot("welcome-vi");
            I18n.lang = "en";
            mouseClick(part("idWelcomeServer"));
            compare(serverAsked.count, 1);
            // The question is answered too: this computer is not shared.
            compare(home.calls, [["idWelcomed", false]]);
            home.calls = [];
            mouseClick(part("idWelcomeControl"));
            compare(home.calls, [["idWelcomed", false]]);
            mouseClick(part("idWelcomeHelp"));
            compare(home.calls[1], ["idWelcomed", true]);
        }

        function test_what_went_wrong_is_said() {
            home.put({ error: "That computer did not answer." });
            compare(part("idNoticeText").text, "That computer did not answer.");
            I18n.lang = "vi";
            compare(part("idNoticeText").text, "Máy kia không trả lời.");
            // Every sentence the app and the agent say here is translated.
            var said = ["Wrong password.", "An ID has 12 digits.", "Too many wrong passwords. Try again later.",
                        "Too many tries. Wait a minute and try again.", "That computer does not let you in.",
                        "Lunadesk cannot be reached. Check the internet connection.", "The connection could not be made. Try again."];
            for (var i = 0; i < said.length; i++) verify(I18n.t(said[i]) !== said[i], said[i]);
        }

        function test_the_computers_used_and_the_servers_are_one_list() {
            home.put({ server: "https://desk.example", signedIn: true, username: "alice", hosts: [
                { id: "a", name: "Office PC", status: "Online", os: "windows", addresses: ["10.0.0.2"], favourite: false, lastUsed: 5 }] });
            home.putId({ recent: two });
            wait(50);
            compare(part("homeTabAll").count, 3);
            compare(part("name-730158492616").text, "Mum's PC");
            compare(part("address-730158492616").text, "730 158 492 616");
            verify(!part("star-730158492616").visible);
            verify(!part("files-730158492616").visible);
            verify(part("more-a").visible);
            shot("both");
            var links = [];
            view.openLink = function (link) { links.push(link); };
            // A card is seen whole in a low window too.
            var grid = part("homeGrid");
            verify(grid.cellHeight <= grid.height, grid.cellHeight + " in " + grid.height);
            shot("cards");
            pressOn("ways-", "730158492616");
            tryVerify(function () { return part("wayWeb").visible; });
            verify(!part("wayApps").visible);
            wait(250);
            mouseClick(part("wayWeb"));
            compare(links, ["https://app.lunadesk.net/remote#id=730158492616"]);
            // It is said, as the page may come up out of sight.
            verify(part("linkSaid").visible);
            verify(part("linkSaidText").text.indexOf("Opened in your browser") === 0);
            shot("browser");
            mouseClick(part("linkSaidCopy"));
            verify(!part("linkSaid").visible);
            paste.clear(); paste.paste();
            compare(paste.text, links[0]);
            view.openLink = function () { return false; };
            view.browse("https://x");
            verify(part("linkSaidText").text.indexOf("could not be opened") > 0);
            view.openLink = function (link) { links.push(link); };
            linkOff();
            part("homeView").query = "492 616";
            compare(part("homeView").shownCount, 1);
            compare(part("homeView").plain("Máy Mẹ, Đà Nẵng"), "may me, da nang");
            part("homeView").query = "";
            pressOn("more-", "730158492616");
            tryVerify(function () { return part("idForget").visible; });
            mouseClick(part("idForget"));
            tryVerify(function () { return part("idForgetYes").visible; });
            verify(!home.calls.some(function (c) { return c[0] === "idForget"; }), "asked first");
            wait(200);
            mouseClick(part("idForgetYes"));
            tryVerify(function () { return home.calls.some(function (c) { return c[0] === "idForget" && c[1] === "730158492616"; }); });
            part("homeGrid").positionViewAtEnd();
            wait(50);
            pressOn("connect-", "a");
            compare(home.calls[home.calls.length - 1], ["connectTo", "a"]);
        }

        function test_the_list_has_the_whole_width() {
            home.putHere({ enabled: true, online: true });
            var six = [];
            for (var i = 0; i < 6; i++) six.push({ id: "h" + i, name: "PC " + i, status: i % 3 ? "Online" : "Offline", os: ["windows", "linux", "macos"][i % 3], addresses: ["10.0.0." + i], favourite: false, lastUsed: 5 });
            home.put({ server: "https://desk.example", signedIn: true, username: "alice", hosts: six });
            // (The window's size as it opens, without its menu; a smaller one.)
            [[1080, 720, 3], [960, 620, 3], [780, 600, 2]].forEach(function (size) {
                frame.width = size[0]; frame.height = size[1];
                ["en", "vi"].forEach(function (lang) {
                    I18n.lang = lang;
                    wait(80);
                    var name = size[0] + " " + lang;
                    compare(part("homeGrid").columns, size[2], name);
                    var panel = part("idPanel"), list = part("homeView");
                    compare(Math.round(list.mapToItem(frame, 0, 0).x), Math.round(panel.mapToItem(frame, 0, 0).x), name);
                    verify(list.mapToItem(frame, 0, 0).y >= panel.mapToItem(frame, 0, panel.height).y, name);
                    ["idWeb"].forEach(function (n) { var b = part(n); verify(!b.visible || b.mapToItem(frame, b.width, 0).x <= frame.width - 20, n + name); });
                    compare(part("idHere").truncated, false);
                    if (size[0] > 800) verify(panel.height < 150, name + " " + panel.height);
                    shot("wide-" + size[0] + "-" + lang);
                });
            });
        }

        function test_the_keys_scroll_a_narrow_page() {
            frame.width = 380;
            var hosts = [];
            for (var i = 0; i < 12; i++) hosts.push({ id: "h" + i, name: "PC " + i, status: "Online", os: "linux", addresses: [], favourite: false, lastUsed: 0 });
            home.put({ signedIn: true, server: "https://desk.example", hosts: hosts });
            wait(50);
            var grid = part("homeGrid");
            grid.forceActiveFocus();
            for (var k = 0; k < 11; k++) keyClick(Qt.Key_Down);
            compare(grid.currentIndex, 11);
            var y = part("connect-h11").mapToItem(frame, 0, 0).y;
            verify(y > 0 && y < frame.height, "at " + y);
            shot("narrow-end");
        }

        function test_a_narrow_window() {
            frame.width = 380;
            home.putHere({ enabled: true, online: true });
            home.putId({ recent: two });
            wait(50);
            // The other computer's box comes first, and nothing is cut off.
            verify(part("idField").mapToItem(frame, 0, 0).y < part("idHere").mapToItem(frame, 0, 0).y);
            verify(part("idConnect").mapToItem(frame, 0, 0).x + part("idConnect").width <= 380);
            shot("narrow");
        }
    }
}
