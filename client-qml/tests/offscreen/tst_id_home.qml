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
    width: 1000
    height: 660

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    Component { id: bridgeComponent; HomeBridge {} }
    Component { id: viewComponent; IdHome {} }
    Item { id: frame; width: 960; height: 620 }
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
            compare(part("idPassword").text, "k7m4 x9qp 2rdz");
            compare(part("idOnline").text, "Connecting to Lunadesk…");
            home.putHere({ online: true });
            compare(part("idOnline").text, "Ready for connections");
            verify(!part("idAccountsOnly").visible);
            home.putId({ recent: two });
            shot("on");
            I18n.lang = "vi";
            shot("on-vi");
            I18n.lang = "en";
            mouseClick(part("idShare"));
            compare(home.calls[1], ["idShare", false]);
        }

        function test_the_password_can_be_hidden_and_changed_and_copied() {
            home.putHere({ enabled: true, online: true });
            mouseClick(part("idEye"));
            compare(part("idPassword").text, "•••• •••• ••••");
            mouseClick(part("idNewPassword"));
            compare(home.calls, [["idNewPassword"]]);
            mouseClick(part("idCopyBoth"));
            compare(part("idOnline").text, "ID and password copied");
            compare(view.invitation(), "My Lunaris ID: 482 913 067 251\nPassword: k7m4 x9qp 2rdz");
        }

        function test_a_computer_for_accounts_only_says_so() {
            home.putHere({ enabled: true, online: true, guests: false, accounts: 1 });
            verify(part("idAccountsOnly").visible);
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
            mouseClick(part("idAgain-730158492616"));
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
            mouseClick(part("idAgain-111222333444"));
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
