import QtQuick
import QtTest
import com.lunaris.client
import "../../qml"

// HomeView.qml off screen with the stand-in HomeBridge of stubs/: the
// computers of the signed-in account as cards; search, All computers /
// Favourites / Recent; what Connect, Files, Wake and the star ask of the
// bridge; the sentences shown when there is nothing to list; a list that
// could not be loaded; 200 computers; a 360x480 window. Pictures to out/.
Item {
    id: root
    width: 1600
    height: 900

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    Component {
        id: bridgeComponent
        HomeBridge {}
    }
    Component {
        id: viewComponent
        HomeView {}
    }
    // The window the view fills: a test gives it its size.
    Item {
        id: frame
        width: 1100
        height: 720
    }

    Image { id: picture; visible: false }
    TestCase {
        name: "Home"
        when: windowShown

        property var home: null
        property var view: null

        // Online, busy, offline that can be woken, offline that cannot;
        // two favourites; three used before (b last, then e, then a).
        readonly property var six: [
            { id: "a", name: "Office PC", status: "Online", os: "windows", version: "0.11.0", addresses: ["10.0.0.2", "192.168.1.20", "fd00::2"],
              favourite: true, lastUsed: 1000, canWake: false, needsApproval: false },
            { id: "b", name: "Build server", status: "Busy", os: "linux", version: "0.11.0", addresses: ["10.0.0.3"],
              favourite: false, lastUsed: 3000, canWake: false, needsApproval: false },
            { id: "c", name: "Living room", status: "Offline", os: "windows", version: "0.10.2", addresses: ["10.0.0.4"],
              favourite: false, lastUsed: 0, canWake: true, needsApproval: false },
            { id: "d", name: "MacBook", status: "Online", os: "macos", version: "0.11.0", addresses: ["172.16.5.9", "10.0.0.5"],
              favourite: true, lastUsed: 0, canWake: false, needsApproval: false },
            { id: "e", name: "Old laptop", status: "Offline", os: "linux", version: "0.9.0", addresses: [],
              favourite: false, lastUsed: 2000, canWake: false, needsApproval: false },
            { id: "f", name: "Reception", status: "Online", os: "", version: "", addresses: ["10.0.0.7"],
              favourite: false, lastUsed: 0, canWake: false, needsApproval: true }
        ]

        function init() {
            I18n.lang = "en";
            frame.width = 1100;
            frame.height = 720;
            home = bridgeComponent.createObject(root);
            home.st = { server: "https://desk.example:8443", signedIn: true, username: "alice", role: "user", busy: false, error: "",
                        signIn: { step: "idle", code: "", qr: "", link: "", expiresIn: 0, error: "" },
                        hosts: six, hostsLoading: false, hostsError: "" };
            view = viewComponent.createObject(frame, { home: home });
            verify(view !== null);
            view.anchors.fill = frame;
            view.forceActiveFocus();
            wait(100);
        }

        function cleanup() {
            if (view) view.destroy();
            if (home) home.destroy();
            view = null;
            home = null;
            ViewPrefs.advancedStream = false;
            I18n.lang = "en";
        }

        function shot(name) {
            wait(200);
            grabImage(frame).save(root.outDir + "/home-" + name + ".png");
        }
        function grid() { return findChild(view, "homeGrid"); }
        // The cards that exist now (a GridView makes only those in view),
        // in the order they are laid out.
        function cardItems() {
            var items = grid().contentItem.children;
            var out = [];
            for (var i = 0; i < items.length; i++) {
                var cell = items[i];
                if (cell.hostId !== undefined) out.push(cell);
            }
            out.sort(function (a, b) { return a.index - b.index; });
            return out;
        }
        // The ids listed, from the first card to the last.
        function ids() {
            var n = grid().count;
            var out = [];
            for (var i = 0; i < n; i++) out.push(grid().model.get(i).hostId);
            return out;
        }
        function part(name) {
            var cells = cardItems();
            for (var i = 0; i < cells.length; i++) {
                var item = findChild(cells[i], name);
                if (item) return item;
            }
            fail("no " + name);
            return null;
        }
        // Brings a card's part into the window, as a person scrolls to it.
        function shown(id) {
            var grid = findChild(view, "homeGrid");
            for (var i = 0; i < grid.count; i++) if (grid.model.get(i).hostId === id) grid.positionViewAtIndex(i, GridView.Contain);
            wait(20);
        }
        function press(name) {
            var b = name.indexOf("-") > 0 && name.indexOf("home") !== 0 ? part(name) : findChild(view, name);
            verify(b !== null, name);
            verify(b.visible, name + " is shown");
            if (name.indexOf("-") > 0 && name.indexOf("home") !== 0) shown(name.slice(name.indexOf("-") + 1));
            mouseClick(b);
            wait(50);
        }
        function type(text) {
            var box = findChild(view, "homeSearch");
            mouseClick(box);
            for (var i = 0; i < text.length; i++) keyClick(text[i]);
            wait(50);
        }
        // Whether `item` lies wholly inside `outer` (both shown).
        function inside(item, outer) {
            var p = item.mapToItem(outer, 0, 0);
            return p.x >= -0.5 && p.y >= -0.5 && p.x + item.width <= outer.width + 0.5 && p.y + item.height <= outer.height + 0.5;
        }

        readonly property var mixed: six.concat([
            { id: "a/r", name: "Till", status: "Online", os: "", addresses: ["10.0.0.9:5900"], kind: "VNC", connector: "vnc", via: "Office PC", favourite: false, lastUsed: 0, canFiles: false },
            { id: "a/s", name: "Games", status: "Online", os: "", addresses: ["10.0.0.8"], kind: "Sunshine / GameStream", connector: "sunshine", via: "", favourite: false, lastUsed: 0, canFiles: false }
        ])
        function withKinds() {
            home.put({ hosts: mixed, id: { recent: [{ id: "730158492616", shown: "730 158 492 616", name: "Mum's PC", lastUsed: 5 }] } });
        }

        // In a dialog or a menu, which lie over the view.
        function over(name) { var p = findChild(root.Window.window.contentItem, name) || findChild(view, name); verify(p !== null, name); return p; }
        function choose(id, entry) {
            press("more-" + id);
            tryVerify(function () { return over(entry).visible; });
            wait(150);
            mouseClick(over(entry));
        }
        // One of the other ways to connect, at the arrow beside "Connect".
        function byWay(id, entry) {
            press("ways-" + id);
            tryVerify(function () { return over(entry).visible; });
            wait(250);
            mouseClick(over(entry));
            tryVerify(function () { return !findChild(view, "waysMenu").visible; });
            wait(250);
        }
        readonly property var settings: ({
            remote_changes: true, direct_enabled: true, direct_port: 8091, has_password: true, approve_mode: "password-click", server_sessions: "trusted",
            allow_clipboard: true, allow_file_transfer: true, file_access: "home", rustdesk_enabled: false, rustdesk_port: 21128, rustdesk_file_transfer: false,
            wayland_capture: "auto", input_ready: true, version: "0.12.2", os: "windows", cover_text: "", id_ask_new: true })
        function shotAll(name) { wait(250); grabImage(root.Window.window.contentItem).save(root.outDir + "/home-" + name + ".png"); }

        function openStream(id) {
            choose(id, "hostMenuStream");
            var dialog = findChild(view, "hostStream");
            tryVerify(function () { return dialog.opened; });
            return dialog;
        }
        function streamPart(dialog, part) { mouseClick(over("streamPart-" + part)); compare(dialog.part, part); shotAll("stream-" + part); }
        // The last computer's settings that were kept.
        function keptStream() {
            for (var i = home.calls.length - 1; i >= 0; i--) if (home.calls[i][0] === "setStream") return home.calls[i];
            return null;
        }

function test_applications_of_a_computer() {
            byWay("a", "wayApps");
            var dialog = findChild(view, "hostApps");
            tryVerify(function () { return dialog.opened; });
            compare(home.calls[home.calls.length - 1], ["appsOpen", "a"]);
            verify(over("appsWaiting").visible);
            home.putApps({ busy: false, error: "Could not list the applications" });
            verify(over("appsError").visible);
            mouseClick(over("appsRetry"));
            compare(home.calls[home.calls.length - 1], ["appsLoad"]);
            home.putApps({ error: "", loaded: true, supported: true, apps: [{ id: 3, name: "Paint", icon: "" }, { id: 5, name: "Visual Studio Code", icon: "" }],
                windows: [{ id: "window:12", title: "notes.txt - Notepad", name: "Notepad", icon: "" }] });
            wait(50);
            shotAll("apps");
            verify(over("window:12").visible);

            home.put({ role: "admin" });
            wait(100);
            // An administrator adds one of the programs there.
            mouseClick(over("appsAdd"));
            compare(home.calls[home.calls.length - 1], ["appsSetup", ""]);
            var paint = { id: 3, name: "Paint", path: "C:\\paint.exe", args: [], process_names: [] };
            home.putApps({ setup: { apps: [paint], suggestions: [{ name: "Paint", path: "c:\\Paint.exe", args: [] }, { name: "Notepad", path: "n.exe", running: true }, { name: "Calculator", path: "calc.exe" }] } });
            wait(50);
            verify(!findChild(dialog.contentItem, "add-Paint"), "already listed");
            over("appsSearch").text = "calc";
            wait(50);
            verify(!findChild(dialog.contentItem, "add-Notepad"));
            shotAll("apps-add");
            mouseClick(over("add-Calculator"));
            var sent = home.calls[home.calls.length - 1];
            compare(sent[0], "appsSetup");
            compare(JSON.parse(sent[1])[1], { id: 0, name: "Calculator", path: "calc.exe", args: [], working_dir: null, process_names: [] });
            home.putApps({ saved: 1, setup: { apps: [paint, { id: 6, name: "Calculator", path: "calc.exe", args: ["-a", "b c"], process_names: [] }], suggestions: [] } });
            compare(over("appsTitle").text, "Applications");

            // One of them is changed, one removed.
            mouseClick(over("appsManage"));
            wait(50);
            mouseClick(over("appEdit-6"));
            compare(over("appArgs").text, "-a \"b c\"");
            over("appName").text = "";
            verify(!over("appKeep").enabled);
            over("appName").text = "Sums";
            shotAll("apps-edit");
            mouseClick(over("appKeep"));
            var list = JSON.parse(home.calls[home.calls.length - 1][1]);
            compare([list.length, list[1].id, list[1].name, list[1].args], [2, 6, "Sums", ["-a", "b c"]]);
            home.putApps({ saved: 2 });
            compare(over("appsTitle").text, "Manage applications");
            mouseClick(over("appRemove-3"));
            list = JSON.parse(home.calls[home.calls.length - 1][1]);
            compare(list.map(function (a) { return a.id; }), [6]);

            wait(50);
            mouseClick(over("appsBack"));
            wait(50);
            mouseClick(over("app-3"));
            verify(home.calls.some(function (c) { return c[0] === "openApp" && c[1] === "a" && c[2] === "3"; }));
            tryVerify(function () { return !dialog.visible; });
        }

        function test_stream_settings_of_a_computer() {
            var dialog = openStream("a");
            compare(over("hostStreamName").text, "Office PC");
            compare(over("hostResolution").value, "1920x1080");
            verify(!over("hostStreamDefaults").enabled);
            compare(over("hostFps").options[0].label, "Match display (75 FPS)");
            over("hostFps").picked(120);
            over("hostChroma").picked("444");
            compare(dialog.values.codec, "h264_444");
            over("hostCodec").picked("av1");
            compare(over("hostChroma").value, "420");
            shotAll("stream");
            // Only the usual sections, until "Advanced" is opened; it stays so.
            verify(!over("streamPart-network").visible && !over("streamPart-apps").visible);
            verify(!over("hostCodec").visible && over("hostBitrate").visible);
            compare(over("hostBitrate").options.slice(0, 3).map(function (o) { return o.value; }), [0, 1, 2]);
            mouseClick(over("hostStreamMore"));
            verify(ViewPrefs.advancedStream && over("hostCodec").visible);
            shotAll("stream-advanced");
            // The remote screen's own size, at this screen's rate.
            over("hostResolution").picked("0x0");
            over("hostFps").picked(0);
            over("hostBitrate").picked(1);
            over("hostDecoder").picked("software");

            streamPart(dialog, "apps");
            over("appSize").picked("2560x1440");
            over("appFps").picked(30);

            streamPart(dialog, "display");
            home.putLists({ asking: false, os: "windows", gpu: "NVIDIA GeForce RTX 2060 (vendor=0x10de, device=0x1f08)", encoders: ["nvenc", "software"],
                displays: [{ id: "0", name: "DP-1", width: 2560, height: 1440, refresh_rate: 143.9, is_primary: true }, { id: "virtual", name: "virtual", width: 0, height: 0, refresh_rate: 0, is_primary: false }] });
            compare(over("hostScreen").options.map(function (o) { return o.label; }), ["Default", "DP-1 (2560 × 1440, 144 Hz) ★", "Virtual screen (the stream's size)"]);
            verify(!over("hostMonitors").visible);
            over("hostScreen").picked("virtual");
            tryVerify(function () { return over("hostMonitors").visible; });
            compare(over("hostResolution").value, "1x1", "a virtual screen is made as large as this one");
            over("hostMonitors").picked("virtual:alone");
            compare(over("hostScreen").value, "virtual");
            mouseClick(over("stream-showStats"));
            shotAll("stream-virtual");

            streamPart(dialog, "network");
            mouseClick(over("path-direct"));
            streamPart(dialog, "audio");
            over("stream-volume").value = 40; over("stream-volume").moved();
            streamPart(dialog, "sharing");
            streamPart(dialog, "host");
            compare(over("hostEncoder").options.map(function (o) { return o.value; }), ["", "nvenc", "software"]);
            over("hostEncoder").picked("nvenc");
            streamPart(dialog, "input");
            over("hostInput").picked("webtransport");
            over("hostQueue").picked(1024);
            mouseClick(over("hostGameMouse"));
            streamPart(dialog, "controllers");

            // Nothing of it counts before "Save".
            verify(!ViewPrefs.showStats); compare(ViewPrefs.volume, 100); verify(!ViewPrefs.gameMouseFor("a"));
            mouseClick(over("hostStreamSave"));
            tryVerify(function () { return !dialog.visible; });
            compare(keptStream()[1], "a");
            compare(JSON.parse(keptStream()[2]), { width: 1, height: 1, fps: 0, bitrate: 1, codec: "av1",
                more: { decoder: "software", windows: { width: 2560, height: 1440, fps: 30, bitrate: 0, codec: "" }, display: "virtual:alone", path: "direct",
                        encoder: "nvenc", inputProtocol: "webtransport", mouseQueue: 1024 } });
            verify(ViewPrefs.showStats); compare(ViewPrefs.volume, 40); verify(ViewPrefs.gameMouseFor("a"));
            ViewPrefs.showStats = false; ViewPrefs.volume = 100; ViewPrefs.setGameMouseFor("a", false);
            compare(home.st.lists.id, "", "asked no more");
        }

        function test_stream_settings_where_there_is_little_room() {
            I18n.lang = "vi";
            var dialog = openStream("a");
            shotAll("stream-vi");
            dialog.width = 380;
            tryVerify(function () { return over("hostStreamParts").visible; });
            compare(over("hostStreamParts").options.length, 5);
            mouseClick(over("hostStreamMore"));
            compare(over("hostStreamParts").options.length, 9);
            shotAll("stream-low-unfolded");
            ["video", "network", "host", "input"].forEach(function (part) { over("hostStreamParts").picked(part); shotAll("stream-low-" + part); });
            I18n.lang = "en";
            dialog.close();
            tryVerify(function () { return !dialog.visible; });
            // By its ID: only what such a session does.
            dialog.ask("482913067251", "Home");
            compare(dialog.parts.map(function (p) { return p.id; }), ["video", "display", "audio", "sharing", "network", "input", "host"]);
            compare(dialog.paths.length, 3);
            dialog.close();
            tryVerify(function () { return !dialog.visible; });
            // Through another computer: nothing of its own to encode or list.
            dialog.ask("a/s1", "Mac");
            verify(!dialog.parts.some(function (p) { return p.id === "apps"; }));
            dialog.close();
            tryVerify(function () { return !dialog.visible; });
        }

        function test_stream_settings_back_to_the_defaults() {
            home.streams = { a: { width: 1280, height: 720, fps: 30, bitrate: 6500, codec: "auto", own: true, more: { path: "relay" } } };
            var dialog = openStream("a");
            compare(over("hostFps").value, 30);
            verify(over("hostBitrate").currentIndex >= 0, "a rate of an older version is shown");
            verify(over("hostStreamNote").text.indexOf("has its own settings") >= 0);
            var before = home.calls.length;
            mouseClick(over("hostStreamMore"));
            mouseClick(over("stream-vsync"));
            keyClick(Qt.Key_Escape);
            tryVerify(function () { return !dialog.visible; });
            verify(!ViewPrefs.vsync);
            compare(home.calls.slice(before).filter(function (c) { return c[0] === "setStream"; }), []);
            openStream("a");
            mouseClick(over("hostStreamDefaults"));
            compare(keptStream(), ["setStream", "a", ""]);
        }

        function test_only_an_administrator_changes_a_computer() {
            withKinds();
            press("more-a");
            tryVerify(function () { return over("hostMenuStream").visible; });
            verify(!over("hostMenuSettings").visible && !over("hostMenuRename").visible);
            keyClick(Qt.Key_Escape);
            home.put({ role: "admin" });
            press("more-a/r");
            tryVerify(function () { return over("hostMenuStream").visible; });
            verify(!over("hostMenuSettings").visible, "its program is not Lunaris");
            keyClick(Qt.Key_Escape);
            press("more-a");
            tryVerify(function () { return over("hostMenuSettings").visible; });
            shotAll("menu");
            mouseClick(over("hostMenuRename"));
            tryVerify(function () { return findChild(view, "hostRenamer").opened; });
            compare(over("hostRenameField").text, "Office PC");
            over("hostRenameField").text = "Front desk";
            mouseClick(over("hostRenameKeep"));
            compare(home.calls[home.calls.length - 1], ["hostRename", "a", "Front desk"]);
        }

        function test_computer_settings() {
            home.put({ role: "admin" });
            choose("a", "hostMenuSettings");
            var dialog = findChild(view, "hostSettings");
            tryVerify(function () { return dialog.opened; });
            compare(home.calls[home.calls.length - 1], ["hostOpen", "a"]);
            compare(over("hostSettingsWhy").text, "Asking the computer…");
            home.putComputer({ busy: false, loadError: "That computer is offline. Its settings can be changed while it is connected." });
            verify(over("hostSettingsRetry").visible);
            mouseClick(over("hostSettingsRetry"));
            compare(home.calls[home.calls.length - 1], ["hostLoad"]);
            home.putComputer({ loadError: "", values: settings });
            verify(!over("hostSettingsSave").enabled);
            shotAll("settings");

            // Only what differs is sent.
            var pane = over("hostSettingsPane");
            pane.contentY = pane.contentHeight - pane.height;
            wait(50);
            mouseClick(over("host-allow_clipboard"));
            verify(!over("host-allow_clipboard").checked);
            over("host-server_sessions").picked("ask");
            compare(dialog.changed, { server_sessions: "ask", allow_clipboard: false });
            mouseClick(over("hostPart-network"));
            var port = over("host-direct_port");
            compare(port.text, "8091");
            port.input.forceActiveFocus(); port.input.selectAll();
            keyClick("8"); keyClick("0");
            compare(port.text, "80");
            verify(!over("hostSettingsSave").enabled);
            compare(over("hostSettingsSaid").text, "Use a port from 1024 to 65535");
            keyClick("8"); keyClick("8");
            compare(dialog.changed.direct_port, 8088);
            shotAll("settings-network");
            // The same values again (another change of the state) keep the draft.
            home.putComputer({ busy: false });
            compare(dialog.changed.direct_port, 8088);
            mouseClick(over("hostSettingsSave"));
            compare(home.calls[home.calls.length - 1], ["hostSave", JSON.stringify({ direct_port: 8088, server_sessions: "ask", allow_clipboard: false })]);
            var now = JSON.parse(JSON.stringify(settings)); now.direct_port = 8088; now.server_sessions = "ask"; now.allow_clipboard = false;
            home.putComputer({ values: now, notice: "Saved. The computer applied them; sessions on it were ended." });
            verify(!dialog.dirty);
            verify(over("hostSettingsSaid").text.indexOf("Saved.") === 0);

            // The password: seen and copied when asked for.
            mouseClick(over("hostPart-security"));
            verify(!over("hostPasswordCopy").visible);
            mouseClick(over("hostPasswordShow"));
            compare(home.calls[home.calls.length - 1], ["hostPassword", "show", ""]);
            home.putComputer({ password: "three green boats" });
            compare(over("hostPassword").text, "three green boats");
            verify(over("hostPasswordCopy").visible);
            mouseClick(over("hostPasswordShow"));
            compare(home.calls[home.calls.length - 1], ["hostPassword", "hide", ""]);
            over("hostPasswordOwn").text = "too short";
            verify(!over("hostPasswordSet").enabled);
            over("hostPasswordOwn").text = "long enough now";
            mouseClick(over("hostPasswordSet"));
            compare(home.calls[home.calls.length - 1], ["hostPassword", "set", "long enough now"]);

            mouseClick(over("hostSettingsClose"));
            compare(home.calls[home.calls.length - 1], ["hostClose"]);
            tryVerify(function () { return !dialog.visible; });
        }

        function test_computer_settings_read_only_and_small_vi() {
            I18n.lang = "vi";
            home.put({ role: "admin" });
            choose("a", "hostMenuSettings");
            var dialog = findChild(view, "hostSettings");
            tryVerify(function () { return dialog.opened; });
            dialog.width = 340; dialog.height = 460;
            var old = JSON.parse(JSON.stringify(settings)); old.remote_changes = false;
            home.putComputer({ busy: false, values: old });
            verify(over("hostSettingsReadOnly").visible);
            verify(!over("hostSettingsSave").visible);
            verify(!over("host-allow_clipboard").enabled && !over("hostPasswordShow").enabled);
            ["security", "network", "capture", "cover"].forEach(function (p) {
                mouseClick(over("hostPart-" + p));
                wait(50);
                var pane = over("hostSettingsPane");
                verify(pane.contentItem.childrenRect.width <= pane.width + 0.5, p + " fits");
                if (p === "security") { pane.contentY = 160; shotAll("settings-small-vi"); }
            });
        }

        // Only once there is something to choose between.
        function test_the_types_of_computer() {
            verify(!findChild(view, "homeTypes").visible);
            withKinds();
            verify(findChild(view, "homeTypes").visible);
            compare(view.types.map(function (t) { return [t.id, t.count]; }), [["lunaris", 6], ["id", 1], ["sunshine", 1], ["vnc", 1]]);
            press("homeType-vnc");
            compare(ids(), ["a/r"]);
            press("homeType-id");
            compare(ids(), ["730158492616"]);
            press("homeType-lunaris");
            compare(ids(), ["a", "b", "c", "d", "e", "f"]);
            press("homeTabFavourites");
            compare(ids(), ["a", "d"]);
            press("homeType-vnc");
            compare(ids(), []);
            verify(findChild(view, "homeEmpty").visible);
            press("homeEmptyClear");
            compare(ids(), ["a", "d"]);
            press("homeTabAll");
            shot("types");
            // The type goes away with its last computer: all are listed.
            press("homeType-vnc");
            home.put({ hosts: six });
            compare(view.activeType, "");
            compare(ids().length, 7);
        }

        // A type without a picture is named.
        function test_the_types_are_pictures() {
            withKinds();
            var ids = view.types.map(function (t) { return t.id; });
            verify(ids.length >= 4);
            view.pictured.forEach(function (id) {
                picture.source = "../../qml/logos/" + id + (Theme.dark ? "-light.png" : "-dark.png");
                compare(picture.status, Image.Ready, id);
            });
            ids.forEach(function (id) {
                var chip = findChild(view, "homeType-" + id);
                verify(chip.picture !== "" && chip.label !== "", id);
            });
            compare(findChild(view, "homeType-all").picture, "");
            // By the names the connectors have, in the narrowest cards.
            var all = [["rustdesk", "RustDesk"], ["sunshine", "Sunshine / GameStream"], ["rdp", "Remote Desktop"], ["vnc", "VNC"], ["ard", "Mac Screen Sharing"], ["other", "A connector with a very long name of its own"]];
            home.put({ hosts: all.map(function (t) { return { id: "g/" + t[0], name: "pc-" + t[0], status: "Online", os: "", addresses: ["192.168.10.45:47989"], kind: t[1], connector: t[0], via: "", favourite: false, lastUsed: 0, canFiles: false }; }) });
            compare(view.types.map(function (t) { return t.id; }).sort(), ["ard", "id", "other", "rdp", "rustdesk", "sunshine", "vnc"]);
            [900, 700, 560, 360].forEach(function (width) {
                frame.width = width;
                wait(80);
                cardItems().forEach(function (cell) {
                    var card = findChild(cell, "host-" + cell.hostId);
                    ["more-", "star-"].forEach(function (n) { var it = findChild(card, n + cell.hostId); verify(!it.visible || inside(it, card), width + " " + n + cell.hostId); });
                    compare(findChild(card, "type-" + cell.hostId).visible, cell.hostId !== "g/other", cell.hostId);
                });
                if (width === 700) shot("type-icons");
            });
            compare(view.pictureOf("mac screen sharing"), "");
        }

        function test_the_last_picture_of_a_computer() {
            wait(200);
            var file = root.outDir + "/a-screen.png";
            grabImage(root).save(file);
            home.seenOf = { a: { picture: "file://" + file + "?1", screens: 2 }, c: { picture: "file://" + file + "?2", screens: 1 }, b: { picture: "file:///nowhere.png" } };
            compare(home.looks().length > 0, true);
            verify(!part("picture-a").visible);
            home.put({ open: ["a"] });
            tryVerify(function () { return part("picture-a").visible; });
            verify(!part("picture-b").visible, "one that is gone leaves the system's logo");
            compare(part("kind-a").text, "·  " + view.osName("windows") + "  ·  2 screens");
            compare(part("picture-c").opacity, 0.4);
            compare([part("tile-a").width, part("tile-a").height], [part("tile-b").width, part("tile-b").height]);
            shot("pictures");
            // Larger while the pointer rests on it.
            var peek = findChild(view, "homePeek"), tile = part("tile-a");
            mouseMove(tile, 20, 20);
            tryVerify(function () { return peek.opened; });
            compare(peek.contentItem.status, Image.Ready);
            verify(peek.contentItem.width > 3 * tile.width);
            shotAll("peek");
            mouseMove(root, root.width - 2, root.height - 2);
            tryVerify(function () { return !peek.visible; });
            mouseMove(part("tile-b"), 20, 20);
            wait(500);
            verify(!peek.visible, "nothing to show");
            // The session kept another one.
            home.seenOf = { a: { picture: "file://" + file + "?3", screens: 2 } };
            view.look_();
            compare(String(part("picture-a").source).slice(-2), "?3");
            verify(part("picture-a").visible);
        }

        function test_as_a_list() {
            withKinds();
            compare(grid().columns, 3);
            var told = 0;
            view.looked.connect(function () { told++; });
            press("homeLook-list");
            compare([view.look, told, grid().columns], ["list", 1, 1]);
            compare(ids().length, 9);
            var cells = cardItems();
            for (var i = 0; i < cells.length; i++) {
                var card = findChild(cells[i], "host-" + cells[i].hostId);
                ["connect-", "wake-", "star-", "more-", "files-", "ways-", "place-", "name-"].forEach(function (n) {
                    var item = findChild(card, n + cells[i].hostId);
                    if (item && item.visible) verify(inside(item, card), n + cells[i].hostId);
                });
            }
            shot("list");
            press("connect-b");
            compare(home.calls[home.calls.length - 1], ["connectTo", "b"]);
            home.put({ connecting: "" });
            press("wake-c");
            compare(home.calls[home.calls.length - 1], ["wake", "c"]);
            I18n.lang = "vi";
            frame.width = 360; frame.height = 480;
            wait(100);
            cells = cardItems();
            for (i = 0; i < cells.length; i++) {
                card = findChild(cells[i], "host-" + cells[i].hostId);
                ["connect-", "wake-", "star-", "more-", "name-", "place-"].forEach(function (n) {
                    var item = findChild(card, n + cells[i].hostId);
                    if (item && item.visible) verify(inside(item, card), n + cells[i].hostId);
                });
            }
            shot("list-small-vi");
            choose("a", "hostMenuStar");
            compare(home.calls[home.calls.length - 1][0], "setFavourite");
            wait(200);
            press("homeLook-grid");
            compare([view.look, told], ["grid", 2]);
        }

        function test_cards_in_the_given_order() {
            compare(ids(), ["a", "b", "c", "d", "e", "f"]);
            compare(cardItems().length, 6);
            compare(findChild(view, "homeServer").text, "desk.example:8443");
            compare(findChild(view, "homeAccount").text, "alice");
            compare(part("name-a").text, "Office PC");
            compare(part("status-a").text, "Online");
            compare(part("status-b").text, "Busy");
            compare(part("status-c").text, "Offline");
            compare(part("address-a").text, "10.0.0.2  +2 more");
            compare(part("address-b").text, "10.0.0.3");
            // Three columns at this width: a, b, c on the first row.
            compare(grid().columns, 3);
            compare(part("host-a").mapToItem(frame, 0, 0).y, part("host-c").mapToItem(frame, 0, 0).y);
            verify(part("host-d").mapToItem(frame, 0, 0).y > part("host-a").mapToItem(frame, 0, 0).y);
            compare(findChild(view, "homeTabAll").count, 6);
            compare(findChild(view, "homeTabFavourites").count, 2);
            compare(findChild(view, "homeTabRecent").count, 3);
            verify(!findChild(view, "homeEmpty").visible);
            verify(!findChild(view, "homeError").visible);
            verify(!findChild(view, "homeLoading").visible);
            shot("cards");
            Theme.mode = "light";
            shot("cards-light");
            Theme.mode = "system";
            I18n.lang = "vi";
            shot("cards-vi");
        }

        function test_other_kinds_of_computers_and_open_ones() {
            home.put({ open: ["d"], hosts: six.concat([
                { id: "a/mac-1", name: "mac", status: "Online", os: "", version: "", addresses: [], favourite: false, lastUsed: 0, canWake: false,
                  needsApproval: false, kind: "VNC", connector: "vnc", via: "Office PC", canFiles: false }]) });
            wait(50);
            verify(!findChild(view, "kind-a/mac-1").visible);
            verify(findChild(view, "type-a/mac-1").visible);
            compare(findChild(view, "type-a/mac-1").Accessible.name, "VNC");
            compare(findChild(view, "address-a/mac-1").text, "Through Office PC");
            verify(!findChild(view, "files-a/mac-1").visible);
            verify(findChild(view, "files-d").visible);
            compare(findChild(view, "connect-d").text, "Show window");
            compare(findChild(view, "connect-a").text, "Connect");
            wait(250);
            grabImage(root).save(root.outDir + "/home-kinds.png");
            // The same computers in the server's web page.
            var links = [];
            view.openLink = function (link) { links.push(link); };
            byWay("a/mac-1", "wayWeb");
            byWay("d", "wayWeb");
            compare(links, ["https://desk.example:8443/#open=a%2Fmac-1", "https://desk.example:8443/#open=d"]);
            verify(!findChild(view, "ways-e").visible);
            // One of another type has no applications of its own; a second
            // press on the arrow closes the menu.
            var menu = findChild(view, "waysMenu");
            press("ways-a/mac-1");
            tryCompare(menu, "opened", true);
            verify(!over("wayApps").visible);
            press("ways-a/mac-1");
            tryCompare(menu, "visible", false);
            wait(250);
            press("ways-d");
            tryCompare(menu, "opened", true);
            verify(over("wayApps").visible);
            shotAll("ways");
            menu.close();
            tryCompare(menu, "visible", false);
            view.query = "vnc";
            compare(view.shownCount, 1);
        }

        function care(id, what, more) {
            var hosts = JSON.parse(JSON.stringify(home.st.hosts));
            for (var i = 0; i < hosts.length; i++) if (hosts[i].id === id) for (var k in more || {}) hosts[i][k] = more[k];
            home.put({ role: "admin", hosts: hosts });
            wait(50);
            choose(id, "hostMenuCare-" + what);
            var dialog = findChild(view, "hostCare");
            tryVerify(function () { return dialog.opened; });
            return dialog;
        }
        function lastAct() {
            for (var i = home.calls.length - 1; i >= 0; i--) if (home.calls[i][0] === "careAct") return JSON.parse(home.calls[i][1]);
            return null;
        }

        function test_only_an_administrator_manages_a_computer() {
            press("more-a");
            tryVerify(function () { return over("hostMenuStream").visible; });
            ["remove", "restart", "key", "update", "mouse", "address"].forEach(function (w) { verify(!over("hostMenuCare-" + w).visible, w); });
        }

        function test_restart_a_computer() {
            var dialog = care("a", "restart", { canRestart: true });
            shotAll("care-restart");
            mouseClick(over("careDo"));
            compare(lastAct(), { what: "computer", confirm: false });
            verify(!over("careDo").enabled);
            home.putCare({ busy: false, others: 2 });
            verify(over("careOthers").visible);
            wait(50);
            mouseClick(over("careDo"));
            compare(lastAct(), { what: "computer", confirm: true });
            home.putCare({ busy: false, error: "That computer is offline." });
            compare(over("careError").text, "That computer is offline.");
            wait(50);
            mouseClick(over("careAgent"));
            mouseClick(over("careDo"));
            compare(lastAct().what, "agent");
            home.putCare({ busy: false, done: true });
            verify(!over("careDo").visible);
            compare(over("careWords").text, "The agent is restarting.");
            wait(50);
            mouseClick(over("careCancel"));
            tryVerify(function () { return !dialog.visible; });
        }

        function test_update_an_agent() {
            home.putCare({ server: "0.13.0", older: ["a"] });
            var dialog = care("a", "update", { canUpdate: true, version: "0.12.1" });
            verify(over("careWords").text.indexOf("0.12.1 → 0.13.0") > 0, over("careWords").text);
            shotAll("care-update");
            mouseClick(over("careDo"));
            home.putCare({ busy: false, done: true });
            verify(dialog.installing && !over("careDo").visible);
            var hosts = JSON.parse(JSON.stringify(home.st.hosts));
            hosts.forEach(function (h) { if (h.id === "a") h.status = "Offline"; });
            home.put({ hosts: hosts });
            verify(dialog.installing, "away while it is installed");
            hosts.forEach(function (h) { if (h.id === "a") { h.status = "Online"; h.version = "0.13.0"; } });
            home.putCare({ older: [] });
            home.put({ hosts: hosts });
            verify(!dialog.installing && dialog.updated);
            compare(over("careWords").text, "Updated: the computer now runs version 0.13.0.");
            wait(50);
            mouseClick(over("careCancel"));
            tryVerify(function () { return !dialog.visible; });
            // One that cannot: said how.
            home.putCare({ server: "0.14.0", older: ["a"] });
            dialog = care("a", "update", { canUpdate: false });
            verify(!over("careDo").visible && over("careWords").text.indexOf("cannot be updated from here") > 0);
        }

        function test_key_address_mouse_and_removal() {
            var dialog = care("a", "remove");
            shotAll("care-remove");
            mouseClick(over("careCancel"));
            tryVerify(function () { return !dialog.visible; });
            compare(lastAct(), null, "nothing without a yes");
            care("a", "remove");
            mouseClick(over("careDo"));
            verify(lastAct() !== null);
            home.putCare({ busy: false, done: true });
            tryVerify(function () { return !dialog.visible; });

            care("a", "address", { address: "10.0.0.7:8091" });
            shotAll("care-address");
            compare(over("careAddress").text, "10.0.0.7:8091");
            over("careAddress").text = "";
            verify(!over("careDo").enabled);
            over("careAddress").text = "10.0.0.8";
            over("carePassword").text = "a password here";
            mouseClick(over("careDo"));
            compare(lastAct().address, "10.0.0.8");
            home.putCare({ busy: false, done: true });
            tryVerify(function () { return !dialog.visible; });
            compare(over("carePassword").text, "", "not kept");

            I18n.lang = "vi";
            care("a", "key", { address: "" });
            shotAll("care-key-vi");
            mouseClick(over("careCancel"));
            tryVerify(function () { return !dialog.visible; });
            I18n.lang = "en";
            care("a", "mouse", { canGameMouse: true });
            mouseClick(over("careDo"));
            home.putCare({ busy: false, done: true });
            compare(over("careWords").text, "Game mouse driver installed.");
        }

        // ---- Adding a computer, changing one of another type ----
        readonly property var address: ({ key: "host", label: "Address", kind: "text", required: true })
        readonly property var vnc: ({ id: "vnc", name: "VNC", note: "A VNC server must run there.", fields: [address,
            { key: "port", label: "Port", kind: "port", "default": "5900" }, { key: "password", label: "Password", kind: "secret" }] })
        readonly property var rdp: ({ id: "rdp", name: "Remote Desktop (RDP)", note: "Remote Desktop must be enabled on that computer.", fields: [address,
            { key: "port", label: "Port", kind: "port", "default": "3389" }, { key: "username", label: "User name", kind: "text" },
            { key: "password", label: "Password", kind: "secret" }, { key: "domain", label: "Domain", kind: "text" },
            { key: "security", label: "Security", kind: "choice", "default": "nla", options: [{ value: "nla", label: "NLA (recommended)" }, { value: "tls", label: "TLS (sign in on the computer's screen)" }] },
            { key: "resolution", label: "Resolution", kind: "text", "default": "auto" }] })
        readonly property var both: [{ host_id: "a", host_name: "Office PC", connectors: [vnc, rdp] }, { host_id: "b", host_name: "Build server", connectors: [vnc] }]
        readonly property var nas: ({ id: "a/nas-1", name: "NAS", status: "Online", os: "", version: "", addresses: ["10.0.0.5:5901"], favourite: false, lastUsed: 0,
            canWake: false, kind: "VNC", connector: "vnc", via: "Office PC", canFiles: false })
        function lastSaved() {
            for (var i = home.calls.length - 1; i >= 0; i--) if (home.calls[i][0] === "formSave") return JSON.parse(home.calls[i][1]);
            return null;
        }
        function addForm(through) {
            home.put({ role: "admin" });
            press("homeAdd");
            var dialog = findChild(view, "computerForm");
            tryVerify(function () { return dialog.opened; });
            home.putForm({ loading: false, through: through });
            wait(50);
            return dialog;
        }

        function test_only_an_administrator_adds_a_computer() {
            verify(!findChild(view, "homeAdd").visible);
            home.put({ hosts: [nas] });
            press("more-a/nas-1");
            tryVerify(function () { return over("hostMenuStream").visible; });
            verify(!over("hostMenuEdit").visible && !over("hostMenuDelete").visible);
        }

        function test_add_a_computer_by_a_link() {
            var dialog = addForm(both);
            verify(!over("formSave").visible && !over("formName").visible, "nothing to fill in");
            compare(over("formLink").text, "Making the link…");
            verify(!over("formCopy").enabled);
            var url = "https://noble-orchid.lunadesk.link/a/1VFJ9-7HE6G";
            var link = { page: "https://10.10.0.14:8443", choices: [{ host: "noble-orchid.lunadesk.link", url: url, reach: "anywhere", warns: false }], until: 1798631321, added: [], error: "" };
            home.putForm({ link: link });
            compare(over("formLink").text, url);
            verify(!over("formHost").visible && !over("formWarns").visible);
            verify(over("formPublic").on && !over("formNoPublic").visible, "the public link first, when there is one");
            verify(over("formReach").text.indexOf("The link adds one computer, until ") === 0, over("formReach").text);
            shotAll("form-link");
            mouseClick(over("formCopy"));
            compare(over("formCopy").text, "Copied");
            // No public address: which one the other computer reaches.
            var two = ["10.10.0.14", "192.168.1.5"].map(function (h) { return { host: h, url: "https://" + h + ":8443/a/1VFJ9-7HE6G", reach: "network", warns: true }; });
            home.putForm({ link: Object.assign({}, link, { choices: link.choices.concat(two) }) });
            compare(over("formLink").text, url);
            mouseClick(over("formPrivate"));
            verify(over("formGuide").text.indexOf("same Wi-Fi") > 0 && over("formWarns").visible && over("formHost").visible);
            compare(over("formCopy").text, "Copy", "the private one was not copied");
            compare(over("formLink").text, two[0].url);
            over("formHost").activated(1);
            compare(over("formLink").text, two[1].url);
            compare(over("formCopy").text, "Copy", "the other one was not copied");
            shotAll("form-link-network");
            // Remote access off: Public says so, and the link comes by itself.
            home.putForm({ link: Object.assign({}, link, { choices: two }) });
            mouseClick(over("formPublic"));
            verify(over("formNoPublic").visible && !over("formCopy").visible && !over("formWaits").visible);
            var opened = "";
            dialog.openLink = function (address) { opened = address; };
            shotAll("form-link-no-public");
            wait(50);
            mouseClick(over("formTurnOn"));
            compare(opened, "https://10.10.0.14:8443");
            home.putForm({ link: link });
            verify(!over("formNoPublic").visible);
            compare(over("formLink").text, url);
            home.putForm({ link: Object.assign({}, link, { added: ["Den PC"] }) });
            compare(over("formWaits").text, "Added: Den PC");
            verify(!over("formCopy").enabled && !over("formOther").visible);
            shotAll("form-link-added");
            wait(50);
            mouseClick(over("formAnother"));
            compare(home.calls[home.calls.length - 1][0], "formLink");
            home.putForm({ link: { choices: [], until: 0, added: [], error: "Could not reach the server" } });
            compare(over("formError").text, "Could not reach the server");
            wait(50);
            mouseClick(over("formRetry"));
            compare(home.calls[home.calls.length - 1][0], "formLink");
            I18n.lang = "vi";
            home.putForm({ link: link });
            shotAll("form-link-vi");
            wait(50);
            mouseClick(over("formCancel"));
            tryVerify(function () { return !dialog.visible; });
            compare(home.calls[home.calls.length - 1][0], "formClose");
        }

        function test_add_a_computer_by_its_address() {
            var dialog = addForm([]);
            over("formOther").linkActivated("other");
            wait(50);
            verify(over("formNoTypes").visible, "why there are no others");
            shotAll("form-address");
            mouseClick(over("formSave"));
            compare(lastSaved(), null);
            compare(over("formError").text, "Address is required");
            over("formAddress").text = "10.0.0.9";
            over("formPassword").text = "a password here";
            mouseClick(over("formSave"));
            compare(lastSaved(), { type: "", name: "", address: "10.0.0.9", password: "a password here" });
            verify(!over("formSave").enabled);
            home.putForm({ busy: false, error: "Not a valid address" });
            compare(over("formError").text, "Not a valid address");
            compare(over("formAddress").text, "10.0.0.9", "what was typed stays");
            home.putForm({ busy: false, error: "", done: true });
            tryVerify(function () { return !dialog.visible; });
            compare(home.calls[home.calls.length - 1][0], "formClose");
            compare(over("formPassword").text, "", "not kept");
        }

        function test_add_a_computer_of_another_type() {
            var dialog = addForm(both);
            verify(!over("formNoTypes").visible);
            mouseClick(over("formType-vnc"));
            compare(dialog.through, "a");
            compare(over("formField-port").text, "5900");
            var host = over("formField-host"), port = over("formField-port");
            compare(host.mapToItem(null, 0, 0).y, port.mapToItem(null, 0, 0).y, "one row");
            verify(host.width > port.width);
            mouseClick(over("formSave"));
            compare(over("formError").text, "Enter a name for the computer");
            over("formName").text = "NAS";
            mouseClick(over("formSave"));
            compare(over("formError").text, "Address is required");
            host.text = " 10.0.0.5 ";
            port.text = "70000";
            mouseClick(over("formSave"));
            compare(over("formError").text, "Port must be a number from 1 to 65535");
            compare(lastSaved(), null);
            port.text = "5901";
            over("formField-password").text = " secret ";
            // A poll that says the same leaves the boxes as they are.
            host.input.forceActiveFocus();
            home.putForm({ through: JSON.parse(JSON.stringify(both)) });
            verify(host.input.activeFocus);
            compare(host.text, " 10.0.0.5 ");
            // Another Lunaris computer: what was typed stays.
            dialog.goThrough("b");
            compare(over("formField-host").text, " 10.0.0.5 ");
            mouseClick(over("formSave"));
            compare(lastSaved(), { type: "vnc", through: "b", name: "NAS", values: { host: "10.0.0.5", port: "5901", password: " secret " } });
            home.putForm({ busy: false });
            mouseClick(over("formType-rdp"));
            compare(dialog.through, "a", "only one of them has it");
            var security = over("formChoice-security");
            verify(security.visible && !over("formField-security").visible, "a list to choose from");
            compare(security.displayText, "NLA (recommended)");
            shotAll("form-rdp");
            security.activated(1);
            over("formField-host").text = "10.0.0.6";
            mouseClick(over("formSave"));
            compare(lastSaved(), { type: "rdp", through: "a", name: "NAS", values: { host: "10.0.0.6", port: "3389", security: "tls", resolution: "auto" } });
        }

        function test_a_pin_for_the_other_computer() {
            var dialog = addForm(both);
            mouseClick(over("formType-vnc"));
            over("formName").text = "Den"; over("formField-host").text = "10.0.0.5";
            mouseClick(over("formSave"));
            home.putForm({ busy: false, setup: { message: "Enter this PIN.", code: "4711", failed: "" } });
            wait(50);
            compare(over("formTitle").text, "Setting up Den");
            compare(over("formSetupCode").text, "4711");
            verify(!over("formSave").visible && !over("formScroll").visible);
            shotAll("form-pin");
            home.putForm({ setup: { message: "", code: "", failed: "Pairing was not completed in time" } });
            wait(50);
            compare(over("formError").text, "Pairing was not completed in time");
            mouseClick(over("formAgain"));
            wait(50);
            compare(over("formField-host").text, "10.0.0.5", "as it was filled in");
            verify(over("formSave").visible);
            home.putForm({ done: true });
            tryVerify(function () { return !dialog.visible; });
        }

        function test_change_a_computer_of_another_type() {
            home.put({ role: "admin", hosts: [nas] });
            choose("a/nas-1", "hostMenuEdit");
            var dialog = findChild(view, "computerForm");
            tryVerify(function () { return dialog.opened; });
            compare(home.calls[home.calls.length - 1], ["formOpen", "a/nas-1"]);
            var source = { host_id: "a", host_name: "Office PC", id: "nas-1", name: "NAS", connector: "vnc", connector_name: "VNC", address: "10.0.0.5:5901", values: { host: "10.0.0.5", port: "5901" } };
            home.putForm({ loading: false, through: both, source: source });
            wait(50);
            compare(over("formField-host").text, "10.0.0.5");
            compare(over("formField-password").text, "");
            verify(!over("formType-vnc").visible);
            shotAll("form-edit");
            over("formName").text = "NAS 2";
            over("formField-port").text = "";
            mouseClick(over("formSave"));
            compare(lastSaved(), { name: "NAS 2", values: { host: "10.0.0.5", port: "" } });
            home.putForm({ busy: false, done: true });
            tryVerify(function () { return !dialog.visible; });

            // Its Lunaris computer is away: only its name.
            choose("a/nas-1", "hostMenuEdit");
            tryVerify(function () { return dialog.opened; });
            home.putForm({ loading: false, through: [], source: source });
            wait(50);
            verify(over("formNote").text.indexOf("Only the name can be changed while Office PC is offline.") > 0);
            mouseClick(over("formSave"));
            compare(lastSaved(), { name: "NAS", values: {} });
            home.putForm({ busy: false });
            mouseClick(over("formCancel"));
            tryVerify(function () { return !dialog.visible; });
        }

        function test_delete_a_computer_of_another_type() {
            home.put({ role: "admin", hosts: [nas] });
            choose("a/nas-1", "hostMenuDelete");
            var dialog = findChild(view, "hostCare");
            tryVerify(function () { return dialog.opened; });
            compare(over("careWords").text, "Delete NAS from the list? It is reached through Office PC, which stays.");
            mouseClick(over("careDo"));
            verify(lastAct() !== null);
            compare(home.st.care.id, "a/nas-1");
        }

        function test_the_form_in_a_small_window() {
            frame.width = 360; frame.height = 480;
            var w = root.width, h = root.height;
            root.width = 360; root.height = 480;
            I18n.lang = "vi";
            var dialog = addForm(both);
            dialog.choose("rdp");
            wait(100);
            // (The test's window keeps its size: the dialog is made as narrow.)
            dialog.width = 336; dialog.height = 456;
            wait(100);
            var host = over("formField-host"), port = over("formField-port");
            verify(port.mapToItem(null, 0, 0).y > host.mapToItem(null, 0, 0).y, "a row each");
            over("formField-resolution").input.forceActiveFocus();
            wait(50);
            var scroll = over("formScroll"), at = over("formField-resolution").mapToItem(scroll, 0, 0).y;
            verify(at >= 0 && at + 40 <= scroll.height, "brought into sight");
            shotAll("form-small-vi");
            root.width = w; root.height = h;
        }

        function test_filter_and_sort() {
            var by = function () { var out = []; for (var i = 0; i < grid.count; i++) out.push(grid.model.get(i).name); return out; };
            var grid = findChild(view, "homeGrid"), all = by();
            mouseClick(findChild(view, "homeOrder"));
            tryVerify(function () { return over("homeOrder-name").visible; });
            shotAll("order");
            mouseClick(over("homeOrder-name"));
            compare(by(), all.slice().sort(function (a, b) { return a.localeCompare(b); }));
            view.order = "status";
            var states = []; for (var i = 0; i < grid.count; i++) states.push(grid.model.get(i).status);
            verify(states.lastIndexOf("Online") < states.indexOf("Offline"), states.join());
            view.order = "";
            compare(by(), all);
            mouseClick(findChild(view, "homeOrder"));
            tryVerify(function () { return over("homeState-off").visible; });
            mouseClick(over("homeState-off"));
            verify(grid.count > 0 && grid.count < all.length);
            for (var j = 0; j < grid.count; j++) compare(grid.model.get(j).status, "Offline");
            wait(50);
            shot("offline-only");
            mouseClick(findChild(view, "homeStateChip"));
            compare(by(), all);
        }

        function test_search_filters() {
            type("office");
            compare(ids(), ["a"]);
            shot("search");
            // By address, and by id; the case does not matter.
            view.query = "172.16";
            compare(ids(), ["d"]);
            view.query = "10.0.0.";
            compare(ids(), ["a", "b", "c", "d", "f"]);
            view.query = "E";
            compare(ids(), ["a", "b", "e", "f"]);   // Offic-e, s-e-rver, the id e, R-e-ception
            view.query = "RECEPTION";
            compare(ids(), ["f"]);
            view.query = "  ";
            compare(ids().length, 6);
            // The cross empties the box.
            view.query = "mac";
            press("homeSearchClear");
            compare(view.query, "");
            compare(ids().length, 6);
        }

        function test_favourites_and_recent() {
            press("homeTabFavourites");
            compare(view.show, "favourites");
            compare(ids(), ["a", "d"]);
            shot("favourites");
            press("homeTabRecent");
            // The one used last comes first.
            compare(ids(), ["b", "e", "a"]);
            shot("recent");
            // The search goes on within the tab.
            view.query = "o";
            compare(ids(), ["e", "a"]);
            view.query = "";
            press("homeTabAll");
            compare(ids(), ["a", "b", "c", "d", "e", "f"]);
        }

        function test_buttons_ask_the_bridge() {
            press("connect-b");
            press("files-a");
            press("wake-c");
            press("star-b");
            press("star-a");
            compare(home.calls, [["connectTo", "b"], ["openFiles", "a"], ["wake", "c"],
                                 ["setFavourite", "b", true], ["setFavourite", "a", false]]);
            // The bridge then says who is a favourite: the star and the count follow.
            var hosts = JSON.parse(JSON.stringify(six));
            hosts[1].favourite = true;
            home.put({ hosts: hosts });
            verify(part("star-b").on);
            compare(findChild(view, "homeTabFavourites").count, 3);
            press("homeRefresh");
            press("homeSignOut");
            compare(home.calls.slice(5), [["refreshHosts"], ["signOut"]]);
        }

        function test_offline_cannot_connect() {
            verify(!part("connect-c").enabled);
            verify(!part("files-c").enabled);
            verify(part("wake-c").visible);
            // Offline without Wake-on-LAN: no Wake button; online: none either.
            verify(!part("wake-e").visible);
            verify(!part("wake-a").visible);
            verify(part("connect-a").enabled);
            verify(part("connect-b").enabled);
            mouseClick(part("connect-c"));
            mouseDoubleClickSequence(part("host-c"), 20, 60);
            compare(home.calls, []);
        }

        function test_double_click_connects() {
            // On the card itself, away from its buttons.
            mouseDoubleClickSequence(part("host-d"), 150, 62);
            compare(home.calls, [["connectTo", "d"]]);
            verify(part("host-d").current);
        }

        function test_keys() {
            mouseClick(part("host-a"), 150, 62);
            verify(grid().activeFocus);
            compare(grid().currentIndex, 0);
            keyClick(Qt.Key_Right);
            compare(grid().currentIndex, 1);
            keyClick(Qt.Key_Down);
            compare(grid().currentIndex, 4);
            keyClick(Qt.Key_Left);
            compare(grid().currentIndex, 3);
            shot("keys");
            keyClick(Qt.Key_Return);
            compare(home.calls, [["connectTo", "d"]]);
            // Enter on a computer that is off does nothing.
            keyClick(Qt.Key_Right);
            keyClick(Qt.Key_Return);
            compare(home.calls.length, 1);
            // Typing goes to the search box.
            keyClick("m");
            keyClick("a");
            keyClick("c");
            compare(view.query, "mac");
            verify(findChild(view, "homeSearch").input.activeFocus);
            compare(ids(), ["d"]);
            // Enter with one computer left connects to it.
            keyClick(Qt.Key_Return);
            compare(home.calls, [["connectTo", "d"], ["connectTo", "d"]]);
            // Escape empties the box; Down goes into the cards.
            keyClick(Qt.Key_Escape);
            compare(view.query, "");
            keyClick(Qt.Key_Down);
            verify(grid().activeFocus);
        }

        function test_refresh_keeps_the_place() {
            mouseClick(part("host-e"), 150, 62);
            compare(grid().currentIndex, 4);
            var card = part("host-e");
            // The same computers again, one changed: the cards stay, and the chosen one.
            var hosts = JSON.parse(JSON.stringify(six));
            hosts[4].status = "Online";
            home.put({ hosts: hosts, hostsLoading: true });
            compare(grid().currentIndex, 4);
            verify(part("host-e") === card);
            compare(part("status-e").text, "Online");
            verify(part("connect-e").enabled);
            // Loading: a line under the header, the list as it was.
            verify(findChild(view, "homeLoading").visible);
            compare(cardItems().length, 6);
            shot("loading");
            // One computer gone: the chosen one is still chosen.
            hosts.splice(0, 1);
            home.put({ hosts: hosts, hostsLoading: false });
            compare(ids(), ["b", "c", "d", "e", "f"]);
            compare(grid().currentIndex, 3);
        }

        function test_empty_states() {
            var empty = findChild(view, "homeEmpty");
            var title = findChild(view, "homeEmptyTitle");
            var hint = findChild(view, "homeEmptyHint");
            // Nothing matches the search.
            view.query = "zzz";
            compare(ids(), []);
            verify(empty.visible);
            compare(empty.kind, "search");
            compare(title.text, "No computer matches");
            shot("empty-search");
            press("homeEmptyClear");
            compare(view.query, "");
            verify(!empty.visible);
            // No favourites, none used.
            var hosts = JSON.parse(JSON.stringify(six));
            for (var i = 0; i < hosts.length; i++) { hosts[i].favourite = false; hosts[i].lastUsed = 0; }
            home.put({ hosts: hosts });
            press("homeTabFavourites");
            compare(empty.kind, "favourites");
            compare(title.text, "No favourites yet");
            verify(hint.text.indexOf("star") > 0);
            shot("empty-favourites");
            press("homeTabRecent");
            compare(empty.kind, "recent");
            compare(title.text, "No computer used yet");
            shot("empty-recent");
            // No computers on the server: where they come from.
            home.put({ hosts: [] });
            compare(empty.kind, "none");
            compare(title.text, "No computers yet");
            verify(hint.text.indexOf("web page") > 0);
            verify(!findChild(view, "homeSearch").visible);
            shot("empty-none");
            // The first load.
            home.put({ hosts: [], hostsLoading: true });
            compare(empty.kind, "loading");
            compare(title.text, "Loading computers…");
            verify(findChild(view, "homeLoading").visible);
            shot("empty-loading");
        }

        function test_error_and_retry() {
            home.put({ hostsError: "The server did not answer." });
            var box = findChild(view, "homeError");
            verify(box.visible);
            var text = findChild(view, "homeErrorText");
            compare(text.text, "The server did not answer.");
            verify(Qt.colorEqual(text.color, Theme.danger));
            // The list shown before stays.
            compare(cardItems().length, 6);
            shot("error");
            press("homeRetry");
            compare(home.calls, [["refreshHosts"]]);
            // Nothing loaded at all: the error alone, no second sentence.
            home.put({ hosts: [], hostsError: "The server did not answer." });
            verify(box.visible);
            verify(!findChild(view, "homeEmpty").visible);
            shot("error-no-list");
            home.put({ hosts: six, hostsError: "" });
            verify(!box.visible);
        }

        function many(n) {
            var hosts = [];
            for (var i = 0; i < n; i++) {
                hosts.push({ id: "h" + i, name: "Computer " + (i + 1), status: i % 5 === 0 ? "Offline" : i % 7 === 0 ? "Busy" : "Online",
                             os: ["windows", "linux", "macos"][i % 3], version: "0.11.0", addresses: ["10.1." + Math.floor(i / 250) + "." + (i % 250 + 1)],
                             favourite: i % 10 === 0, lastUsed: i % 4 === 0 ? 1000 + i : 0, canWake: i % 2 === 0, needsApproval: false });
            }
            return hosts;
        }

        function test_two_hundred_computers() {
            home.put({ hosts: many(200) });
            compare(grid().count, 200);
            compare(findChild(view, "homeTabAll").count, 200);
            wait(100);
            // Only the cards in view and a few rows around them exist.
            var made = cardItems().length;
            verify(made >= 9, "cards made: " + made);
            verify(made <= 40, "cards made: " + made);
            shot("200");
            // The end of the list is reached, with as few cards.
            grid().positionViewAtEnd();
            wait(100);
            verify(cardItems().length <= 40, "cards made at the end: " + cardItems().length);
            compare(part("name-h199").text, "Computer 200");
            verify(inside(part("host-h199"), grid()));
            shot("200-end");
            // A key moves through them and the view follows.
            grid().positionViewAtBeginning();
            mouseClick(part("host-h0"), 150, 62);
            for (var i = 0; i < 30; i++) keyClick(Qt.Key_Down);
            compare(grid().currentIndex, 90);
            tryVerify(function () { return inside(part("host-h90"), grid()); });
            // 1000 are no heavier.
            home.put({ hosts: many(1000) });
            wait(100);
            verify(cardItems().length <= 40);
        }

        function test_small_window() {
            frame.width = 360;
            frame.height = 480;
            wait(150);
            verify(view.compact);
            compare(grid().columns, 1);
            // The header and the tabs fit.
            var names = ["homeServer", "homeRefresh", "homeSignOut", "homeSearch", "homeTabAll", "homeTabFavourites", "homeTabRecent"];
            for (var i = 0; i < names.length; i++) {
                var item = findChild(view, names[i]);
                verify(item.visible, names[i]);
                verify(inside(item, view), names[i] + " is inside the window");
            }
            verify(!findChild(view, "homeServer").truncated);
            // Each card that is made is as wide as the list allows, and its
            // parts are inside it, none over another.
            var cells = cardItems();
            verify(cells.length >= 2);
            for (var c = 0; c < cells.length; c++) {
                var id = cells[c].hostId;
                var card = part("host-" + id);
                verify(card.mapToItem(view, 0, 0).x >= 0 && card.mapToItem(view, card.width, 0).x <= 360, "card " + id);
                var parts = ["name-", "status-", "address-", "star-", "more-", "connect-", "ways-", "files-", "wake-"];
                for (var p = 0; p < parts.length; p++) {
                    var it = part(parts[p] + id);
                    if (it.visible) verify(inside(it, card), parts[p] + id + " is inside its card");
                }
                verify(!part("name-" + id).truncated, "name of " + id);
                verify(!part("address-" + id).truncated, "address of " + id);
                var files = part("files-" + id);
                var wake = part("wake-" + id);
                if (wake.visible) verify(files.mapToItem(card, files.width, 0).x <= wake.mapToItem(card, 0, 0).x, "Files and Wake of " + id);
            }
            shot("small");
            // The offline computer with its Wake button, scrolled to.
            grid().positionViewAtIndex(2, GridView.Beginning);
            shot("small-wake");
            I18n.lang = "vi";
            wait(100);
            for (var k = 0; k < names.length; k++)
                verify(inside(findChild(view, names[k]), view), names[k] + " is inside the window (vi)");
            shot("small-vi");
            I18n.lang = "en";
            // An error and a search with no match, in the same room.
            home.put({ hostsError: "The server did not answer. Check the network of this computer, then try again." });
            view.query = "zzz";
            wait(100);
            verify(inside(findChild(view, "homeRetry"), view));
            verify(inside(findChild(view, "homeEmptyClear"), view));
            shot("small-error-empty");
        }

        function test_a_sentence_is_shown_until_dismissed() {
            verify(!findChild(view, "homeNotice").visible);
            // Something failed (a computer that could not be opened).
            home.put({ error: "This computer is offline." });
            wait(50);
            var line = findChild(view, "homeNotice");
            verify(line.visible);
            verify(line.failed);
            compare(findChild(view, "homeNoticeText").text, "This computer is offline.");
            shot("error-line");
            press("homeNoticeClose");
            compare(home.calls, [["dismiss"]]);
            verify(!line.visible);
            // Something was done: the wake-up, with the computers it went through.
            home.put({ notice: "Wake-up sent (also through Office PC, NAS). It can take a minute to come online." });
            wait(50);
            verify(line.visible);
            verify(!line.failed);
            I18n.lang = "vi";
            compare(findChild(view, "homeNoticeText").text, "Đã gửi lệnh bật máy (kèm qua Office PC, NAS). Máy có thể mất khoảng một phút để online.");
            shot("notice-line-vi");
            // In a small window the sentence wraps inside it.
            I18n.lang = "en";
            frame.width = 360;
            frame.height = 480;
            wait(100);
            verify(inside(findChild(view, "homeNoticeText"), view));
            verify(inside(findChild(view, "homeNoticeClose"), view));
        }

        function test_the_card_being_opened_says_so() {
            compare(part("connect-b").text, "Connect");
            home.put({ connecting: "b" });
            wait(50);
            compare(part("connect-b").text, "Connecting…");
            compare(part("connect-a").text, "Connect");
            // Nothing else is opened meanwhile.
            verify(!part("connect-a").enabled);
            verify(!part("files-a").enabled);
            mouseDoubleClickSequence(part("host-d"), 150, 62);
            compare(home.calls, []);
            shot("connecting");
            home.put({ connecting: "" });
            wait(50);
            compare(part("connect-b").text, "Connect");
            verify(part("connect-a").enabled);
        }

        function test_large_window() {
            frame.width = 1600;
            frame.height = 900;
            home.put({ hosts: many(40) });
            wait(150);
            compare(grid().columns, 5);
            shot("large");
        }
    }
}
