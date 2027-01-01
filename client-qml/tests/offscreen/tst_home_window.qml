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
        function go(page) { mouseClick(findChild(findChild(app, "navBar"), "nav-" + page)); }
        function signIn() {
            home.put({ server: "https://desk.example:8443", signedIn: true, username: "alice", role: "user", hosts: two });
            wait(100);
        }
        // The computer's card, by a part of it ("connect-a", "files-b").
        // Brings a card's part into the window, as a person scrolls to it.
        function shown(id) {
            var grid = findChild(homeView, "homeGrid");
            for (var i = 0; i < grid.count; i++) if (grid.model.get(i).hostId === id) grid.positionViewAtIndex(i, GridView.Contain);
            wait(20);
        }
        function pressOn(what, id) { shown(id); mouseClick(part(what + id)); }
        function part(name) {
            var found = findChild(homeView, name);
            verify(found !== null, name);
            return found;
        }

        function test_the_window_starts_with_the_ids() {
            verify(!app.session.isStreamMode);
            verify(idHome.visible);
            verify(!signInView.visible);
            verify(homeView.visible);
            compare(home.active, true);
            verify(findChild(idHome, "idField").input.activeFocus);
            shot("ids");
            // To a server's sign-in and back.
            mouseClick(findChild(homeView, "homeSignIn"));
            verify(signInView.visible);
            verify(!idHome.visible);
            compare(findChild(app, "navBar").page, "connect");
            mouseClick(findChild(signInView, "signInBack"));
            verify(idHome.visible);
            mouseClick(findChild(homeView, "homeSignIn"));
            go("connect");
            verify(idHome.visible);
            // Signed in: the server's computers are on the same page.
            mouseClick(findChild(homeView, "homeSignIn"));
            home.put({ server: "https://desk.example:8443", signedIn: true, username: "alice", role: "user", hosts: two });
            verify(idHome.visible);
            verify(!signInView.visible);
            wait(50);
            verify(part("connect-a").visible);
        }

        function test_the_menu_in_each_size_of_the_window() {
            var bar = findChild(app, "navBar");
            compare(bar.shape, "wide");
            go("here");
            verify(findChild(app, "thisComputer").visible);
            verify(home.seen);
            compare(app.homeSharing, false);
            compare(findChild(bar, "navState").text, "Not shared by ID");
            home.putHere({ agent: "here", enabled: true, online: true, id: "482 913 067 251" });
            compare(findChild(bar, "navState").text, "Ready for connections");
            home.putMachine({ people: [{ id: "x", name: "alice", since: 1, viewerId: "" }] });
            compare(findChild(bar, "navState").text, "1 person connected");
            app.width = 700;
            wait(50);
            compare(bar.shape, "icons");
            shot("menu-icons");
            app.width = 420;
            wait(50);
            compare(bar.shape, "bottom");
            verify(findChild(app, "thisComputer").height <= bar.y);
            shot("menu-bottom");
            go("settings");
            verify(!home.seen);
            verify(findChild(app, "appSettings").visible);
        }

        function test_this_computers_id_is_in_the_menu_where_it_fits() {
            signIn();
            var bar = findChild(app, "navBar"), panel = findChild(bar, "navPanel"), own = findChild(idHome, "idPanel");
            home.putHere({ agent: "here", enabled: true, online: true, id: "482 913 067 251" });
            app.width = 1280;
            wait(80);
            verify(panel.visible && !own.visible);
            verify(!findChild(bar, "navState").visible, "the panel says so");
            compare(findChild(homeView, "homeGrid").columns, 3);
            compare(findChild(panel, "idHere").text, "482 913 067 251");
            verify(findChild(bar, "nav-connect").mapToItem(bar, 0, 0).y > panel.y + panel.height);
            shot("side");
            I18n.lang = "vi"; wait(80);
            verify(!findChild(panel, "idPanelTitle").truncated);
            shot("side-vi"); I18n.lang = "en";
            mouseClick(findChild(panel, "idEye"));
            verify(panel.passwordShown);
            shot("side-password");
            mouseClick(findChild(panel, "idShare"));
            compare(home.calls[home.calls.length - 1], ["idShare", false]);
            // Off, and with someone connected.
            home.putHere({ enabled: false });
            home.putMachine({ people: [{ id: "x", name: "alice", since: 1, viewerId: "" }] });
            wait(50);
            verify(findChild(bar, "navState").visible);
            shot("side-off");
            // From every page.
            go("settings");
            verify(panel.visible);
            go("connect");
            // Little height, or a small menu: on the page again.
            app.height = 500; wait(80);
            verify(!panel.visible && own.visible);
            verify(findChild(bar, "nav-settings").mapToItem(bar, 0, 42).y < findChild(bar, "navState").y);
            shot("side-low");
            app.height = 720; app.width = 800; wait(80);
            verify(!panel.visible && own.visible);
            app.width = 1100;
        }

        function test_nothing_beside_the_first_question() {
            home.putId({ welcome: true });
            verify(!findChild(app, "navBar").visible);
            verify(idHome.visible);
            mouseClick(findChild(idHome, "idWelcomeServer"));
            verify(home.calls.some(function (c) { return c[0] === "idWelcomed" && c[1] === false; }));
            home.putId({ welcome: false });
            verify(signInView.visible);
        }

        function test_settings_are_used_at_once_and_kept() {
            bridge.stores = { app_settings: JSON.stringify({ res: "1280x720", look: "dark" }) };
            app.useAppSettings(JSON.parse(bridge.stores.app_settings));
            verify(Theme.dark);
            go("settings");
            shot("settings");
            findChild(app, "setLanguage").picked("vi");
            compare(I18n.lang, "vi");
            tryCompare(findChild(app, "setLanguage"), "displayText", "Tiếng Việt");
            compare(findChild(app, "setCodec").displayText, "H.264", "another language chooses nothing else");
            compare(findChild(findChild(app, "navBar"), "nav-here").text, "Máy này");
            findChild(app, "setBitrate").picked(20000);
            findChild(app, "setResolution").picked("2560x1440");
            var kept = JSON.parse(bridge.stores.app_settings);
            compare(kept.picture, { bitrate: 20000, width: 2560, height: 1440 });
            compare(kept.res, "1280x720", "what other versions kept");
            compare(kept.language, "vi");
            shot("settings-vi");
            findChild(app, "setTheme").picked("light");
            verify(!Theme.dark);
            findChild(app, "setTheme").picked("system");
        }

        function test_the_language_of_the_computer() {
            compare(I18n.languageFor("system", ["vi-VN", "en-US"]), "vi");
            compare(I18n.languageFor("system", ["fr-FR", "vi", "en"]), "vi");
            compare(I18n.languageFor("system", ["fr"]), "en");
            compare(I18n.languageFor("en", ["vi"]), "en");
            compare(I18n.languageFor(undefined, undefined), "en");
        }

        function test_the_tray_opens_the_page_of_this_computer() {
            home.page = "here";
            bridge.deeplinkReceived("");
            verify(findChild(app, "thisComputer").visible);
            verify(!app.session.isStreamMode);
            go("connect");
            bridge.deeplinkReceived("");
            verify(idHome.visible);
        }

        function test_a_computer_opened_by_its_id_has_the_chat_and_files_it_offers() {
            bridge.byId = true;
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            verify(!idHome.visible);
            verify(!findChild(app, "simpleChatButton").visible);
            verify(!findChild(app, "simpleFilesButton").visible);
            verify(!app.session.filesAllowed);
            // An older one stays so; this one says what it takes.
            bridge.offers = 2;
            tryVerify(function () { return findChild(app, "simpleChatButton").visible; });
            verify(!findChild(app, "simpleFilesButton").visible);
            bridge.offers = 3;
            tryVerify(function () { return findChild(app, "simpleFilesButton").visible && app.session.filesAllowed; });
            ViewPrefs.fileTransfer = false;
            verify(!app.session.filesAllowed, "turned off here");
            ViewPrefs.fileTransfer = true;
            // Its end comes back to the IDs, with the reason.
            bridge.streamFailed("That computer did not answer.");
            verify(idHome.visible);
            compare(findChild(idHome, "idNoticeText").text, "That computer did not answer.");
            bridge.byId = false;
            bridge.deeplinkReceived("lunaris://connect");
            verify(!app.session.byId);
        }

        // RustDesk, Sunshine, RDP, VNC: nobody of Lunaris to chat with, and
        // files only where the connector carries them.
        function test_another_computer_through_the_host_has_no_chat() {
            bridge.source = 1;
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            verify(!findChild(app, "simpleChatButton").visible);
            verify(!findChild(app, "simpleFilesButton").visible);
            bridge.streamFailed("");
            bridge.source = 2;
            bridge.deeplinkReceived("lunaris://connect");
            verify(!findChild(app, "simpleChatButton").visible);
            verify(findChild(app, "simpleFilesButton").visible);
            bridge.streamFailed("");
            bridge.source = 0;
            bridge.deeplinkReceived("lunaris://connect");
            verify(findChild(app, "simpleChatButton").visible && findChild(app, "simpleFilesButton").visible);
        }

        function test_the_sign_in_of_a_server() {
            app.showPage("sign-in");
            verify(!app.session.isStreamMode);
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
            compare(findChild(homeView, "homeServer").text, "desk.example:8443");
            shot("computers");
            app.width = 1266; app.height = 648;
            home.putHere({ enabled: true, online: true });
            home.putId({ recent: [{ id: "730158492616", shown: "730 158 492 616", name: "", lastUsed: 1, remembered: false }] });
            shot("one-page");
            // Little room above the computers: the box for an ID is one line.
            var box = findChild(app.contentItem, "idField"), title = findChild(app.contentItem, "idTitle");
            verify(title.visible && Math.abs(title.mapToItem(null, 0, title.height / 2).y - box.mapToItem(null, 0, box.height / 2).y) < 2);
            verify(homeView.mapToItem(null, 0, 0).y - box.mapToItem(null, 0, 0).y < 60);
            app.width = 1100; app.height = 720;
            mouseClick(findChild(homeView, "homeSignOut"));
            compare(home.calls, [["signOut"]]);
            // The server no longer takes the sign-in: the form, with why.
            home.put({ signedIn: false, hosts: [], error: "You are signed out. Sign in again." });
            wait(100);
            verify(homeView.visible);
            verify(findChild(homeView, "homeSignIn").visible);
            compare(findChild(idHome, "idNoticeText").text, "You are signed out. Sign in again.");
            shot("signed-out");
        }

        function test_a_card_opens_the_stream_and_its_end_comes_back() {
            signIn();
            pressOn("connect-", "b");
            compare(home.calls, [["connectTo", "b"]]);
            // The bridge then starts the session, as a trusted link does.
            home.put({ connecting: "b" });
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            compare(bridge.started, 1);
            verify(!homeView.visible);
            verify(!signInView.visible);
            compare(home.active, false);
            compare(app.minimumWidth, 0);

            // Left with the session bar's "end": the computers again.
            var stopped = bridge.stopped;
            app.session.title = "Build server";
            app.session.endSession();
            verify(!app.session.isStreamMode);
            verify(bridge.stopped > stopped);
            verify(homeView.visible);
            compare(home.active, true);
            compare(app.title, "Lunaris");
            verify(!findChild(idHome, "idNotice").visible);
        }

        // A window a link started, with nobody signed in, ends with the
        // link's session as it did before the app had a home (the bridge
        // decides: `staysOpen()`).
        function test_a_window_started_by_a_link_quits_when_its_session_ends() {
            var quits = 0;
            app.quitApp = function() { quits++; };
            home.stays = false;
            // Named by its computer (several windows can be open).
            home.shownName = "mac";
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            compare(app.title, "mac");
            var stopped = bridge.stopped;
            app.session.endSession();
            compare(quits, 1);
            verify(bridge.stopped > stopped);
            verify(app.exitRequested);
            // No sign-in window is put in the stream's place.
            verify(app.session.isStreamMode);
            verify(!signInView.visible);
            verify(!homeView.visible);
            compare(home.calls, [["dismiss"], ["sessionEnded", ""]]);

            // The same when the stream fails, or the computer goes away.
            bridge.streamFailed("The connection to the remote computer was lost.");
            compare(quits, 2);
            // The home, another window, says why.
            compare(home.calls[home.calls.length - 1], ["sessionEnded", "The connection to the remote computer was lost."]);
            verify(!signInView.visible);
        }

        // The same window once someone signed in keeps its home.
        function test_a_window_that_stays_does_not_quit() {
            var quits = 0;
            app.quitApp = function() { quits++; };
            signIn();
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            // The computer went away mid-stream (bridge.rs says so).
            bridge.streamFailed("The connection to the remote computer was lost.");
            compare(quits, 0);
            verify(!app.session.isStreamMode);
            verify(homeView.visible);
            var line = findChild(idHome, "idNoticeText");
            verify(line !== null);
            compare(line.text, "The connection to the remote computer was lost.");
            I18n.lang = "vi";
            compare(line.text, "Mất kết nối tới máy từ xa.");
        }

        function test_a_stream_that_fails_says_why_on_the_list() {
            signIn();
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            bridge.streamFailed("The remote computer refused the connection.");
            verify(!app.session.isStreamMode);
            verify(homeView.visible);
            wait(50);
            var line = findChild(idHome, "idNotice");
            verify(line.visible);
            compare(findChild(idHome, "idNoticeText").text, "The remote computer refused the connection.");
            shot("stream-failed");
            // The next stream takes the sentence away.
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            compare(JSON.parse(home.state()).error, "");

            // The other side closed it, with its reason.
            bridge.sourceStatus("ended", "The computer is shutting down");
            verify(!app.session.isStreamMode);
            wait(50);
            compare(findChild(idHome, "idNoticeText").text, "The other computer closed the session: The computer is shutting down");
        }

        function test_a_link_starts_its_stream_from_the_sign_in_and_comes_back_to_it() {
            app.showPage("sign-in");
            verify(signInView.visible);
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            verify(!signInView.visible);
            app.session.endSession();
            verify(!app.session.isStreamMode);
            verify(signInView.visible);
            // A link that could not be used is said on the form.
            bridge.linkFailed("This link could not be used: it may have expired. Open it again from the web page.");
            wait(50);
            compare(findChild(signInView, "signInError").text, "This link could not be used: it may have expired. Open it again from the web page.");
        }

        function test_the_end_of_another_windows_session_is_said_with_its_name() {
            signIn();
            bridge.linkFailed("mac\u001fThe connection to the remote computer was lost.");
            wait(50);
            compare(home.calls[home.calls.length - 1], ["showError", "mac: The connection to the remote computer was lost."]);
        }

        function test_focus_only_shows_the_window() {
            signIn();
            // A second start of the app without a link: FOCUS.
            bridge.deeplinkReceived("");
            verify(!app.session.isStreamMode);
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
            pressOn("files-", "a");
            compare(home.calls, [["openFiles", "a"]]);
            verify(files.visible);
            verify(!app.session.isStreamMode);
            // The list is not refreshed behind the file manager.
            compare(home.active, false);
            shot("files");
            files.close();
            verify(!files.visible);
            verify(homeView.visible);
            compare(home.active, true);

            // A link that starts a stream meanwhile takes the file manager away.
            pressOn("files-", "a");
            verify(files.visible);
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            verify(!files.visible);
        }

        function test_a_computer_whose_files_cannot_be_opened_keeps_the_list() {
            signIn();
            var files = findChild(app, "homeFiles");
            // The bridge found no session for it (the stub's file connection is off).
            bridge.filesOpen = false;
            pressOn("files-", "a");
            verify(!files.visible);
            verify(homeView.visible);
        }
    }
}
