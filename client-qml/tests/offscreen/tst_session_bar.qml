import QtQuick
import QtTest
import "../../qml"

// main.qml itself, off screen, with the stand-ins of stubs/: the session bar
// (SimpleSessionBar.qml) at the top, down an edge and as a round button; its
// menus (Special keys, Mouse, Picture, More) and the choices of a setting;
// what its buttons do; what is kept (store "view_prefs"). Pictures to out/.
Item {
    id: root
    width: 200
    height: 100

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    TestCase {
        name: "SessionBar"
        when: windowShown

        property var app: null
        property var bridge: null
        property var bar: null

        function init() {
            ViewPrefs.fromJson(JSON.stringify({ barStyle: "simple", barPlace: "top", barSpotX: 0, barSpotY: 0, barPinned: true,
                                                vsync: false, audioEnabled: true }));
            I18n.lang = "en";
            var component = Qt.createComponent("../../qml/main.qml");
            compare(component.status, Component.Ready, component.errorString());
            app = component.createObject(null);
            verify(app !== null);
            app.width = 1400;
            app.height = 760;
            bridge = findChild(app, "bridge");
            bridge.deeplinkReceived("lunaris://connect");
            verify(app.session.isStreamMode);
            bridge.settingsLoaded("1920x1080", 60, "auto", 20000, 256, "maycongty", false, "webrtc", "auto_gpu");
            app.session.pingMs = 4;
            bar = findChild(app, "simpleBar");
            verify(bar !== null);
            tryCompare(bar, "shown", true);
            wait(400);
        }

        function cleanup() {
            if (app) app.destroy();
            app = null;
        }

        function saved() { return JSON.parse(bridge.stores.view_prefs); }
        function shot(name) { grabImage(app.contentItem.parent || app.contentItem).save(root.outDir + "/session-bar-" + name + ".png"); }
        // A choice of the setting whose list is open. (The lines of a list
        // are made by a Repeater inside a Flickable: found from the list.)
        function choice(value) {
            var c = findChild(findChild(app, "choiceBack").parent, "choice-" + value);
            verify(c !== null, "choice " + value);
            return c;
        }
        function pressChoice(value) {
            mouseClick(choice(value));
            wait(250);
        }
        function press(name) {
            var b = findChild(app, name);
            verify(b !== null, name);
            mouseClick(b);
            wait(250);
        }

        // The click meant for the bar that has just gone brings it back.
        function test_a_click_where_the_bar_just_was_is_the_bar_s() {
            ViewPrefs.barPinned = false;
            var place = findChild(app, "barJustHidden");
            tryVerify(function () { return !bar.shown; }, 9000);
            verify(place.visible);
            mouseClick(place);
            tryCompare(bar, "shown", true);
            verify(!place.visible);
        }

        // The area that closes a menu covers the whole picture: it is in
        // the scene only while a menu is open, or the pointer over the
        // stream would be its arrow and not the host's.
        function test_click_away_area_only_with_a_menu() {
            var area = findChild(bar, "barClickAway");
            verify(area !== null);
            verify(!area.visible);
            press("simpleMoreButton");
            compare(bar.menu, "more");
            verify(area.visible);
            bar.closeMenus();
            compare(bar.menu, "");
            verify(!area.visible);
        }

        function test_top_and_its_menus() {
            verify(bar.visible);
            compare(bar.quality, "auto");
            shot("top");
            press("simpleMoreButton");
            compare(bar.menu, "more");
            shot("top-more");
            press("simplePictureButton");
            compare(bar.menu, "picture");
            shot("top-picture");
            press("simpleMouseButton");
            compare(bar.menu, "mouse");
            shot("top-mouse");
            press("simpleKeysButton");
            shot("top-keys");
            // A click elsewhere closes the menu.
            mouseClick(app.contentItem, 100, 600);
            compare(bar.menu, "");
        }

        function test_vietnamese() {
            I18n.lang = "vi";
            wait(100);
            press("simpleMoreButton");
            shot("top-more-vi");
            I18n.lang = "en";
        }

        function test_narrow_window_drops_the_labels() {
            app.width = 900;
            wait(300);
            verify(bar.compact);
            shot("top-narrow");
        }

        function test_places() {
            bar.placePicked("left");
            compare(saved().barPlace, "left");
            wait(400);
            press("simpleMoreButton");
            shot("left-more");
            bar.placePicked("right");
            wait(400);
            press("simplePictureButton");
            shot("right-picture");
            bar.placePicked("float");
            compare(saved().barPlace, "float");
            wait(400);
            shot("float");
            press("simpleFab");
            verify(bar.panelOpen);
            shot("float-open");
            press("simpleMoreButton");
            shot("float-more");
            press("simplePictureButton");
            press("setting-fps");
            shot("float-picture-fps");
        }

        // Every stream setting is a line of a menu; a click lists its
        // choices in place, and the choice taken goes to the stream.
        function test_picture_settings() {
            var last = function () { return bridge.configs[bridge.configs.length - 1]; };
            press("simplePictureButton");
            compare(findChild(app, "setting-resolution").value, "1080p (FHD)");
            compare(findChild(app, "setting-fps").value, "60 FPS");
            compare(findChild(app, "setting-bitrate").value, "20 Mbps");
            compare(findChild(app, "setting-quality").value, "Automatic");
            press("setting-resolution");
            compare(bar.sub, "resolution");
            verify(choice("1920x1080").checked);
            shot("top-picture-resolution");
            pressChoice("1280x720");
            compare(last().res, "1280x720");
            compare(app.session.streamWidth, 1280);
            compare(bar.sub, "");
            compare(bar.menu, "picture", "the menu stays open for the next setting");
            compare(findChild(app, "setting-resolution").value, "720p (HD)");
            compare(bar.quality, "custom");
            compare(findChild(app, "setting-quality").value, "Custom");
            press("setting-fps");
            pressChoice("120");
            compare(last().fps, 120);
            press("setting-bitrate");
            pressChoice("50000");
            compare(last().bitrate, 50000);
            press("setting-codec");
            pressChoice("h264");
            compare(last().codec, "h264");
            press("setting-chroma");
            pressChoice("444");
            compare(last().codec, "h264_444");
            press("setting-renderBackend");
            pressChoice("software");
            compare(last().renderBackend, "software");
            compare(last().disableCuda, true);
            compare(app.session.renderBackend, "software");
            // Back without choosing changes nothing.
            var sent = bridge.configs.length;
            press("setting-codec");
            press("choiceBack");
            compare(bar.sub, "");
            press("setting-codec");
            pressChoice("h264");
            compare(bridge.configs.length, sent, "the choice already taken is not sent again");
            // A quality from the same menu.
            press("setting-quality");
            shot("top-picture-quality");
            pressChoice("smooth");
            compare(bar.quality, "smooth");
            wait(200);
            shot("top-picture-after");
        }

        // More › Sessions: who watches the computer; asked for when opened
        // and every 3 s while open; an administrator ends another's with End
        // pressed twice, never their own; others only see the list.
        function test_sessions() {
            var now = Date.now();
            var list = { viewers: [
                { id: "c1", name: "ann", client: "web", ip: "10.0.0.1", started_ms: now - 5 * 60000, you: false },
                { id: "c2", name: "bob", client: "app", ip: "10.0.0.2", started_ms: now, you: true } ], can_end: true };
            press("simpleMoreButton");
            press("sessionsLine");
            compare(bar.sub, "sessions");
            compare(bridge.viewersAsked, 1);
            bridge.viewersUpdated(JSON.stringify(list));
            wait(100);
            // (Lines made by a Repeater are found from their list.)
            var row = function (name) { var r = findChild(findChild(app, "sessionsBack").parent, name); verify(r !== null, name); return r; };
            var ann = row("session-c1");
            verify(ann !== null);
            verify(row("endSession-c1").visible);
            verify(!row("endSession-c2").visible, "not one's own");
            shot("top-more-sessions");
            mouseClick(row("endSession-c1"));
            compare(bridge.viewersEnded.length, 0, "the first press asks");
            mouseClick(row("endSession-c1"));
            compare(bridge.viewersEnded, ["c1"]);
            tryCompare(bridge, "viewersAsked", 2, 4000, "asked again while open");
            // Not an administrator: no End.
            list.can_end = false;
            bridge.viewersUpdated(JSON.stringify(list));
            wait(100);
            verify(!row("endSession-c1").visible);
            mouseClick(findChild(app, "sessionsBack"));
            compare(bar.sub, "");
        }

        // A codec the host does not stream (or this app cannot decode) is
        // shown greyed, with why, and cannot be picked; Auto always can.
        function test_codecs_the_host_lacks() {
            var last = function () { return bridge.configs[bridge.configs.length - 1]; };
            bridge.codecsUsable = ["h264"];
            bridge.capabilitiesUpdated("[]", "[]", "", "macos", "[]");
            press("simplePictureButton");
            press("setting-codec");
            verify(choice("h264").enabled);
            verify(choice("auto").enabled);
            verify(!choice("h265").enabled);
            verify(!choice("av1").enabled);
            compare(choice("h265").small, "Not supported by this computer");
            shot("top-picture-codec-limited");
            var before = bridge.configs.length;
            mouseClick(choice("h265"));
            compare(bridge.configs.length, before, "a codec the host lacks is not taken");
            pressChoice("h264");
            compare(last().codec, "h264");
            // Not said by the host: every codec is offered.
            bridge.codecsUsable = [];
            bridge.capabilitiesUpdated("[]", "[]", "", "linux", "[]");
            press("setting-codec");
            verify(choice("av1").enabled);
        }

        // The Screen menu: the host's screens, and its virtual screen with a
        // frame rate and what becomes of its monitors (not offered for a Mac).
        function test_screens_and_the_virtual_screen() {
            var asked = function () { return bridge.displaysAsked[bridge.displaysAsked.length - 1]; };
            // (Lines made by a Repeater are found from their list.)
            var row = function (name) {
                var list = findChild(app, "screenList"), back = findChild(app, "virtualBack");
                var r = findChild(app, name) || (list && findChild(list, name)) || (back && findChild(back.parent, name));
                verify(r, name);
                return r;
            };
            // (The menu is laid out again after a click: waited for.)
            var click = function (item) { mouseClick(item); wait(250); };
            verify(!findChild(app, "simpleScreenButton").visible, "no button before the host listed its screens");
            bridge.hostOsUpdated("windows");
            bridge.capabilitiesUpdated(JSON.stringify([
                { id: "0", name: "DELL U2720Q", width: 3840, height: 2160, refresh_rate: 60, is_primary: true },
                { id: "1", name: "LG 27GP850", width: 2560, height: 1440, refresh_rate: 165, is_primary: false },
                { id: "virtual", name: "Virtual screen", width: 0, height: 0, refresh_rate: 0, is_primary: false }]), "[]", "", "windows", "[]");
            verify(findChild(app, "simpleScreenButton").visible);
            wait(300);
            press("simpleScreenButton");
            compare(bar.menu, "screen");
            verify(row("screen-0").checked, "the main screen is the one shown");
            compare(row("screen-1").small, "2560 × 1440 · 165 Hz");
            shot("top-screen");

            // Another screen: asked at once, the frame rate as it is.
            click(row("screen-1"));
            compare(asked().id, "1");
            compare(asked().fps, 0);
            compare(bar.menu, "");

            // The virtual screen: its page, then Open.
            press("simpleScreenButton");
            verify(row("screen-1").checked);
            click(row("screen-virtual"));
            compare(bar.sub, "virtual");
            verify(row("virtualOthers-keep").visible && row("virtualOthers-keep").checked);
            click(row("virtualFps-30"));
            click(row("virtualOthers-off"));
            shot("top-screen-virtual");
            click(row("virtualOpen"));
            compare(asked().id, "virtual:alone");
            compare(asked().fps, 30);
            compare(app.session.askedDisplay, "virtual:alone");
            compare(findChild(app, "setting-fps") === null, true, "the Picture menu is closed");
            compare(bar.settings.fps, 30, "the bar shows the new rate");

            // Shown as the page has it: nothing to open again.
            press("simpleScreenButton");
            compare(row("screen-virtual").value, "On");
            click(row("screen-virtual"));
            verify(row("virtualOthers-off").checked);
            verify(!row("virtualOpen").enabled);
            click(row("virtualOthers-keep"));
            verify(row("virtualOpen").enabled);
            click(row("virtualOpen"));
            compare(asked().id, "virtual");

            // A Mac leaves its monitors as they are: no choice, never "alone".
            bridge.hostOsUpdated("macos");
            press("simpleScreenButton");
            click(row("screen-virtual"));
            verify(!row("virtualOthers-keep").visible);
            verify(!row("virtualOthers-off").visible);
            click(row("virtualFps-60"));
            shot("top-screen-virtual-mac");
            click(row("virtualOpen"));
            compare(asked().id, "virtual");
            compare(asked().fps, 60);
        }

        function test_mouse_settings() {
            var last = function () { return bridge.configs[bridge.configs.length - 1]; };
            press("simpleMouseButton");
            compare(findChild(app, "setting-mouseQueue").value, "256 B");
            press("setting-mouseQueue");
            pressChoice("1024");
            compare(last().queueLimit, 1024);
            press("setting-inputProtocol");
            pressChoice("webtransport");
            compare(last().inputProtocol, "webtransport");
            compare(app.session.activeInputProtocol, "webtransport");
            // The pointer speed: a slider under the queue limit, kept in
            // ViewPrefs and given to the bridge.
            var speed = findChild(app, "setting-mouseSpeed");
            verify(speed !== null && speed.visible);
            verify(speed.y > findChild(app, "setting-mouseQueue").y);
            verify(speed.y < findChild(app, "setting-inputProtocol").y);
            shot("top-mouse-speed");
            mouseClick(speed, speed.width - 18, speed.height - 13);
            compare(ViewPrefs.mouseSpeed, 300);
            compare(bridge.mouseSpeed, 300);
            mouseClick(speed, 18, speed.height - 13);
            compare(ViewPrefs.mouseSpeed, 10);
            mouseClick(speed, 18 + (speed.width - 36) * (90 / 290), speed.height - 13);
            compare(ViewPrefs.mouseSpeed, 100);
            speed.forceActiveFocus();
            keyClick(Qt.Key_Right);
            compare(ViewPrefs.mouseSpeed, 105);
            ViewPrefs.mouseSpeed = 100;
            // The lock closes the menu: the pointer is in the picture now.
            press("lockRow");
            verify(app.session.isPointerLocked);
            compare(bar.menu, "");
            app.session.isPointerLocked = false;
        }

        // What an older version kept for the Advanced bar: the one bar is shown.
        function test_a_kept_advanced_bar_shows_the_bar() {
            app.destroy();
            ViewPrefs.fromJson(JSON.stringify({ barStyle: "advanced", barPlace: "top", barPinned: true }));
            app = Qt.createComponent("../../qml/main.qml").createObject(null);
            app.width = 1400;
            app.height = 760;
            bridge = findChild(app, "bridge");
            bridge.deeplinkReceived("lunaris://connect");
            bar = findChild(app, "simpleBar");
            verify(bar.visible);
            tryCompare(bar, "shown", true);
        }

        function test_quality_sets_frame_rate_and_bitrate() {
            // 1080p on a 60 Hz screen: Automatic follows the network, the others too, up to less or more.
            bar.qualityPicked("smooth");
            compare(bridge.configs[bridge.configs.length - 1].bitrate, 1);
            compare(bridge.configs[bridge.configs.length - 1].fps, 60);
            compare(bar.quality, "smooth");
            bar.qualityPicked("sharp");
            compare(bridge.configs[bridge.configs.length - 1].bitrate, 2);
            compare(bar.quality, "sharp");
            bar.qualityPicked("auto");
            compare(bridge.configs[bridge.configs.length - 1].bitrate, 0);
            compare(bar.quality, "auto");
            compare(findChild(app, "setting-bitrate") ? findChild(app, "setting-bitrate").value : "Auto (balanced)", "Auto (balanced)");
        }

        function test_more_switches() {
            press("simpleMoreButton");
            bar.soundToggled();
            compare(ViewPrefs.audioEnabled, false);
            bar.statsToggled();
            verify(app.session.showStats);
            bar.vsyncToggled();
            compare(ViewPrefs.vsync, true);
            compare(saved().vsync, true);
            bar.pinnedToggled();
            compare(saved().barPinned, false);
        }

        function test_vsync_follows_the_session() {
            // Off by default in a session: the picture does not wait for the screen.
            compare(bridge.vsyncs[bridge.vsyncs.length - 1], false);
            ViewPrefs.vsync = true;
            compare(bridge.vsyncs[bridge.vsyncs.length - 1], true);
        }

        // The game mouse (main.qml, the web client's src/gameMouse.ts): only
        // with a Windows computer; a computer without usbip-win2 says why
        // instead of switching; turning it on locks the pointer at once.
        function test_game_mouse() {
            verify(!app.session.gameMouseOffered, "not before the computer is known to be a Windows one");
            verify(!bar.gameMouseOffered);

            // Windows without usbip-win2: offered, with the reason; a click
            // changes nothing and sends nothing.
            bridge.hostOsUpdated("windows");
            bridge.gameMouseUpdated("none");
            verify(app.session.gameMouseOffered);
            compare(app.session.gameMouseWhy, "Needs usbip-win2");
            press("simpleMouseButton");
            var row = findChild(app, "gameMouseRow");
            verify(row !== null && row.visible, "its line in the Mouse menu");
            compare(row.small, "Needs usbip-win2");
            shot("game-mouse-not-installed");
            var sentBefore = bridge.gameMice.length;
            press("gameMouseRow");
            verify(!app.session.gameMouseOn);
            verify(!app.session.isPointerLocked);
            compare(bridge.gameMice.length, sentBefore);
            verify(findChild(app, "shareToast").text.indexOf("usbip-win2") !== -1, "the click says what is missing");

            // With it: on, said to the host, kept for this computer, and
            // the pointer is locked without a click on the picture.
            bridge.gameMouseUpdated("usbip");
            compare(app.session.gameMouseWhy, "");
            press("gameMouseRow");
            verify(app.session.gameMouseOn);
            verify(app.session.gameMouseActive);
            verify(app.session.isPointerLocked);
            compare(bridge.gameMice[bridge.gameMice.length - 1], true);
            compare(saved().gameMouseHosts, ["stub-host"]);
            wait(300);
            shot("game-mouse-on");
            app.session.isPointerLocked = false;
            bar.gameMouseToggled();
            verify(!app.session.gameMouseOn);
            compare(bridge.gameMice[bridge.gameMice.length - 1], false);
            compare(saved().gameMouseHosts, []);
            bar.gameMouseToggled();
            verify(app.session.gameMouseOn);

            // A computer that loses usbip-win2 (seen at the next session):
            // the choice is kept, nothing is active.
            bridge.gameMouseUpdated("none");
            verify(app.session.gameMouseOn);
            verify(!app.session.gameMouseActive);

            // An older server and agent do not say: the switch works.
            bridge.gameMouseUpdated("");
            verify(app.session.gameMouseActive);
            app.session.isPointerLocked = false;
            app.session.setGameMouse(false);
        }

        function test_hide_and_bring_back() {
            bar.close();
            verify(!bar.shown);
            app.session.openBar();
            verify(bar.shown);
        }
    }
}
