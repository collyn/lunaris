import QtQuick

// The computers open as tabs of the window: the strip along its top (the
// home first) and a SessionView for each. A tab behind stays connected.
//
// A view is made once for each session number and used again for the next
// tab with that number: what draws the picture lives on the window's
// render thread, and is not taken from under it.
Item {
    id: tabs
    required property var win
    /// The window is full screen: no strip.
    property bool full: false
    readonly property int count: list.count
    /// The session shown, null for the home.
    property var currentView: null
    readonly property int stripHeight: count > 0 && !full ? strip.height : 0
    signal homeShown()
    signal asked()
    signal tabEnded(int session, string message)

    /// The views made so far, by session number.
    property var views: ({})
    ListModel { id: list }

    function indexOf(session) {
        for (var i = 0; i < list.count; i++) if (list.get(i).session === session) return i;
        return -1;
    }
    function viewAt(index) { return views[list.get(index).session]; }

    /// What the app asks for (HomeBridge.takeTabs): a computer to open, or
    /// a tab to bring forward.
    function take(json) {
        if (json === "") return;
        var asks = [];
        try { asks = JSON.parse(json); } catch (e) { return; }
        for (var i = 0; i < asks.length; i++) {
            if (indexOf(asks[i].session) === -1) open(asks[i].session, asks[i].name);
            else show(asks[i].session);
        }
        if (asks.length > 0) asked();
    }
    function open(session, name) {
        var view = views[session];
        if (!view) {
            view = viewComponent.createObject(stage, { session: session, win: tabs.win, front: false });
            views[session] = view;
        }
        list.append({ session: session, name: name });
        view.title = name;
        show(session);
        view.begin();
    }
    function show(session) { currentView = views[session]; }
    function home() {
        if (currentView === null) return;
        currentView = null;
        homeShown();
    }
    /// The tab goes; `message` says why when it was not closed here.
    function gone(session, message) {
        var at = indexOf(session);
        if (at === -1) return;
        var view = views[session];
        list.remove(at);
        // What went wrong is told on the home.
        if (currentView === view) {
            if (message !== "" || list.count === 0) home();
            else currentView = viewAt(Math.min(at, list.count - 1));
        }
        view.rest();
        tabEnded(session, message);
    }

    Component {
        id: viewComponent
        SessionView {
            id: one
            anchors.fill: parent
            // Given at the start, then its own to say.
            Binding on front { value: tabs.currentView === one }
            onEnded: (message) => tabs.gone(one.session, message)
        }
    }

    Item {
        id: stage
        anchors.fill: parent
        anchors.topMargin: tabs.stripHeight
    }

    Rectangle {
        id: strip
        objectName: "tabStrip"
        visible: tabs.stripHeight > 0
        width: parent.width
        height: 40
        color: Theme.bg
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }

        // The strip's empty part moves the window, as a title bar's does.
        DragHandler { target: null; onActiveChanged: if (active) tabs.win.startSystemMove() }

        // Round at the top only. (`topLeftRadius` is from Qt 6.7, and Ubuntu
        // 24.04 has 6.4: the app would not start.)
        component Rounded: Item {
            property color color: "transparent"
            clip: true
            Rectangle { width: parent.width; height: parent.height + 8; radius: 8; color: parent.color }
        }

        Rounded {
            id: homeTab
            objectName: "tabHome"
            readonly property bool current: tabs.currentView === null
            x: 8; y: 5
            width: 40; height: strip.height - 5
            color: current ? Theme.surface : homeArea.containsMouse ? Theme.surface3 : "transparent"
            BrandMark { anchors.centerIn: parent; size: 16 }
            MouseArea { id: homeArea; anchors.fill: parent; hoverEnabled: true; onClicked: tabs.home() }
            Accessible.role: Accessible.PageTab
            Accessible.name: I18n.t("Connect")
            Accessible.onPressAction: tabs.home()
        }

        ListView {
            id: row
            objectName: "tabRow"
            anchors { left: homeTab.right; right: parent.right; top: parent.top; bottom: parent.bottom; leftMargin: 4; rightMargin: 8; topMargin: 5 }
            orientation: ListView.Horizontal
            interactive: false
            clip: true
            spacing: 2
            model: list
            moveDisplaced: Transition { NumberAnimation { properties: "x"; duration: 120 } }
            // All fit: narrower as there are more.
            readonly property real tabWidth: Math.max(48, Math.min(220, (width - spacing * count) / Math.max(1, count)))
            delegate: Item {
                id: slot
                required property int index
                required property int session
                required property string name
                readonly property var shows: tabs.views[session]
                readonly property bool current: tabs.currentView === shows
                objectName: "tab-" + session
                width: row.tabWidth
                height: row.height
                z: grip.drag.active ? 2 : 1
                Accessible.role: Accessible.PageTab
                Accessible.name: name
                Accessible.onPressAction: tabs.show(session)

                Rounded {
                    id: face
                    width: slot.width; height: slot.height
                    color: slot.current || grip.drag.active ? Theme.surface : grip.containsMouse || closer.containsMouse ? Theme.surface3 : "transparent"
                    MouseArea {
                        id: grip
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                        drag.target: face
                        drag.axis: Drag.XAxis
                        onPressed: (mouse) => { if (mouse.button === Qt.LeftButton) tabs.show(slot.session); }
                        onClicked: (mouse) => { if (mouse.button === Qt.MiddleButton) slot.shows.leaveStream(""); }
                        onPositionChanged: {
                            if (!drag.active) return;
                            // Past the middle of the next one: in its place.
                            var by = Math.round(face.x / (row.tabWidth + row.spacing));
                            var to = Math.max(0, Math.min(row.count - 1, slot.index + by));
                            if (to === slot.index) return;
                            var moved = (to - slot.index) * (row.tabWidth + row.spacing);
                            list.move(slot.index, to, 1);
                            face.x -= moved;
                        }
                        onReleased: face.x = 0
                        onCanceled: face.x = 0
                    }
                    Rectangle {
                        id: dot
                        x: 12
                        anchors.verticalCenter: parent.verticalCenter
                        width: 8; height: 8; radius: 4
                        // Its picture is there; until then it is connecting.
                        color: slot.shows && slot.shows.appPicture ? Theme.success : Theme.warning
                    }
                    Text {
                        anchors { left: dot.right; leftMargin: 8; right: closer.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
                        visible: slot.width >= 76
                        textFormat: Text.PlainText
                        text: slot.name
                        color: slot.current ? Theme.textStrong : Theme.textMuted
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }
                    MouseArea {
                        id: closer
                        objectName: "tabClose-" + slot.session
                        anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                        width: 22; height: 22
                        hoverEnabled: true
                        onClicked: slot.shows.leaveStream("")
                        Rectangle { anchors.fill: parent; radius: 6; color: closer.containsMouse ? Theme.border : "transparent" }
                        Icon { anchors.centerIn: parent; name: "close"; size: 13; color: Theme.textMuted }
                        Accessible.role: Accessible.Button
                        Accessible.name: I18n.t("Close")
                        Accessible.onPressAction: slot.shows.leaveStream("")
                    }
                }
            }
        }
    }
}
