import QtQuick
import QtTest
import "../../../client-qml/qml"

// Pictures of the app, off screen: main.qml itself with the stand-ins of
// client-qml/tests/offscreen/stubs and sample computers. A chapter is an
// Item with a Shots { chapter: "..."; function test_...() { ... shot("name"); } }.
TestCase {
    id: kit
    name: "Pictures"
    when: windowShown

    required property string chapter
    readonly property string lang: Qt.locale().name.indexOf("vi") === 0 ? "vi" : "en"
    readonly property string outDir: String(Qt.resolvedUrl("../out")).replace(/^file:\/\//, "")
    /// Signed in to a server, with its computers (false: IDs only).
    property bool signedIn: true
    property var app: null
    property var home: null
    property var marks: []
    property Component markComponent: Component {
        Rectangle {
            property int number: 0
            width: 22; height: 22; radius: 11; z: 100000
            color: "#f59e0b"; border.color: "#111"; border.width: 2
            Text { anchors.centerIn: parent; text: parent.number; color: "#111"; font.bold: true; font.pixelSize: 13 }
        }
    }
    property Component screenComponent: Component {
        Image { anchors.fill: parent; fillMode: Image.PreserveAspectCrop; smooth: true; mipmap: true }
    }

    readonly property var computers: [
        { id: "a", name: "Office PC", status: "Online", os: "windows", addresses: ["192.168.1.20"], favourite: true, lastUsed: 5 },
        { id: "b", name: "Studio Mac", status: "Online", os: "macos", addresses: ["192.168.1.31"], favourite: true, lastUsed: 4 },
        { id: "c", name: "Web server", status: "Online", os: "linux", addresses: ["10.0.0.3"], favourite: false, lastUsed: 3 },
        { id: "d", name: "Living room", status: "Offline", os: "windows", addresses: ["192.168.1.44"], favourite: false, lastUsed: 0, canWake: true },
        { id: "e", name: "Laptop", status: "Online", os: "linux", addresses: ["192.168.1.52"], favourite: false, lastUsed: 0 },
        { id: "f", name: "Reception", status: "Online", os: "windows", addresses: ["192.168.1.60"], favourite: false, lastUsed: 0 }
    ]

    function init() {
        I18n.lang = lang;
        var component = Qt.createComponent("../../../client-qml/qml/main.qml");
        compare(component.status, Component.Ready, component.errorString());
        app = component.createObject(null);
        size(1280, 600);
        home = findChild(app, "home");
        home.seenOf = { a: seen("work"), b: seen("design"), c: seen("server") };
        if (signedIn) home.put({ server: "https://desk.example", signedIn: true, username: "alice", role: "admin",
            hosts: computers.map(function (c) { return Object.assign({ version: "0.13.2", canWake: false, needsApproval: false }, c); }) });
        home.putHere({ agent: "here", enabled: true, online: true, id: "482 913 067 251", guests: true, chosen: false, clipboard: true,
            files: true, askNew: true, anyAccount: false, accountList: [], blocked: [] });
        home.putMachine({ known: true, running: true, connected: signedIn, joined: signedIn, leaving: false, autostart: true, name: "Office PC",
            server: signedIn ? "https://desk.example/" : "", version: "0.13.2", people: [], busy: "", said: "", bad: false, about: "", link: "", codeNeeded: false,
            update: { latest: "0.13.2", newer: false, how: "deb", page: "" }, checking: false,
            ownServer: { installed: false, canSetUp: true, is: "", page: "", answers: false, setup: false } });
        findChild(app, "homeView").look_();
        wait(200);
    }
    function cleanup() { unmark(); if (app) app.destroy(); app = null; }

    function size(w, h) { app.width = w; app.height = h; }
    function screenOf(name) { return "file://" + outDir + "/screen-" + name + ".png"; }
    function seen(name) { return { picture: screenOf(name), screens: 1 }; }
    /// An item of the app by its objectName (menus and dialogs included).
    function part(name) {
        var p = findChild(app, name) || findChild(app.contentItem, name) || findChild(app.contentItem.parent, name);
        verify(p !== null, name);
        return p;
    }
    /// "connect", "here" (This computer), "settings".
    function page(id) { mouseClick(findChild(part("navBar"), "nav-" + id)); wait(200); }
    /// Opens a computer in a tab, with a sample screen ("work", "design",
    /// "server") as its picture; gives its SessionView.
    function session(number, name, screen) {
        home.tabsAsked = JSON.stringify([{ session: number, name: name }]);
        tryCompare(home, "tabsAsked", "");
        var view = part("tabs").views[number];
        var made = screenComponent.createObject(videoOf(view), { source: screenOf(screen) });
        tryCompare(made, "status", Image.Ready);
        return view;
    }
    function videoOf(item) {
        if (item.videoSink !== undefined && item.sourceRect !== undefined) return item;
        for (var i = 0; i < item.children.length; i++) {
            var v = videoOf(item.children[i]);
            if (v) return v;
        }
        return null;
    }
    /// Numbered marks on items: mark([part("a"), part("b")]).
    function mark(items) {
        unmark();
        var over = app.contentItem.parent || app.contentItem;
        marks = items.map(function (it, i) {
            var at = it.mapToItem(over, 0, 0);
            return markComponent.createObject(over, { number: i + 1, x: Math.max(2, at.x - 11), y: Math.max(2, at.y - 11) });
        });
    }
    function unmark() { marks.forEach(function (m) { m.destroy(); }); marks = []; }
    /// Saves <chapter>-<name>-<lang>: the whole window (popups included) or one item.
    function shot(name, item) {
        wait(500);
        grabImage(item || app.contentItem.parent || app.contentItem).save(outDir + "/" + chapter + "-" + name + "-" + lang + ".png");
        console.log("picture", name, lang);
    }
}
