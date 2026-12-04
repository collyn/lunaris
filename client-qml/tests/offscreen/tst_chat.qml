import QtQuick
import QtTest
import "../../qml"

// main.qml itself, off screen, with the stand-ins of stubs/: the chat of the
// computer shown (ChatPanel.qml, the web client's ChatPanel.tsx). The bar's
// Chat button opens it; a line is sent through the bridge and shows when the
// server passes it back; lines that come while it is closed are counted on
// the button; a file goes to the computer first and is named in a line when
// it is there; a file named in a line is saved to this computer's Downloads.
// Pictures to out/ (compare with the web client's panel).
Item {
    id: root
    width: 200
    height: 100

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    TestCase {
        name: "Chat"
        when: windowShown

        property var app: null
        property var bridge: null
        property var bar: null
        property var chat: null

        function init() {
            ViewPrefs.fromJson(JSON.stringify({ barStyle: "simple", barPlace: "top", barPinned: true, fileTransfer: true }));
            I18n.lang = "en";
            var component = Qt.createComponent("../../qml/main.qml");
            compare(component.status, Component.Ready, component.errorString());
            app = component.createObject(null);
            verify(app !== null);
            app.width = 1400;
            app.height = 760;
            bridge = findChild(app, "bridge");
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            bridge.settingsLoaded("1920x1080", 60, "auto", 20000, 256, "maycongty", false, "webrtc", "auto_gpu");
            bar = findChild(app, "simpleBar");
            chat = findChild(app, "chatPanel");
            verify(chat !== null);
            tryCompare(bar, "shown", true);
            wait(400);
        }

        function cleanup() {
            if (app) app.destroy();
            app = null;
        }

        function shot(name) { grabImage(app.contentItem.parent || app.contentItem).save(root.outDir + "/chat-" + name + ".png"); }
        function click(name) {
            var b = findChild(app, name);
            verify(b !== null, name);
            mouseClick(b);
            wait(100);
        }
        function line(id, text, extra) {
            return Object.assign({ id: id, text: text, file: null, from: "", fromHost: false, mine: false, sentAt: 1796382000000 }, extra || {});
        }

        function test_opens_from_the_bar_and_sends_a_line() {
            verify(!chat.visible);
            click("simpleChatButton");
            verify(chat.visible);
            verify(bar.chatOpen);
            shot("empty");
            var input = findChild(app, "chatInput");
            verify(input.activeFocus);
            keyClick(Qt.Key_H); keyClick(Qt.Key_I);
            // Shift+Enter is a new line, Enter sends.
            keyClick(Qt.Key_Return, Qt.ShiftModifier);
            keyClick(Qt.Key_X);
            compare(bridge.chatSent.length, 0);
            keyClick(Qt.Key_Return);
            compare(bridge.chatSent.length, 1);
            compare(bridge.chatSent[0], "hi\nx");
            compare(input.text, "");
            // Nothing to say: nothing is sent.
            keyClick(Qt.Key_Space); keyClick(Qt.Key_Return);
            compare(bridge.chatSent.length, 1);
            // Escape closes it, and the keys go to the stream again.
            keyClick(Qt.Key_Escape);
            verify(!chat.visible);
        }

        function test_lines_show_who_wrote_them() {
            click("simpleChatButton");
            bridge.chatReceive(line("a", "Can you open the report?", { from: "Lan" }));
            bridge.chatReceive(line("b", "Opening it now", { mine: true, from: "huy" }));
            bridge.chatReceive(line("c", "I am here too", { fromHost: true, from: "An" }));
            bridge.chatReceive(line("d", "", { fromHost: true, file: { name: "report-2026.pdf", size: 734003, path: "/home/an/Downloads/Lunaris/report-2026.pdf" } }));
            tryCompare(chat, "lines", bridge.chatLines);
            compare(chat.writer(chat.lines[0]), "Lan");
            compare(chat.writer(chat.lines[1]), "You");
            compare(chat.writer(chat.lines[2]), "An (at the computer)");
            compare(chat.writer(chat.lines[3]), "maycongty");
            compare(chat.unread, 0);
            wait(200);
            shot("lines");
            I18n.lang = "vi";
            wait(200);
            shot("lines-vi");
            I18n.lang = "en";
        }

        function test_lines_while_closed_are_counted() {
            wait(300);
            bridge.chatReceive(line("a", "hello", { from: "Lan" }));
            bridge.chatReceive(line("b", "mine", { mine: true }));
            tryCompare(chat, "unread", 1);
            compare(bar.chatUnread, 1);
            shot("unread");
            click("simpleChatButton");
            compare(chat.unread, 0);
        }

        function test_not_connected_is_said() {
            click("simpleChatButton");
            bridge.chatConnected = false;
            keyClick(Qt.Key_A); keyClick(Qt.Key_Return);
            compare(chat.notice, "Not connected: the message was not sent.");
            compare(findChild(app, "chatInput").text, "a");
        }

        function test_a_file_is_named_once_it_is_on_the_computer() {
            click("simpleChatButton");
            // File transfer off: nothing goes.
            ViewPrefs.fileTransfer = false;
            chat.sendFiles(["file:///home/me/notes.txt"]);
            compare(bridge.filesUploads.length, 0);
            verify(chat.notice !== "");
            ViewPrefs.fileTransfer = true;

            bridge.filesOpen = true;
            // A job of the file manager, from before: not the chat's.
            bridge.filesSetJobs([{ id: "old", up: true, name: "notes.txt", remote: "/r/old/notes.txt", size: 3, done: 3, state: "done" }]);
            chat.sendFiles(["file:///home/me/my%20notes/notes.txt"]);
            compare(bridge.filesUploads.length, 1);
            compare(bridge.filesUploads[0], "file:///home/me/my%20notes/notes.txt");
            bridge.filesSetJobs([{ id: "j1", up: true, name: "notes.txt", remote: "/home/an/Downloads/Lunaris/notes.txt", size: 100, done: 40, state: "running" },
                                 { id: "old", up: true, name: "notes.txt", remote: "/r/old/notes.txt", size: 3, done: 3, state: "done" }]);
            tryCompare(chat, "jobs", bridge.filesJobs.slice(0, 1));
            compare(bridge.chatFilesSent.length, 0);
            wait(200);
            shot("sending");
            bridge.filesSetJobs([{ id: "j1", up: true, name: "notes.txt", remote: "/home/an/Downloads/Lunaris/notes.txt", size: 100, done: 100, state: "done" },
                                 { id: "old", up: true, name: "notes.txt", remote: "/r/old/notes.txt", size: 3, done: 3, state: "done" }]);
            tryCompare(bridge, "chatFilesSent", [{ name: "notes.txt", size: 100, path: "/home/an/Downloads/Lunaris/notes.txt" }]);
            compare(chat.jobs.length, 0);
            // Named once, however often the state is read again.
            bridge.filesSetJobs(bridge.filesJobs);
            wait(600);
            compare(bridge.chatFilesSent.length, 1);
        }

        function test_a_failed_file_stays_until_hidden() {
            click("simpleChatButton");
            bridge.filesOpen = true;
            chat.sendFiles(["/home/me/big.iso"]);
            bridge.filesSetJobs([{ id: "j2", up: true, name: "big.iso", remote: "", size: 100, done: 10, state: "failed", message: "No space left" }]);
            tryCompare(chat, "jobs", bridge.filesJobs);
            compare(bridge.chatFilesSent.length, 0);
            wait(200);
            shot("failed");
            chat.hideJob("j2");
            compare(chat.jobs.length, 0);
        }

        function test_save_fetches_into_downloads() {
            click("simpleChatButton");
            bridge.filesOpen = true;
            chat.save({ name: "report.pdf", size: 10, path: "C:\\Users\\An\\Downloads\\Lunaris\\report.pdf" });
            compare(bridge.filesDownloads.length, 1);
            compare(bridge.filesDownloads[0].names, "report.pdf");
            compare(bridge.filesDownloads[0].remoteDir, "C:\\Users\\An\\Downloads\\Lunaris");
            compare(bridge.filesDownloads[0].localDir, "/home/me/Downloads");
            bridge.filesSetJobs([{ id: "d1", up: false, name: "report.pdf", remote: "", size: 10, done: 10, state: "done" }]);
            tryCompare(chat, "notice", "Saved to /home/me/Downloads");
            compare(bridge.chatFilesSent.length, 0);
            // A file at the root of a disk or of the file system.
            compare(chat.dirName("/a.txt"), "/");
            compare(chat.dirName("C:\\a.txt"), "C:\\");
        }

        function test_the_advanced_bar_has_the_button_too() {
            bar.advancedRequested();
            wait(400);
            click("chatButton");
            verify(chat.visible);
        }
    }
}
