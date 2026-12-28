import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes

// The computers of the home window (in IdHome.qml): the ones used by their
// ID, then the signed-in account's, like the web page's Device Directory
// (web/src/App.tsx). `home` is the HomeBridge; its state is read again each
// time it says `changed()`.
//
// Search (name, address or id), All computers / Favourites / Recent, and a
// card for each computer: Connect, Files, Wake, a star. Arrow keys move
// between the cards, Enter connects, typing goes to the search box.
FocusScope {
    id: view

    /// The HomeBridge (com.lunaris.client), or its stand-in in a test.
    property var home: null

    // ---- What the bridge said last ----
    property string server: ""
    property string username: ""
    property bool signedIn: false
    property var hosts: []
    property bool hostsLoading: false
    property string hostsError: ""
    /// A sentence for the person: something failed (a computer that could
    /// not be opened, a stream that ended with an error)…
    property string error: ""
    /// …or was done (a wake-up sent).
    property string notice: ""
    /// The computers with a window of their own now.
    property var open: []
    /// The id of the computer being opened, "" for none.
    property string connecting: ""

    /// The bridge made the computer `id` the one whose files are opened:
    /// the window shows the file manager.
    signal filesOpened(string id)
    /// A computer used by its ID: to be opened, or its menu at `item`.
    signal idAsked(string id)
    signal idMenuAsked(string id, var item)
    signal signInAsked()
    /// The card `y`..`y + size` of this item was reached with the keys.
    signal reached(real y, real size)

    /// Part of a page that scrolls: as tall as all its cards.
    property bool flat: false
    /// The page around it says what went wrong.
    property bool quiet: false
    implicitHeight: column.implicitHeight

    /// The computer `id` in the server's web page (web/src/linkParams.ts).
    function webLink(id) {
        if (/^\d{12}$/.test(id)) return "https://app.lunadesk.net/remote#id=" + id;
        return /^https?:\/\//.test(server) ? server + "/#open=" + encodeURIComponent(id) : "";
    }
    property var openLink: function (link) { if (link !== "") Qt.openUrlExternally(link); }

    /// "all" | "favourites" | "recent"
    property string show: "all"
    property alias query: search.text
    readonly property int favouriteCount: countOf(function (h) { return !!h.favourite; })
    readonly property int recentCount: countOf(function (h) { return h.lastUsed > 0; })
    /// How many cards are listed now (after the tab and the search).
    readonly property alias shownCount: cards.count
    /// Little room: one column, shorter labels.
    readonly property bool compact: width < 520
    property int margin: compact ? 12 : 20

    function countOf(test) {
        var n = 0;
        for (var i = 0; i < hosts.length; i++) if (test(hosts[i])) n++;
        return n;
    }

    /// Reads the bridge's state again.
    function reload() {
        var s = null;
        try { s = home ? JSON.parse(home.state()) : null; } catch (e) { s = null; }
        s = s || {};
        server = String(s.server || "");
        username = String(s.username || "");
        signedIn = s.signedIn === true;
        hostsLoading = !!s.hostsLoading;
        hostsError = String(s.hostsError || "");
        error = String(s.error || "");
        notice = String(s.notice || "");
        connecting = String(s.connecting || "");
        open = Array.isArray(s.open) ? s.open : [];
        var known = ((s.id || {}).recent || []).map(function (c) {
            return { id: c.id, name: c.name || c.shown, addresses: c.name ? [c.shown] : [], lastUsed: c.lastUsed, byId: true };
        });
        hosts = known.concat(Array.isArray(s.hosts) ? s.hosts.filter(function (h) { return h && h.id !== undefined && h.id !== ""; }) : []);
        relist();
    }

    /// The computers the tab and the search leave, in the order shown.
    function listed() {
        var q = query.trim().toLowerCase();
        var out = [];
        for (var i = 0; i < hosts.length; i++) {
            var h = hosts[i];
            if (show === "favourites" && !h.favourite) continue;
            if (show === "recent" && !(h.lastUsed > 0)) continue;
            if (q !== "") {
                // An ID is found with and without its spaces.
                if (h.byId && /^[\d\s]+$/.test(q) && String(h.id).indexOf(q.replace(/\s/g, "")) >= 0) { out.push(h); continue; }
                var hay = [String(h.name || ""), String(h.id), String(h.kind || ""), String(h.via || "")].concat(Array.isArray(h.addresses) ? h.addresses : []);
                var hit = false;
                for (var k = 0; k < hay.length && !hit; k++) hit = String(hay[k]).toLowerCase().indexOf(q) >= 0;
                if (!hit) continue;
            }
            out.push(h);
        }
        // Recent: the one used last comes first (the server's order otherwise).
        if (show === "recent") out.sort(function (a, b) { return b.lastUsed - a.lastUsed; });
        return out;
    }

    function row(h) {
        var addresses = Array.isArray(h.addresses) ? h.addresses : [];
        return {
            hostId: String(h.id),
            name: String(h.name || h.id),
            // Whether an ID answers is known when it is called.
            byId: h.byId === true,
            status: h.byId ? "" : String(h.status || "Offline"),
            os: String(h.os || ""),
            address: addresses.length > 0 ? String(addresses[0]) : "",
            moreAddresses: Math.max(0, addresses.length - 1),
            favourite: !!h.favourite,
            canWake: !!h.canWake,
            kind: h.byId ? I18n.t("By ID") : String(h.kind || ""),
            via: String(h.via || ""),
            canFiles: h.canFiles !== false,
            opened: open.indexOf(String(h.id)) >= 0,
            opening: connecting !== "" && String(h.id) === connecting
        };
    }

    /// Brings the cards in line with `listed()`. The same computers in the
    /// same order are changed in place, so a refresh neither moves the list
    /// nor makes its cards again.
    function relist() {
        var list = listed();
        var same = list.length === cards.count;
        for (var i = 0; same && i < list.length; i++) same = cards.get(i).hostId === String(list[i].id);
        if (same) {
            for (var j = 0; j < list.length; j++) cards.set(j, row(list[j]));
            return;
        }
        // The first card is the chosen one by itself: a computer added
        // before it (used by its ID just now) is then the first.
        var chosen = grid.currentIndex > 0 || grid.activeFocus;
        var current = chosen && grid.currentIndex >= 0 && grid.currentIndex < cards.count ? cards.get(grid.currentIndex).hostId : "";
        cards.clear();
        var at = 0;
        for (var n = 0; n < list.length; n++) {
            cards.append(row(list[n]));
            if (String(list[n].id) === current) at = n;
        }
        grid.currentIndex = cards.count > 0 ? at : -1;
        if (current === "" || at === 0) grid.positionViewAtBeginning();
    }

    function connectTo(id) {
        if (!home || connecting !== "") return;
        if (/^\d{12}$/.test(id)) idAsked(id); else home.connectTo(id);
    }
    function osName(os) { return os === "windows" ? "Windows" : os === "linux" ? "Linux" : os === "macos" ? "macOS" : ""; }
    function statusColor(status) { return status === "Online" ? Theme.success : status === "Busy" ? Theme.warning : Theme.textSubtle; }
    /// The server without its scheme: "https://host:8443/" reads "host:8443".
    function serverName(address) { return address.replace(/^[a-z]+:\/\//i, "").replace(/\/+$/, ""); }

    onHomeChanged: reload()
    onShowChanged: relist()
    onQueryChanged: relist()
    Component.onCompleted: reload()
    Connections {
        target: view.home
        ignoreUnknownSignals: true
        function onChanged() { view.reload(); }
    }

    // A key no card or box took: what is typed goes to the search box.
    Keys.onPressed: function (event) {
        if (search.input.activeFocus) return;
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
        if (event.key === Qt.Key_Escape && search.text !== "") {
            search.text = "";
            event.accepted = true;
        } else if (event.text.length === 1 && event.text.trim() !== "" && event.text.charCodeAt(0) > 32
                   && event.text.charCodeAt(0) !== 127) {
            search.input.forceActiveFocus();
            search.text += event.text;
            search.input.cursorPosition = search.text.length;
            event.accepted = true;
        }
    }

    ListModel { id: cards }

    Rectangle { anchors.fill: parent; color: Theme.bg }

    ColumnLayout {
        id: column
        anchors.fill: parent
        spacing: 0

        // ---- The server and the account ----
        Item {
            Layout.fillWidth: true
            implicitHeight: 48
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: view.margin
                anchors.rightMargin: view.margin
                spacing: 8
                Text { text: I18n.t("Computers"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold }
                Text {
                    objectName: "homeServer"
                    visible: view.signedIn
                    Layout.fillWidth: true
                    Layout.leftMargin: 4
                    horizontalAlignment: Text.AlignRight
                    text: view.serverName(view.server)
                    color: Theme.textMuted
                    font.pixelSize: 13
                    elide: Text.ElideMiddle
                }
                Text {
                    objectName: "homeAccount"
                    visible: view.signedIn && text !== "" && !view.compact
                    Layout.maximumWidth: 140
                    text: view.username
                    color: Theme.text
                    font.pixelSize: 13
                    elide: Text.ElideRight
                }
                IconButton {
                    objectName: "homeRefresh"
                    visible: view.signedIn
                    iconName: "refresh"
                    tip: I18n.t("Refresh")
                    onClicked: if (view.home) view.home.refreshHosts()
                }
                IconButton {
                    objectName: "homeSignOut"
                    visible: view.signedIn
                    iconName: "logout"
                    tip: I18n.t("Sign out")
                    onClicked: if (view.home) view.home.signOut()
                }
                Item { visible: !view.signedIn; Layout.fillWidth: true }
                SecondaryButton {
                    objectName: "homeSignIn"
                    visible: !view.signedIn
                    implicitHeight: 34
                    text: I18n.t("Sign in to a server")
                    onClicked: view.signInAsked()
                }
            }

            // Loading: a quiet line under the header; the list stays as it is.
            Item {
                objectName: "homeLoading"
                anchors.bottom: parent.bottom
                width: parent.width
                height: 2
                visible: view.hostsLoading
                clip: true
                Accessible.name: I18n.t("Loading computers…")
                Rectangle {
                    id: runner
                    width: Math.max(80, parent.width * 0.3)
                    height: parent.height
                    color: Theme.accent
                    NumberAnimation on x {
                        running: view.hostsLoading && view.visible
                        loops: Animation.Infinite
                        from: -runner.width
                        to: view.width
                        duration: 1400
                    }
                }
            }
        }

        // ---- Search, and which computers ----
        GridLayout {
            Layout.fillWidth: true
            Layout.leftMargin: view.margin
            Layout.rightMargin: view.margin
            Layout.topMargin: 6
            columns: view.width >= 640 ? 2 : 1
            columnSpacing: 12
            rowSpacing: 10
            visible: view.hosts.length > 0

            InputField {
                id: search
                objectName: "homeSearch"
                Layout.fillWidth: true
                Layout.maximumWidth: view.width >= 640 ? 380 : -1
                implicitHeight: 36
                placeholder: I18n.t("Search by name, address or ID")
                input.anchors.leftMargin: 34
                input.anchors.rightMargin: 32
                // Down from the box: into the cards.
                input.Keys.onDownPressed: grid.forceActiveFocus()
                input.Keys.onEscapePressed: function (event) {
                    if (search.text !== "") search.text = ""; else grid.forceActiveFocus();
                }
                // Enter with one computer left: that one.
                onAccepted: {
                    if (cards.count === 1 && cards.get(0).status !== "Offline") view.connectTo(cards.get(0).hostId);
                    else if (cards.count > 0) grid.forceActiveFocus();
                }
                Icon {
                    x: 10
                    anchors.verticalCenter: parent.verticalCenter
                    name: "search"; size: 15; color: Theme.textSubtle
                }
                IconButton {
                    objectName: "homeSearchClear"
                    anchors.right: parent.right
                    anchors.rightMargin: 3
                    anchors.verticalCenter: parent.verticalCenter
                    visible: search.text !== ""
                    iconName: "close"; iconSize: 14
                    tip: I18n.t("Clear search")
                    onClicked: { search.text = ""; search.input.forceActiveFocus(); }
                }
            }

            Row {
                Layout.alignment: view.width >= 640 ? Qt.AlignRight : Qt.AlignLeft
                spacing: 6
                Repeater {
                    // (The labels and counts are read in the tab, so a new
                    // count does not make the tabs again.)
                    model: [
                        { id: "all", name: "homeTabAll" },
                        { id: "favourites", name: "homeTabFavourites" },
                        { id: "recent", name: "homeTabRecent" }
                    ]
                    AbstractButton {
                        id: tab
                        required property var modelData
                        readonly property bool on: view.show === modelData.id
                        readonly property int count: modelData.id === "all" ? view.hosts.length
                            : modelData.id === "favourites" ? view.favouriteCount : view.recentCount
                        readonly property string label: modelData.id === "all" ? (view.compact ? I18n.t("All") : I18n.t("All computers"))
                            : modelData.id === "favourites" ? I18n.t("Favourites") : I18n.t("Recent")
                        objectName: modelData.name
                        hoverEnabled: true
                        implicitHeight: 32
                        leftPadding: 12; rightPadding: 10
                        Accessible.name: label
                        Accessible.checkable: true
                        Accessible.checked: on
                        onClicked: view.show = modelData.id
                        background: Rectangle {
                            radius: 16
                            color: tab.on ? Theme.accentA(0.16) : (tab.hovered ? Theme.surface2 : "transparent")
                            border.width: 1
                            border.color: tab.on ? Theme.accentA(0.5) : Theme.borderStrong
                        }
                        contentItem: Row {
                            spacing: 6
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: tab.label
                                color: tab.on ? Theme.accentFg : Theme.text
                                font.pixelSize: 13
                                font.weight: tab.on ? Font.DemiBold : Font.Medium
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: tab.count
                                color: tab.on ? Theme.accentFg : Theme.textSubtle
                                font.pixelSize: 12
                            }
                        }
                    }
                }
            }
        }

        // ---- A sentence about what was just asked for ----
        Rectangle {
            id: sentence
            objectName: "homeNotice"
            readonly property bool failed: view.error !== "" && !view.quiet
            readonly property color tone: failed ? Theme.danger : Theme.accentFg
            Layout.fillWidth: true
            Layout.leftMargin: view.margin
            Layout.rightMargin: view.margin
            Layout.topMargin: 12
            visible: failed || view.notice !== ""
            implicitHeight: Math.max(sentenceText.implicitHeight + 18, 40)
            radius: Theme.radius
            color: Qt.rgba(tone.r, tone.g, tone.b, 0.08)
            border.width: 1
            border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.4)
            Accessible.role: Accessible.AlertMessage
            Accessible.name: sentenceText.text
            Text {
                id: sentenceText
                objectName: "homeNoticeText"
                anchors.left: parent.left
                anchors.leftMargin: 14
                anchors.right: sentenceClose.left
                anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: I18n.tError(sentence.failed ? view.error : view.notice)
                color: sentence.failed ? Theme.danger : Theme.text
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
            IconButton {
                id: sentenceClose
                objectName: "homeNoticeClose"
                anchors.right: parent.right
                anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                implicitWidth: 30; implicitHeight: 30
                iconName: "close"; iconSize: 14
                tip: I18n.t("Dismiss")
                onClicked: if (view.home) view.home.dismiss()
            }
        }

        // ---- The list could not be loaded ----
        Rectangle {
            objectName: "homeError"
            Layout.fillWidth: true
            Layout.leftMargin: view.margin
            Layout.rightMargin: view.margin
            Layout.topMargin: 12
            visible: view.hostsError !== ""
            implicitHeight: errorRow.implicitHeight + 20
            radius: Theme.radius
            color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.08)
            border.width: 1
            border.color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.4)
            RowLayout {
                id: errorRow
                anchors.fill: parent
                anchors.margins: 10
                anchors.leftMargin: 14
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    Text {
                        Layout.fillWidth: true
                        text: I18n.t("Could not load the computers")
                        color: Theme.danger
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                    }
                    Text {
                        objectName: "homeErrorText"
                        Layout.fillWidth: true
                        text: I18n.t(view.hostsError)
                        color: Theme.danger
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                    }
                }
                SecondaryButton {
                    objectName: "homeRetry"
                    text: I18n.t("Retry")
                    enabled: !view.hostsLoading
                    onClicked: if (view.home) view.home.refreshHosts()
                }
            }
        }

        // ---- The computers ----
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: 6
            implicitHeight: !view.flat ? 0 : cards.count > 0
                ? Math.ceil(cards.count / grid.columns) * grid.cellHeight + grid.topMargin + grid.bottomMargin : empty.implicitHeight + 72

            GridView {
                id: grid
                objectName: "homeGrid"
                anchors.fill: parent
                // The cards keep half a gap around them, so the edges line
                // up with the header.
                anchors.leftMargin: view.margin - 6
                anchors.rightMargin: view.margin - 6
                readonly property int columns: Math.max(1, Math.floor(width / 300))
                cellWidth: Math.floor(width / columns)
                cellHeight: 146
                topMargin: 4
                bottomMargin: view.margin - 6
                clip: !view.flat
                interactive: !view.flat
                focus: true
                onCurrentIndexChanged: if (view.flat && activeFocus && currentItem) view.reached(currentItem.mapToItem(view, 0, 0).y, cellHeight)
                keyNavigationEnabled: true
                boundsBehavior: Flickable.StopAtBounds
                // Only the cards in view (and a row or two around) exist.
                cacheBuffer: cellHeight * 2
                model: cards
                visible: cards.count > 0
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                Accessible.role: Accessible.List
                Accessible.name: I18n.t("Computers")

                Keys.onReturnPressed: activate()
                Keys.onEnterPressed: activate()
                // Up from the first row: back to the search box.
                Keys.onUpPressed: function (event) {
                    if (currentIndex < columns) search.input.forceActiveFocus(); else event.accepted = false;
                }
                function activate() {
                    if (currentIndex < 0 || currentIndex >= cards.count) return;
                    var c = cards.get(currentIndex);
                    if (c.status !== "Offline") view.connectTo(c.hostId);
                }

                delegate: Item {
                    id: cell
                    required property int index
                    required property string hostId
                    required property string name
                    required property string status
                    required property string os
                    required property string address
                    required property int moreAddresses
                    required property bool favourite
                    required property bool canWake
                    required property bool opening
                    required property string kind
                    required property string via
                    required property bool canFiles
                    required property bool opened
                    required property bool byId
                    readonly property bool offline: status === "Offline"
                    readonly property bool current: GridView.isCurrentItem
                    width: grid.cellWidth
                    height: grid.cellHeight

                    Rectangle {
                        id: card
                        objectName: "host-" + cell.hostId
                        readonly property bool current: cell.current
                        anchors.fill: parent
                        anchors.margins: 6
                        radius: Theme.radius
                        color: cardMouse.containsMouse ? Theme.surface2 : Theme.surface
                        border.width: cell.current && grid.activeFocus ? 2 : 1
                        border.color: cell.current && grid.activeFocus ? Theme.accent
                                      : (cardMouse.containsMouse ? Theme.borderStrong : Theme.border)
                        Accessible.role: Accessible.ListItem
                        Accessible.name: cell.byId ? cell.name : cell.name + ", " + I18n.t(cell.status)

                        MouseArea {
                            id: cardMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onPressed: { grid.currentIndex = cell.index; grid.forceActiveFocus(); }
                            onDoubleClicked: if (cell.opened || !cell.offline) view.connectTo(cell.hostId)
                        }

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 14
                            anchors.topMargin: 12
                            anchors.bottomMargin: 12
                            spacing: 0

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                Rectangle {
                                    implicitWidth: 34; implicitHeight: 34
                                    radius: Theme.radiusSm
                                    color: Theme.surface3
                                    opacity: cell.offline ? 0.6 : 1
                                    Icon {
                                        anchors.centerIn: parent
                                        name: "monitor"; size: 18
                                        color: cell.offline ? Theme.textSubtle : Theme.text
                                    }
                                }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2
                                    Text {
                                        objectName: "name-" + cell.hostId
                                        Layout.fillWidth: true
                                        text: cell.name
                                        color: Theme.textStrong
                                        font.pixelSize: 15
                                        font.weight: Font.DemiBold
                                        elide: Text.ElideRight
                                    }
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 6
                                        Rectangle {
                                            visible: !cell.byId
                                            implicitWidth: 8; implicitHeight: 8; radius: 4
                                            color: view.statusColor(cell.status)
                                        }
                                        Text {
                                            objectName: "status-" + cell.hostId
                                            visible: !cell.byId
                                            text: cell.byId ? "" : I18n.t(cell.status)
                                            color: cell.offline ? Theme.textSubtle : Theme.textMuted
                                            font.pixelSize: 12
                                        }
                                        Text {
                                            visible: text !== ""
                                            objectName: "kind-" + cell.hostId
                                            readonly property string what: cell.kind !== "" ? cell.kind : view.osName(cell.os)
                                            text: cell.byId ? what : what !== "" ? "·  " + what : ""
                                            color: Theme.textSubtle
                                            font.pixelSize: 12
                                        }
                                        Item { Layout.fillWidth: true }
                                    }
                                }
                                IconButton {
                                    objectName: "more-" + cell.hostId
                                    visible: cell.byId
                                    Layout.alignment: Qt.AlignTop
                                    iconName: "more"
                                    tip: I18n.t("More")
                                    onClicked: view.idMenuAsked(cell.hostId, this)
                                }
                                AbstractButton {
                                    id: star
                                    visible: !cell.byId
                                    objectName: "star-" + cell.hostId
                                    readonly property bool on: cell.favourite
                                    readonly property string tip: on ? I18n.t("Remove from favourites") : I18n.t("Add to favourites")
                                    Layout.alignment: Qt.AlignTop
                                    implicitWidth: 30; implicitHeight: 30
                                    hoverEnabled: true
                                    Accessible.name: tip
                                    ToolTip.visible: hovered
                                    ToolTip.text: tip
                                    ToolTip.delay: 400
                                    onClicked: if (view.home) view.home.setFavourite(cell.hostId, !cell.favourite)
                                    background: Rectangle {
                                        radius: Theme.radiusSm
                                        color: star.down ? Theme.surface3 : (star.hovered ? Theme.surface3 : "transparent")
                                    }
                                    contentItem: Item {
                                        // A favourite's star is filled.
                                        Shape {
                                            anchors.centerIn: parent
                                            width: 24; height: 24
                                            scale: 17 / 24
                                            layer.enabled: true
                                            layer.samples: 4
                                            ShapePath {
                                                strokeColor: star.on ? Theme.warning : (star.hovered ? Theme.textStrong : Theme.textSubtle)
                                                strokeWidth: 1.8
                                                fillColor: star.on ? Theme.warning : "transparent"
                                                capStyle: ShapePath.RoundCap
                                                joinStyle: ShapePath.RoundJoin
                                                PathSvg { path: "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z" }
                                            }
                                        }
                                    }
                                }
                            }

                            Text {
                                objectName: "address-" + cell.hostId
                                Layout.fillWidth: true
                                Layout.topMargin: 8
                                text: cell.address === "" ? (cell.via !== "" ? I18n.t("Through %1").arg(cell.via) : " ")
                                      : cell.moreAddresses > 0 ? cell.address + "  " + I18n.t("+%1 more").arg(cell.moreAddresses)
                                      : cell.address
                                color: Theme.textMuted
                                font.pixelSize: 12
                                elide: Text.ElideRight
                            }

                            Item { Layout.fillHeight: true }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                PrimaryButton {
                                    objectName: "connect-" + cell.hostId
                                    implicitHeight: 32
                                    leftPadding: 16; rightPadding: 16
                                    text: cell.opened ? I18n.t("Show window") : cell.opening ? I18n.t("Connecting…") : I18n.t("Connect")
                                    enabled: cell.opened || (!cell.offline && view.connecting === "")
                                    onClicked: view.connectTo(cell.hostId)
                                }
                                SecondaryButton {
                                    objectName: "files-" + cell.hostId
                                    implicitHeight: 32
                                    visible: cell.canFiles && !cell.byId
                                    text: I18n.t("Files")
                                    enabled: !cell.offline && view.connecting === ""
                                    onClicked: if (view.home && view.home.openFiles(cell.hostId)) view.filesOpened(cell.hostId)
                                }
                                IconButton {
                                    objectName: "web-" + cell.hostId
                                    implicitWidth: 32; implicitHeight: 32
                                    visible: !cell.offline
                                    iconName: "globe"
                                    tip: I18n.t("Open in the browser")
                                    onClicked: view.openLink(view.webLink(cell.hostId))
                                }
                                Item { Layout.fillWidth: true }
                                SecondaryButton {
                                    objectName: "wake-" + cell.hostId
                                    implicitHeight: 32
                                    visible: cell.offline && cell.canWake
                                    text: I18n.t("Wake")
                                    ToolTip.visible: hovered
                                    ToolTip.text: I18n.t("Turn this computer on (Wake-on-LAN)")
                                    ToolTip.delay: 400
                                    onClicked: if (view.home) view.home.wake(cell.hostId)
                                }
                            }
                        }
                    }
                }
            }

            // ---- Nothing to list: why, in a sentence ----
            ColumnLayout {
                id: empty
                objectName: "homeEmpty"
                // "none" | "loading" | "search" | "favourites" | "recent" | "" (cards are shown)
                readonly property string kind: cards.count > 0 ? ""
                    : view.hosts.length === 0 ? (view.hostsLoading ? "loading" : view.hostsError !== "" ? "error" : "none")
                    : view.query.trim() !== "" ? "search"
                    : view.show === "favourites" ? "favourites"
                    : view.show === "recent" ? "recent" : "none"
                readonly property string title: kind === "loading" ? I18n.t("Loading computers…")
                    : kind === "search" ? I18n.t("No computer matches")
                    : kind === "favourites" ? I18n.t("No favourites yet")
                    : kind === "recent" ? I18n.t("No computer used yet")
                    : kind === "none" ? I18n.t("No computers yet") : ""
                readonly property string hint: kind === "search" ? I18n.t("No computer has that in its name, address or ID.")
                    : kind === "favourites" ? I18n.t("Press the star on a computer to keep it here.")
                    : kind === "recent" ? I18n.t("The computers you connect to are listed here.")
                    : kind === "none" && !view.signedIn ? I18n.t("The computers you connect to are listed here. Does your company have its own server? Sign in to see its computers.")
                    : kind === "none" ? I18n.t("Computers are added on this server's web page; they then appear here.") : ""
                // The error has its own box above: nothing more to say here.
                visible: kind !== "" && kind !== "error"
                anchors.centerIn: parent
                anchors.verticalCenterOffset: -20
                width: Math.min(parent.width - 2 * view.margin, 380)
                spacing: 8
                Rectangle {
                    Layout.alignment: Qt.AlignHCenter
                    implicitWidth: 52; implicitHeight: 52; radius: 26
                    color: Theme.surface2
                    Icon {
                        anchors.centerIn: parent
                        size: 24
                        color: Theme.textSubtle
                        name: empty.kind === "search" ? "search" : empty.kind === "favourites" ? "star"
                              : empty.kind === "recent" ? "clock" : "monitor"
                    }
                }
                Text {
                    objectName: "homeEmptyTitle"
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    text: empty.title
                    color: Theme.textStrong
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                }
                Text {
                    objectName: "homeEmptyHint"
                    Layout.fillWidth: true
                    visible: text !== ""
                    text: empty.hint
                    color: Theme.textMuted
                    font.pixelSize: 13
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                }
                SecondaryButton {
                    objectName: "homeEmptyClear"
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: 6
                    visible: empty.kind === "search"
                    text: I18n.t("Clear search")
                    onClicked: search.text = ""
                }
            }
        }
    }
}
