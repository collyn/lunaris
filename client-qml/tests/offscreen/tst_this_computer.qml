import QtQuick
import QtTest
import com.lunaris.client
import "../../qml"

// ThisComputer.qml off screen with the stand-in HomeBridge of stubs/: who is
// connected, who may connect by ID, the server and the agent. Pictures to
// out/.
Item {
    id: root
    width: 1070
    height: 1180

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    Component { id: bridgeComponent; HomeBridge {} }
    Component { id: pageComponent; ThisComputer {} }
    Item { id: frame; width: 888; height: 1180 }

    TestCase {
        name: "ThisComputer"
        when: windowShown

        property var home: null
        property var page: null
        property var links: []

        function test_files_by_id_and_all_control_off() {
            verify(!findChild(page, "hereFiles").visible, "an agent without");
            home.putHere({ files: true });
            tryVerify(function () { return part("hereFiles").visible && part("hereFiles").checked; });
            wait(50);
            mouseClick(part("hereFiles"));
            compare(home.calls.pop(), ["machineId", "files-off", ""]);
            verify(!part("hereAskNew").visible, "an agent that always asks");
            home.putHere({ files: true, askNew: true });
            tryVerify(function () { return part("hereAskNew").visible && part("hereAskNew").checked; });
            wait(50);
            mouseClick(part("hereAskNew"));
            compare(home.calls.pop(), ["machineId", "ask-new-off", ""]);
            shot("ask-new");
            verify(!part("hereAllOff").visible);
            home.putHere({ allOff: true, enabled: false });
            tryVerify(function () { return part("hereAllOff").visible; });
            verify(!part("hereShare").enabled);
            wait(50);
            shot("all-off");
            mouseClick(part("hereAllOn"));
            compare(home.calls.pop(), ["machineId", "remote-on", ""]);
        }

        // macOS: what it does not allow yet is on top, each with its button;
        // gone once both are given, never there on the other systems.
        function test_whatMacosDoesNotAllowYet() {
            var card = findChild(page, "herePermissions");
            verify(!card.visible);
            var opened = [];
            page.openSettings = function (which) { opened.push(which); };
            home.putMachine({ missing: ["screen_recording", "accessibility"] });
            tryCompare(card, "visible", true);
            mouseClick(findChild(page, "hereAllow-screen_recording"));
            home.putMachine({ missing: ["accessibility"] });
            tryVerify(() => findChild(page, "hereGiven-screen_recording").visible);
            verify(!findChild(page, "hereAllow-screen_recording").visible);
            wait(50);
            grabImage(root).save(root.outDir + "/this-computer-macos.png");
            mouseClick(findChild(page, "hereAllow-accessibility"));
            compare(opened, ["screen_recording", "accessibility"]);
            home.putMachine({ missing: [] });
            tryCompare(card, "visible", false);
        }

        function init() {
            I18n.lang = "en";
            frame.width = 888;
            home = bridgeComponent.createObject(root);
            home.putHere({ agent: "here", enabled: true, online: true, id: "482 913 067 251", guests: false, chosen: false,
                clipboard: true, anyAccount: false, accountList: ["abcdefgh12345678"], blocked: [{ id: "730158492616", shown: "730 158 492 616" }] });
            home.putMachine({ known: true, running: true, connected: true, joined: true, leaving: false, autostart: true, name: "pc",
                server: "https://desk.example:8443/", version: "0.12.2", people: [], busy: "", said: "", bad: false, about: "", link: "",
                codeNeeded: false, update: { latest: "0.12.2", newer: false, how: "self", page: "" }, checking: false });
            page = pageComponent.createObject(frame, { home: home });
            page.anchors.fill = frame;
            links = [];
            page.openLink = function (link) { links.push(link); };
            wait(50);
            home.calls = [];
        }
        function cleanup() {
            page.destroy(); home.destroy();
            I18n.lang = "en";
            wait(0);
        }
        function shot(name) { wait(250); grabImage(root).save(root.outDir + "/this-computer-" + name + ".png"); }
        function part(name) { var p = findChild(page, name); verify(p !== null, name); return p; }
        function press(name) {
            // Dialogs live in the window's overlay.
            var p = findChild(root.Window.window.contentItem, name) || findChild(page, name) || findChild(root.Window.window, name);
            verify(p !== null && p.visible, name);
            p.clicked();
        }

        function test_the_servers_address_at_lunadesk() {
            verify(!part("hereLunadesk").visible, "not linked, or not for this person");
            var luna = { address: "https://noble-orchid-1234.lunadesk.link", name: "noble-orchid-1234", phase: "connected", error: "", twoStep: true,
                qr: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==" };
            home.putMachine({ server: "http://127.0.0.1:8090/", lunadesk: luna });
            verify(part("hereLunadesk").visible);
            compare(part("hereLunadeskAddress").text, "noble-orchid-1234.lunadesk.link");
            compare(part("hereLunadeskState").text, "Connected to Lunadesk");
            tryCompare(part("hereLunadeskQr"), "status", Image.Ready);
            press("hereLunadeskOpen");
            compare(links, [luna.address]);
            press("hereLunadeskCopy");
            compare(part("hereLunadeskCopy").text, "Copied");
            frame.width = 1070;
            shot("lunadesk");
            I18n.lang = "vi"; frame.width = 420;
            shot("lunadesk-vi-narrow");
            I18n.lang = "en"; frame.width = 888;
            home.putMachine({ lunadesk: Object.assign({}, luna, { phase: "reconnecting", twoStep: false }) });
            compare(part("hereLunadeskState").text, "Connecting to Lunadesk…");
            verify(part("hereLunadeskTwoStep").text.indexOf("password alone") > 0);
            home.putMachine({ joined: false, connected: false });
            verify(!part("hereLunadesk").visible);
        }

        function test_two_columns_where_there_is_room() {
            home.putMachine({ ownServer: { installed: true, is: "on", page: "http://127.0.0.1:3000/", answers: true, setup: false } });
            verify(!part("hereColumns").two, "one under the other in a small window");
            var id = part("hereId"), server = part("hereServer");
            verify(server.mapToItem(page, 0, 0).y > id.mapToItem(page, 0, 0).y);
            frame.width = 1070;
            tryVerify(function () { return part("hereColumns").two; });
            wait(50);
            compare(server.mapToItem(page, 0, 0).y, part("herePeople").mapToItem(page, 0, 0).y);
            compare(server.width, id.width);
            verify(server.mapToItem(page, 0, 0).x > id.mapToItem(page, 0, 0).x + id.width);
            verify(part("hereNewPassword").mapToItem(id, part("hereNewPassword").width, 0).x <= id.width, "nothing sticks out");
            shot("two");
            I18n.lang = "vi";
            shot("two-vi");
        }

        function test_who_is_connected() {
            verify(part("hereNobody").visible);
            home.putMachine({ people: [{ id: "x1", name: "alice", since: Date.now() / 1000 - 300, viewerId: "" }, { id: "x2", name: "", since: Date.now() / 1000, viewerId: "111 222 333 444" }] });
            verify(!part("hereNobody").visible);
            shot("people");
            press("hereEnd-x2");
            compare(home.calls, [["machineDisconnect", "x2"]]);
            // An agent from before the app could ask: nothing is claimed.
            home.putMachine({ people: null });
            verify(!part("herePeople").visible);
        }

        function test_an_installed_version_that_does_not_run_yet() {
            verify(!part("hereChangeOver").visible && part("hereCheck").visible);
            home.putMachine({ version: "0.13.0", waiting: "0.13.1", update: { latest: "0.13.1", newer: false, how: "deb", page: "" } });
            verify(part("hereChangeOver").visible && !part("hereCheck").visible);
            shot("change-over");
            press("hereChangeOver");
            compare(home.calls, [["machineRestart"]]);
            // A newer one yet: that first.
            home.putMachine({ update: { latest: "0.13.2", newer: true, how: "deb", page: "" } });
            verify(!part("hereChangeOver").visible && part("hereUpdate").visible);
        }

        function test_the_server_on_this_computer() {
            // Not looked yet: nothing is said about it.
            verify(!part("hereOwnServer").visible);
            home.putMachine({ ownServer: { installed: false, is: "", page: "", answers: false, setup: false } });
            verify(part("hereOwnServer").visible && !part("hereServerSwitch").visible);
            press("hereServerGet");
            compare(links, ["https://lunadesk.net/#install"]);
            // The full package brought one along.
            verify(!part("hereServerMake").visible);
            home.putMachine({ ownServer: { installed: false, canSetUp: true, is: "", page: "", answers: false, setup: false } });
            verify(part("hereServerMake").visible && !part("hereServerGet").visible);
            shot("server-make");
            press("hereServerMake");
            compare(home.calls, [["machineServerSetUp"]]);
            home.putMachine({ busy: "serverSetUp" });
            verify(!part("hereServerMake").enabled);
            compare(part("hereServerState").text, "Setting the server up… Its page opens when it is ready.");
            home.calls = [];
            home.putMachine({ busy: "", ownServer: { installed: true, is: "off", page: "http://localhost:8090/", answers: false, setup: false } });
            verify(!part("hereServerSwitch").checked && !part("hereServerPage").visible && !part("hereServerGet").visible);
            press("hereServerSwitch");
            compare(home.calls, [["machineServer", true]]);
            home.putMachine({ busy: "serverOn" });
            verify(!part("hereServerSwitch").enabled);
            compare(part("hereServerState").text, "Turning the server on…");
            home.putMachine({ busy: "", ownServer: { installed: true, is: "on", page: "http://localhost:8090/", answers: true, setup: true } });
            press("hereServerSetup");
            compare(links[1], "http://localhost:8090/");
            home.putMachine({ ownServer: { installed: true, is: "on", page: "http://localhost:8090/", answers: true, setup: false } });
            shot("server");
            press("hereServerPage");
            compare(links.length, 3);
            // Turning it off asks first.
            home.calls = [];
            press("hereServerSwitch");
            compare(home.calls, []);
            tryCompare(findChild(page, "hereQuestion"), "opened", true);
            findChild(page, "hereQuestion").work();
            compare(home.calls, [["machineServer", false]]);
            findChild(page, "hereQuestion").close();
            home.putMachine({ about: "ownServer", bad: true, said: "This needs an administrator, and the question was not accepted." });
            verify(part("hereOwnServerSaid").visible);
            I18n.lang = "vi";
            var said = [part("hereServerState").text, "Server on this computer", "Turn off the server?", "The server did not start.", "The server did not stop.", "Get the server", "Set up a server here", "Setting the server up… Its page opens when it is ready.", "The server could not be set up."];
            for (var i = 1; i < said.length; i++) verify(I18n.t(said[i]) !== said[i], said[i]);
            verify(said[0].indexOf("On") !== 0);
        }

        function test_who_may_connect_by_id() {
            press("hereGuests");
            press("hereClipboard");
            press("hereClaim");
            press("hereUnblock-730158492616");
            press("hereNewPassword");
            compare(home.calls, [["machineId", "guests-on", ""], ["machineId", "clipboard-off", ""], ["machineId", "claim", ""],
                ["machineId", "unblock", "730158492616"], ["idNewPassword"]]);
            home.calls = [];
            // Removing an account asks first.
            press("hereForget-abcdefgh12345678");
            compare(home.calls, []);
            tryCompare(findChild(page, "hereQuestion"), "opened", true);
            findChild(page, "hereQuestion").work();
            compare(home.calls, [["machineId", "forget", "abcdefgh12345678"]]);
            findChild(page, "hereQuestion").close();
            // The switch shows what the agent says, not what was pressed.
            press("hereShare");
            compare(part("hereShare").checked, true);
            home.putHere({ enabled: false });
            compare(part("hereShare").checked, false);
            verify(!part("hereGuests").visible);
            // The owner link is opened once.
            home.putMachine({ link: "https://lunadesk.net/id/claim#x" });
            home.putMachine({ said: "x", about: "id" });
            compare(links, ["https://lunadesk.net/id/claim#x"]);
        }

        function test_the_server() {
            press("hereWeb");
            compare(links, ["https://desk.example:8443/"]);
            verify(!part("hereServerForm").visible);
            press("hereJoin");
            verify(part("hereServerForm").visible);
            part("hereAddress").text = "nas:8443";
            part("hereUser").text = "admin";
            part("herePassword").text = "secret";
            press("hereJoinGo");
            compare(home.calls, [["machineSignIn", "nas:8443", "admin", "secret", ""]]);
            verify(!part("hereCode").visible);
            home.putMachine({ codeNeeded: true, about: "server", said: "This account has two-step sign-in: enter its code." });
            verify(part("hereCode").visible);
            verify(part("hereServerForm").visible);
            compare(part("herePassword").text, "secret");
        }

        function test_a_wrong_password_keeps_the_form_and_a_join_ends_it() {
            press("hereJoin");
            part("herePassword").text = "secret";
            home.putMachine({ about: "server", said: "the user name or the password is wrong", bad: true });
            verify(part("hereServerForm").visible);
            compare(part("herePassword").text, "secret");
            home.putMachine({ said: "", bad: false });
            home.putMachine({ about: "server", said: "Saved. The agent is connecting to the server…", bad: false });
            verify(!part("hereServerForm").visible);
            compare(part("herePassword").text, "", "a password is not kept");
            verify(part("hereServerSaid").visible);
        }

        function test_an_update_and_a_stopped_agent() {
            home.putMachine({ update: { latest: "0.13.0", newer: true, how: "page", page: "https://lunadesk.net/x" } });
            press("hereUpdate");
            compare(links, ["https://lunadesk.net/x"]);
            home.putMachine({ update: { latest: "0.13.0", newer: true, how: "self", page: "" } });
            press("hereUpdate");
            press("hereAutostart");
            compare(home.calls, [["machineUpdate"], ["machineAutostart", false]]);
            home.putMachine({ running: false, connected: false, joined: false, people: null });
            home.putHere({ agent: "none", enabled: false });
            verify(part("hereNoAgent").visible);
            verify(!part("hereId").visible);
            shot("stopped");
        }

        function test_vietnamese_and_narrow() {
            I18n.lang = "vi";
            shot("vi");
            frame.width = 360;
            shot("vi-narrow");
        }
    }
}
