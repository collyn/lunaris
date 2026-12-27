import QtQuick
import QtTest
import "../../qml"

// main.qml itself, off screen, with the stand-ins of stubs/: what the window
// shows without a stream. Not signed in, connecting by ID, and the sign-in
// once it is asked for; signed in, the account's computers; a computer opened from its card switches to the
// stream as a link does; a stream that ends (or fails) comes back to the
// computers; the file manager opened from a card gives the list back when
// it is closed. Pictures to out/.
Item {
    id: root
    width: 200
    height: 100

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    TestCase {
        name: "HomeWindow"
        when: windowShown

        property var app: null
        property var bridge: null
        property var home: null
        property var homeView: null
        property var signInView: null
        property var idHome: null

        readonly property var two: [
            { id: "a", name: "Office PC", status: "Online", os: "windows", version: "0.11.0", addresses: ["10.0.0.2"],
              favourite: false, lastUsed: 0, canWake: false, needsApproval: false },
            { id: "b", name: "Build server", status: "Online", os: "linux", version: "0.11.0", addresses: ["10.0.0.3"],
              favourite: false, lastUsed: 0, canWake: false, needsApproval: false }
        ]

        function init() {
            I18n.lang = "en";
            var component = Qt.createComponent("../../qml/main.qml");
            compare(component.status, Component.Ready, component.errorString());
            app = component.createObject(null);
            verify(app !== null);
            app.width = 1100;
            app.height = 720;
            bridge = findChild(app, "bridge");
            home = findChild(app, "home");
            homeView = findChild(app, "homeView");
            signInView = findChild(app, "signInView");
            idHome = findChild(app, "idHome");
            verify(bridge !== null && home !== null && homeView !== null && signInView !== null);
            wait(100);
        }

        function cleanup() {
            if (app) app.destroy();
            app = null;
            I18n.lang = "en";
        }

        function shot(what) {
            wait(250);
            grabImage(app.contentItem).save(root.outDir + "/home-window-" + what + ".png");
        }
        function signIn() {
            home.put({ server: "https://desk.example:8443", signedIn: true, username: "alice", role: "user", hosts: two });
            wait(100);
        }
        // The computer's card, by a part of it ("connect-a", "files-b").
        function part(name) {
            var found = findChild(homeView, name);
            verify(found !== null, name);
            return found;
        }

        function test_the_window_starts_with_the_ids() {
            verify(!app.isStreamMode);
            verify(idHome.visible);
            verify(!signInView.visible);
            verify(!homeView.visible);
            compare(home.active, true);
            verify(findChild(idHome, "idField").input.activeFocus);
            shot("ids");
            // To a server's sign-in and back.
            mouseClick(findChild(idHome, "idServer"));
            verify(signInView.visible);
            verify(!idHome.visible);
            mouseClick(findChild(signInView, "signInBack"));
            verify(idHome.visible);
            // Someone signed in goes between their computers and the IDs.
            signIn();
            verify(homeView.visible);
            mouseClick(findChild(homeView, "homeById"));
            verify(idHome.visible);
            compare(findChild(idHome, "idServer").text, "My server's computers");
            mouseClick(findChild(idHome, "idServer"));
            verify(homeView.visible);
        }

        function test_a_computer_opened_by_its_id_has_no_chat_and_no_files() {
            bridge.byId = true;
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            verify(!idHome.visible);
            verify(!findChild(app, "simpleChatButton").visible);
            verify(!findChild(app, "simpleFilesButton").visible);
            verify(!app.filesAllowed);
            // Its end comes back to the IDs, with the reason.
            bridge.streamFailed("That computer did not answer.");
            verify(idHome.visible);
            compare(findChild(idHome, "idNoticeText").text, "That computer did not answer.");
            bridge.byId = false;
            bridge.deeplinkReceived("lunaris://connect");
            verify(!app.byId);
        }

        function test_the_sign_in_of_a_server() {
            app.homeServer = true;
            verify(!app.isStreamMode);
            verify(signInView.visible);
            verify(!homeView.visible);
            compare(app.title, "Lunaris");
            // Room for the sign-in form, whatever the window is dragged to.
            compare(app.minimumWidth, 360);
            compare(app.minimumHeight, 420);
            // The bridge is told that its home is being looked at.
            compare(home.active, true);
            // Typing goes to the form at once.
            verify(findChild(signInView, "signInServer").input.activeFocus);
            shot("sign-in");
        }

        function test_signing_in_shows_the_computers_and_signing_out_the_form_again() {
            signIn();
            verify(homeView.visible);
            verify(!signInView.visible);
            verify(homeView.activeFocus);
            compare(findChild(homeView, "homeServer").text, "desk.example:8443");
            shot("computers");
            mouseClick(findChild(homeView, "homeSignOut"));
            compare(home.calls, [["signOut"]]);
            // The server no longer takes the sign-in: the form, with why.
            home.put({ signedIn: false, hosts: [], error: "You are signed out. Sign in again." });
            wait(100);
            verify(signInView.visible);
            verify(!homeView.visible);
            compare(findChild(signInView, "signInError").text, "You are signed out. Sign in again.");
            shot("signed-out");
        }

        function test_a_card_opens_the_stream_and_its_end_comes_back() {
            signIn();
            mouseClick(part("connect-b"));
            compare(home.calls, [["connectTo", "b"]]);
            // The bridge then starts the session, as a trusted link does.
            home.put({ connecting: "b" });
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            compare(bridge.started, 1);
            verify(!homeView.visible);
            verify(!signInView.visible);
            compare(home.active, false);
            compare(app.minimumWidth, 0);

            // Left with the session bar's "end": the computers again.
            var stopped = bridge.stopped;
            app.title = "Build server";
            app.endSession();
            verify(!app.isStreamMode);
            verify(bridge.stopped > stopped);
            verify(homeView.visible);
            verify(homeView.activeFocus);
            compare(home.active, true);
            compare(app.title, "Lunaris");
            verify(!findChild(homeView, "homeNotice").visible);
        }

        // A window a link started, with nobody signed in, ends with the
        // link's session as it did before the app had a home (the bridge
        // decides: `staysOpen()`).
        function test_a_window_started_by_a_link_quits_when_its_session_ends() {
            var quits = 0;
            app.quitApp = function() { quits++; };
            home.stays = false;
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            var stopped = bridge.stopped;
            app.endSession();
            compare(quits, 1);
            verify(bridge.stopped > stopped);
            verify(app.exitRequested);
            // No sign-in window is put in the stream's place.
            verify(app.isStreamMode);
            verify(!signInView.visible);
            verify(!homeView.visible);
            compare(home.calls, [["dismiss"]]);

            // The same when the stream fails, or the computer goes away.
            bridge.streamFailed("The connection to the remote computer was lost.");
            compare(quits, 2);
            verify(!signInView.visible);
        }

        // The same window once someone signed in keeps its home.
        function test_a_window_that_stays_does_not_quit() {
            var quits = 0;
            app.quitApp = function() { quits++; };
            signIn();
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            // The computer went away mid-stream (bridge.rs says so).
            bridge.streamFailed("The connection to the remote computer was lost.");
            compare(quits, 0);
            verify(!app.isStreamMode);
            verify(homeView.visible);
            var line = findChild(homeView, "homeNoticeText");
            verify(line !== null);
            compare(line.text, "The connection to the remote computer was lost.");
            I18n.lang = "vi";
            compare(line.text, "Mất kết nối tới máy từ xa.");
        }

        function test_a_stream_that_fails_says_why_on_the_list() {
            signIn();
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            bridge.streamFailed("The remote computer refused the connection.");
            verify(!app.isStreamMode);
            verify(homeView.visible);
            wait(50);
            var line = findChild(homeView, "homeNotice");
            verify(line.visible);
            compare(findChild(homeView, "homeNoticeText").text, "The remote computer refused the connection.");
            shot("stream-failed");
            // The next stream takes the sentence away.
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            compare(JSON.parse(home.state()).error, "");

            // The other side closed it, with its reason.
            bridge.sourceStatus("ended", "The computer is shutting down");
            verify(!app.isStreamMode);
            wait(50);
            compare(findChild(homeView, "homeNoticeText").text, "The other computer closed the session: The computer is shutting down");
        }

        function test_a_link_starts_its_stream_from_the_sign_in_and_comes_back_to_it() {
            app.homeServer = true;
            verify(signInView.visible);
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            verify(!signInView.visible);
            app.endSession();
            verify(!app.isStreamMode);
            verify(signInView.visible);
            // A link that could not be used is said on the form.
            bridge.linkFailed("This link could not be used: it may have expired. Open it again from the web page.");
            wait(50);
            compare(findChild(signInView, "signInError").text, "This link could not be used: it may have expired. Open it again from the web page.");
        }

        function test_focus_only_shows_the_window() {
            signIn();
            // A second start of the app without a link: FOCUS.
            bridge.deeplinkReceived("");
            verify(!app.isStreamMode);
            verify(homeView.visible);
            compare(bridge.started, 0);
        }

        function test_files_from_a_card_and_back_to_the_list() {
            signIn();
            var files = findChild(app, "homeFiles");
            verify(files !== null);
            verify(!files.visible);
            bridge.filesOpen = true;
            bridge.filesLocal = { "/home/me": { path: "/home/me", parent: null, entries: [] } };
            bridge.filesSetState({ host: "Office PC", connected: true, status: "", error: "" });
            mouseClick(part("files-a"));
            compare(home.calls, [["openFiles", "a"]]);
            verify(files.visible);
            verify(!app.isStreamMode);
            // The list is not refreshed behind the file manager.
            compare(home.active, false);
            shot("files");
            files.close();
            verify(!files.visible);
            verify(homeView.visible);
            verify(homeView.activeFocus);
            compare(home.active, true);

            // A link that starts a stream meanwhile takes the file manager away.
            mouseClick(part("files-a"));
            verify(files.visible);
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.isStreamMode);
            verify(!files.visible);
        }

        function test_a_computer_whose_files_cannot_be_opened_keeps_the_list() {
            signIn();
            var files = findChild(app, "homeFiles");
            // The bridge found no session for it (the stub's file connection is off).
            bridge.filesOpen = false;
            mouseClick(part("files-a"));
            verify(!files.visible);
            verify(homeView.visible);
        }
    }
}
