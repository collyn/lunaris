import QtQuick
import QtTest
import "../../qml"

// main.qml itself, off screen, with the stand-ins of stubs/: computers
// opened as tabs of the window. Each has a session of its own; one behind
// is not in front (no keys, no sound); closing one shows its neighbour,
// one that failed the home. Pictures to out/.
Item {
    id: root
    width: 200
    height: 100

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    TestCase {
        name: "Tabs"
        when: windowShown

        property var app: null
        property var home: null
        property var tabs: null

        function init() {
            I18n.lang = "en";
            var component = Qt.createComponent("../../qml/main.qml");
            compare(component.status, Component.Ready, component.errorString());
            app = component.createObject(null);
            app.width = 1100;
            app.height = 720;
            home = findChild(app, "home");
            tabs = findChild(app, "tabs");
            wait(100);
        }
        function cleanup() {
            if (app) app.destroy();
            app = null;
            I18n.lang = "en";
        }
        function shot(what) { wait(250); grabImage(app.contentItem).save(root.outDir + "/tabs-" + what + ".png"); }
        // As the app asks once a computer is to be opened.
        function ask(session, name) {
            home.tabsAsked = JSON.stringify([{ session: session, name: name }]);
            tryCompare(home, "tabsAsked", "");
        }
        function openTwo() {
            ask(1, "Office PC");
            ask(2, "Build server");
            compare(tabs.count, 2);
        }
        // The strip makes its tabs with the next polish.
        function tab(name) {
            var row = findChild(app, "tabRow");
            tryVerify(function () { return findChild(row.contentItem, name) !== null; }, 2000, name);
            wait(150);
            return findChild(row.contentItem, name);
        }
        function click(name) { var item = /^tab(-|Close)/.test(name) ? tab(name) : findChild(app, name); verify(item !== null, name); mouseClick(item); }

        function test_no_strip_without_a_tab() {
            compare(tabs.stripHeight, 0);
            verify(!findChild(app, "tabStrip").visible);
        }

        function test_each_computer_has_its_session() {
            openTwo();
            var one = tabs.views[1], two = tabs.views[2];
            compare([one.bridge.session, two.bridge.session], [1, 2]);
            compare([one.bridge.started, two.bridge.started, app.session.bridge.started], [1, 1, 0]);
            verify(one.isStreamMode && two.isStreamMode && !app.session.isStreamMode);
            // The last one opened is shown, and alone in front.
            compare([one.front, two.front, app.session.front], [false, true, false]);
            verify(!one.visible && two.visible);
            verify(!findChild(app, "homeView").visible);
            compare(home.active, false);
            compare(app.title, "Build server");
            verify(two.streamViewFocused);
            shot("two");

            click("tab-1");
            compare([one.front, two.front], [true, false]);
            verify(one.bridge.cameToFront > 0);
            verify(one.streamViewFocused && !two.streamViewFocused);
            compare(app.title, "Office PC");
            // The one behind goes on.
            compare(two.bridge.stopped, tabs.views[1].bridge.stopped);
        }

        function test_the_pointer_is_let_go_when_its_tab_goes_behind() {
            openTwo();
            tabs.views[2].isPointerLocked = true;
            tabs.show(1);
            verify(!tabs.views[2].isPointerLocked);
        }

        function test_the_home_and_back() {
            openTwo();
            click("tabHome");
            verify(findChild(app, "homeView").visible);
            compare(home.active, true);
            verify(!tabs.views[2].visible && app.session.front);
            compare(app.title, "Lunaris");
            shot("home");
            // Asked for from the list: brought forward, not started again.
            ask(1, "");
            compare(tabs.currentView, tabs.views[1]);
            compare(tabs.count, 2);
            compare(tabs.views[1].bridge.started, 1);
        }

        function test_closing_shows_the_neighbour_then_the_home() {
            openTwo();
            var stopped = tabs.views[2].bridge.stopped;
            click("tabClose-2");
            compare(tabs.count, 1);
            verify(tabs.views[2].bridge.stopped > stopped);
            compare(tabs.currentView, tabs.views[1]);
            compare(home.calls[home.calls.length - 1], ["tabEnded", 2, ""]);
            // One behind closed: what is shown stays.
            ask(2, "Mac");
            compare(tabs.views[2].title, "Mac");
            compare(tabs.views[2].bridge.started, 2);
            click("tabClose-1");
            compare(tabs.currentView, tabs.views[2]);
            click("tabClose-2");
            compare(tabs.count, 0);
            compare(tabs.stripHeight, 0);
            verify(findChild(app, "homeView").visible);
        }

        function test_one_that_fails_shows_the_home() {
            openTwo();
            tabs.views[2].bridge.streamFailed("The connection to the remote computer was lost.");
            compare(tabs.count, 1);
            compare(tabs.currentView, null);
            compare(home.calls[home.calls.length - 1], ["tabEnded", 2, "The connection to the remote computer was lost."]);
            // The other goes on.
            verify(tabs.views[1].isStreamMode);
        }

        function test_tabs_change_places() {
            openTwo();
            var one = tab("tab-1");
            mousePress(one, 30, 15);
            for (var x = 30; x <= 260; x += 10) mouseMove(one, x, 15);
            mouseRelease(one, 260, 15);
            compare(tabs.viewAt(0), tabs.views[2]);
            compare(tabs.viewAt(1), tabs.views[1]);
        }

        function test_full_screen_has_no_strip() {
            openTwo();
            app.visibility = Window.FullScreen;
            tryCompare(tabs, "stripHeight", 0);
            app.visibility = Window.Windowed;
            tryVerify(function () { return tabs.stripHeight > 0; });
        }

        function test_closing_the_window_asks_first() {
            openTwo();
            var quits = 0;
            app.quitApp = function () { quits++; };
            app.close();
            var dialog = findChild(app, "closeTabsDialog");
            tryVerify(function () { return dialog.opened; });
            verify(app.visible);
            click("closeTabsYes");
            compare(quits, 1);
        }

        function test_the_setting() {
            compare(home.tabs, false);
            app.useAppSettings({ openIn: "tab" });
            compare(home.tabs, true);
            app.useAppSettings({});
            compare(home.tabs, false);
        }

        // How the computers are listed is kept, beside the other settings.
        function test_the_look_of_the_list_is_kept() {
            app.useAppSettings({ openIn: "tab", computers: "list" });
            var list = findChild(app, "homeView");
            compare(list.look, "list");
            list.look = "grid"; list.type = "vnc"; list.order = "status"; list.looked();
            compare([app.appSettings.openIn, app.appSettings.computers, app.appSettings.computerType, app.appSettings.computerOrder], ["tab", "grid", "vnc", "status"]);
        }

        function test_many_in_a_narrow_window() {
            app.width = 520;
            for (var i = 1; i <= 7; i++) ask(i, "Computer number " + i);
            var last = tab("tab-7");
            verify(last.mapToItem(app.contentItem, last.width, 0).x <= 520);
            shot("many");
        }
    }
}
