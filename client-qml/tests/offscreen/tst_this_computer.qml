import QtQuick
import QtTest
import com.lunaris.client
import "../../qml"

// ThisComputer.qml off screen with the stand-in HomeBridge of stubs/: who is
// connected, who may connect by ID, the server and the agent. Pictures to
// out/.
Item {
    id: root
    width: 900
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
