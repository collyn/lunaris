import QtQuick
import QtTest
import "../../qml"

// main.qml itself, off screen, with the stand-ins of stubs/: the Simple
// session bar (SimpleSessionBar.qml, the web client's SimpleToolbar.tsx) at
// the top, down an edge and as a round button; its menus; what its buttons
// do; the switch to the Advanced bar and back; what is kept (store
// "view_prefs"). Pictures to out/ (compare with the web client's bar).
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
            verify(app.isStreamMode);
            bridge.settingsLoaded("1920x1080", 60, "auto", 20000, 256, "maycongty", false, "webrtc", "auto_gpu");
            app.pingMs = 4;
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
        function press(name) {
            var b = findChild(app, name);
            verify(b !== null, name);
            mouseClick(b);
            wait(250);
        }

        function test_top_and_its_menus() {
            verify(bar.visible);
            compare(bar.quality, "auto");
            shot("top");
            press("simpleMoreButton");
            compare(bar.menu, "more");
            shot("top-more");
            press("simpleQualityButton");
            compare(bar.menu, "quality");
            shot("top-quality");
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
            press("simpleQualityButton");
            shot("right-quality");
            bar.placePicked("float");
            compare(saved().barPlace, "float");
            wait(400);
            shot("float");
            press("simpleFab");
            verify(bar.panelOpen);
            shot("float-open");
            press("simpleMoreButton");
            shot("float-more");
        }

        function test_quality_sets_frame_rate_and_bitrate() {
            // 1080p on a 60 Hz screen: Automatic 20 Mbps, Smooth 15, Sharp 30 (40 is as near: the lower wins).
            bar.qualityPicked("smooth");
            compare(bridge.configs[bridge.configs.length - 1].bitrate, 15000);
            compare(bridge.configs[bridge.configs.length - 1].fps, 60);
            compare(bar.quality, "smooth");
            bar.qualityPicked("sharp");
            compare(bridge.configs[bridge.configs.length - 1].bitrate, 30000);
            compare(bar.quality, "sharp");
            bar.qualityPicked("auto");
            compare(bridge.configs[bridge.configs.length - 1].bitrate, 20000);
            compare(bar.quality, "auto");
        }

        function test_more_switches() {
            press("simpleMoreButton");
            bar.soundToggled();
            compare(ViewPrefs.audioEnabled, false);
            bar.statsToggled();
            verify(app.showStats);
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

        function test_advanced_and_back() {
            var advanced = findChild(app, "menuBar");
            verify(!advanced.visible);
            bar.advancedRequested();
            compare(saved().barStyle, "advanced");
            verify(advanced.visible);
            verify(!bar.visible);
            wait(400);
            shot("advanced");
            press("simpleBarButton");
            compare(saved().barStyle, "simple");
            verify(bar.visible);
            verify(bar.shown);
        }

        function test_hide_and_bring_back() {
            bar.close();
            verify(!bar.shown);
            app.openBar();
            verify(bar.shown);
        }
    }
}
