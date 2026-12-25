import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// File manager for one remote computer (FileZilla/RustDesk-style): this
// computer on the left, the remote one on the right, copy either way (files
// and folders) with the buttons or by dragging entries from one side to the
// other, new folder / rename / delete on both sides, and the transfer queue
// below. Runs on a connection of its own (files.rs), stream or not.
Rectangle {
    id: fm
    objectName: "fileManager"
    color: Theme.bg
    visible: false

    // From files.rs (state_json): connection, remote folder, transfers.
    property var st: ({ connected: false, status: "", error: "", jobs: [] })
    property int seenVersion: -1
    property var places: ({ roots: [], home: "", sep: "/" })
    property var local: ({ path: "", parent: null, entries: [] })
    property string localError: ""
    property bool showHidden: false
    property var localSel: ({})
    property var remoteSel: ({})

    // Entries being dragged from one side to the other, null when none:
    // { from: "local" | "remote", dir: the folder they are in, names: [] }.
    property var carried: null
    // Where the pointer is during that drag (in this item).
    property point carriedPos: Qt.point(0, 0)
    // The side a drop would go to now ("" for none), and the folder row
    // under the pointer there ("" for the folder the side shows). Also set
    // while files from outside the app are held over the remote side.
    property string dropSide: ""
    property string dropName: ""

    readonly property var remote: st.remote || ({ path: "", parent: null, entries: [] })
    readonly property var remoteRoots: (st.hello && st.hello.roots) ? st.hello.roots : []
    readonly property string remoteSep: (st.hello && st.hello.sep) ? st.hello.sep : "/"

    /// Opens for the computer being streamed.
    function openCurrent() {
        if (!bridge.filesOpenCurrent()) return false;
        show();
        return true;
    }
    function show() {
        places = JSON.parse(bridge.filesLocalPlaces());
        if (local.path === "") loadLocal(places.home);
        localSel = ({}); remoteSel = ({});
        seenVersion = -1;
        visible = true;
        forceActiveFocus();
    }
    function close() {
        visible = false;
        // Transfers keep going; the connection closes when nothing is left.
        if (!(st.active > 0)) bridge.filesClose();
    }

    function joinLocal(dir, name) { return (dir.endsWith("/") || dir.endsWith("\\")) ? dir + name : dir + places.sep + name; }
    function joinRemote(dir, name) { return (dir.endsWith("/") || dir.endsWith("\\")) ? dir + name : dir + remoteSep + name; }

    function loadLocal(path) {
        var d = JSON.parse(bridge.filesListLocal(path, showHidden));
        if (d.error) { localError = d.error; return; }
        localError = "";
        local = d;
        localSel = ({});
    }
    function loadRemote(path) { remoteSel = ({}); bridge.filesListRemote(path, showHidden); }

    function sorted(entries) {
        var list = (entries || []).slice();
        list.sort(function (a, b) {
            if (a.dir !== b.dir) return a.dir ? -1 : 1;
            return a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" });
        });
        return list;
    }
    function names(sel) { return Object.keys(sel).filter(function (k) { return sel[k]; }); }
    function human(b) {
        if (b >= 1073741824) return (b / 1073741824).toFixed(1) + " GB";
        if (b >= 1048576) return (b / 1048576).toFixed(1) + " MB";
        if (b >= 1024) return Math.round(b / 1024) + " KB";
        return b + " B";
    }
    function when(s) { return s ? new Date(s * 1000).toLocaleString(Qt.locale(), Locale.ShortFormat) : ""; }

    function upload() {
        var sel = names(localSel);
        if (!sel.length || !remote.path) return;
        bridge.filesUpload(sel.map(function (n) { return joinLocal(local.path, n); }).join("\n"), remote.path);
    }
    function download() {
        var sel = names(remoteSel);
        if (!sel.length || !local.path) return;
        bridge.filesDownload(sel.join("\n"), remote.path, local.path);
    }

    // ---- dragging from one side to the other
    function sidePath(side) { return (side === "local" ? local.path : remote.path) || ""; }
    function canDrop(side) { return !!st.connected && sidePath(side) !== ""; }
    /// The folder a drop on `side` goes into: the one shown, or its folder `name`.
    function dropDir(side, name) {
        var base = sidePath(side);
        if (!name) return base;
        return side === "local" ? joinLocal(base, name) : joinRemote(base, name);
    }
    /// Copies `names` of the folder `dir` on the side `from` to the other
    /// side `to` (into its folder `toName` when given). Nothing happens for
    /// the same side: there is no copy or move inside one computer here.
    function transfer(from, dir, names, to, toName) {
        if (from === to || (to !== "local" && to !== "remote")) return false;
        if (!names || !names.length || !dir || !canDrop(to)) return false;
        if (from === "local")
            bridge.filesUpload(names.map(function (n) { return joinLocal(dir, n); }).join("\n"), dropDir("remote", toName));
        else
            bridge.filesDownload(names.join("\n"), dir, dropDir("local", toName));
        return true;
    }
    function beginDrag(side, names, x, y) {
        if (!names.length || sidePath(side) === "") return;
        carried = { from: side, dir: sidePath(side), names: names };
        // Escape must reach this item, whatever had the keyboard.
        if (!ask.visible) forceActiveFocus();
        moveDrag(x, y);
    }
    function moveDrag(x, y) {
        if (!carried) return;
        carriedPos = Qt.point(x, y);
        var side = "", name = "";
        var panes = [localPane, remotePane];
        for (var i = 0; i < panes.length; i++) {
            var p = panes[i].mapFromItem(fm, x, y);
            if (!panes[i].contains(p)) continue;
            if (panes[i].side !== carried.from && canDrop(panes[i].side)) {
                side = panes[i].side;
                name = panes[i].folderAt(fm, x, y);
            }
        }
        dropSide = side;
        dropName = name;
    }
    function endDrag() {
        var c = carried, side = dropSide, name = dropName;
        cancelDrag();
        // The folder it came from is no longer the one shown: not a drop.
        if (!c || side === "" || c.dir !== sidePath(c.from)) return false;
        return transfer(c.from, c.dir, c.names, side, name);
    }
    function cancelDrag() { carried = null; dropSide = ""; dropName = ""; }
    /// Files from outside the app (the system's file manager) over the remote side.
    function outsideOver(x, y) {
        dropSide = "remote";
        dropName = remotePane.folderAt(fm, x, y);
    }
    function outsideLeft() { if (!carried) { dropSide = ""; dropName = ""; } }
    function outsideDrop(urls) {
        var name = dropName;
        outsideLeft();
        if (!urls || !urls.length || !canDrop("remote")) return false;
        bridge.filesUpload(urls.map(function (u) { return u.toString(); }).join("\n"), dropDir("remote", name));
        return true;
    }
    onVisibleChanged: if (!visible) cancelDrag()

    Timer {
        interval: 120
        repeat: true
        running: fm.visible
        triggeredOnStart: true
        onTriggered: {
            var v = bridge.filesVersion();
            if (v === fm.seenVersion) return;
            fm.seenVersion = v;
            var wasActive = fm.st.active || 0;
            try { fm.st = JSON.parse(bridge.filesState()); } catch (e) {}
            // Downloads finished: show them in the local folder.
            if (wasActive > 0 && !(fm.st.active > 0) && fm.local.path !== "") fm.loadLocal(fm.local.path);
        }
    }

    Keys.onEscapePressed: {
        if (fm.carried) fm.cancelDrag();
        else if (!ask.visible) fm.close();
    }
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: (wheel) => wheel.accepted = true }

    // ---------------- a name prompt / confirmation
    Rectangle {
        id: ask
        property string title: ""
        property string message: ""
        property bool withName: true
        property var done: null
        function prompt(t, initial, cb) { title = t; message = ""; withName = true; nameField.text = initial; done = cb; visible = true; nameField.input.forceActiveFocus(); nameField.input.selectAll(); }
        function confirm(t, msg, cb) { title = t; message = msg; withName = false; done = cb; visible = true; forceActiveFocus(); }
        function finish(ok) { visible = false; if (ok && done) done(nameField.text.trim()); done = null; fm.forceActiveFocus(); }
        visible: false
        anchors.fill: parent
        z: 50
        color: Qt.rgba(0, 0, 0, 0.45)
        Keys.onEscapePressed: ask.finish(false)
        MouseArea { anchors.fill: parent; onClicked: ask.finish(false) }
        Rectangle {
            anchors.centerIn: parent
            width: Math.min(420, parent.width - 32)
            height: askCol.implicitHeight + 40
            radius: Theme.radiusLg
            color: Theme.surface
            border.color: Theme.border
            MouseArea { anchors.fill: parent }
            ColumnLayout {
                id: askCol
                anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                anchors.margins: 20
                spacing: 12
                Text { textFormat: Text.PlainText; text: ask.title; color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.DemiBold; Layout.fillWidth: true; wrapMode: Text.WordWrap }
                Text { textFormat: Text.PlainText; visible: ask.message !== ""; text: ask.message; color: Theme.textMuted; font.pixelSize: 13; Layout.fillWidth: true; wrapMode: Text.WordWrap }
                InputField { id: nameField; visible: ask.withName; Layout.fillWidth: true; onAccepted: ask.finish(true) }
                RowLayout {
                    Layout.alignment: Qt.AlignRight
                    spacing: 8
                    SecondaryButton { text: I18n.t("Cancel"); onClicked: ask.finish(false) }
                    PrimaryButton { text: ask.withName ? I18n.t("OK") : I18n.t("Delete"); onClicked: ask.finish(true) }
                }
            }
        }
    }

    // ---------------- header
    Rectangle {
        id: header
        anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
        height: 56
        color: Theme.surface
        Rectangle { anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom; height: 1; color: Theme.border }
        Row {
            anchors.left: parent.left; anchors.leftMargin: 22
            anchors.verticalCenter: parent.verticalCenter
            spacing: 10
            Text { text: I18n.t("Files"); color: Theme.textStrong; font.pixelSize: 18; font.weight: Font.DemiBold; anchors.verticalCenter: parent.verticalCenter }
            Rectangle {
                visible: (fm.st.host || "") !== ""
                anchors.verticalCenter: parent.verticalCenter
                radius: 10; height: 22; width: hostText.implicitWidth + 16
                color: Theme.surface2; border.color: Theme.border
                Text { textFormat: Text.PlainText; id: hostText; anchors.centerIn: parent; text: fm.st.host || ""; color: Theme.textMuted; font.pixelSize: 12 }
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: fm.st.status ? I18n.t(fm.st.status) : ""
                color: Theme.textMuted; font.pixelSize: 13
            }
        }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 14
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            CheckRow { text: I18n.t("Hidden files"); checked: fm.showHidden; onToggled: { fm.showHidden = checked; fm.loadLocal(fm.local.path); if (fm.remote.path) fm.loadRemote(fm.remote.path); } }
            IconButton { iconName: "close"; tip: I18n.t("Close"); onClicked: fm.close() }
        }
    }

    // ---------------- one side
    component Pane: Rectangle {
        id: pane
        property string title: ""
        // "local" or "remote".
        property string side: ""
        property var listing: ({ path: "", parent: null, entries: [] })
        property var roots: []
        property var sel: ({})
        property string error: ""
        property bool enabledPane: true
        property string emptyText: ""
        signal navigate(string path)
        signal selectionChanged(var sel)
        signal activated(var entry)
        default property alias tools: toolRow.data
        readonly property var rows: fm.sorted(listing.entries)
        property int anchorIndex: -1
        // A drop would go to this side now; `dropRow` is the folder row it
        // would go into ("" for the folder shown).
        readonly property bool dropActive: fm.dropSide === side && side !== ""
        readonly property string dropRow: dropActive ? fm.dropName : ""

        radius: Theme.radius
        color: Theme.surface
        border.color: Theme.border

        function clickRow(i, mods) {
            var name = rows[i].name;
            var s = {};
            if (mods & Qt.ControlModifier) { for (var k in pane.sel) s[k] = pane.sel[k]; s[name] = !s[name]; anchorIndex = i; }
            else if ((mods & Qt.ShiftModifier) && anchorIndex >= 0) { for (var j = Math.min(anchorIndex, i); j <= Math.max(anchorIndex, i); j++) s[rows[j].name] = true; }
            else { s[name] = true; anchorIndex = i; }
            pane.selectionChanged(s);
        }
        /// The row at a point of `item` (-1 for none).
        function rowAt(item, x, y) {
            var p = list.mapFromItem(item, x, y);
            if (p.x < 0 || p.y < 0 || p.x >= list.width || p.y >= list.height) return -1;
            return list.indexAt(p.x + list.contentX, p.y + list.contentY);
        }
        /// The name of the folder row at a point of `item` ("" for none).
        function folderAt(item, x, y) {
            var i = rowAt(item, x, y);
            return (i >= 0 && i < rows.length && rows[i].dir) ? rows[i].name : "";
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 12
            spacing: 8
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                Icon { name: pane.side === "remote" ? "monitor" : "home"; size: 15; color: Theme.textMuted }
                Text { textFormat: Text.PlainText; text: pane.title; color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight; Layout.fillWidth: true }
                ThemedCombo {
                    implicitWidth: 150; implicitHeight: 32
                    enabled: pane.enabledPane
                    // "Places" stays shown; picking one opens it.
                    options: [{ value: "", label: "Places" }].concat(pane.roots.map(function (r) { return { value: r.path, label: r.name }; }))
                    value: ""
                    onPicked: (v) => { if (v !== "") pane.navigate(v); currentIndex = 0; }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 4
                IconButton { iconName: "arrowUp"; tip: I18n.t("Up one folder"); enabled: pane.enabledPane && !!pane.listing.parent; opacity: enabled ? 1 : 0.4; onClicked: pane.navigate(pane.listing.parent) }
                IconButton { iconName: "refresh"; tip: I18n.t("Refresh"); enabled: pane.enabledPane; onClicked: pane.navigate(pane.listing.path) }
                InputField {
                    id: pathField
                    objectName: "pathField"
                    Layout.fillWidth: true
                    implicitHeight: 32
                    fontSize: 13
                    text: pane.listing.path || ""
                    onAccepted: pane.navigate(text)
                    // Typing ends the binding above: show the folder again
                    // whenever a listing arrives.
                    Connections {
                        target: pane
                        function onListingChanged() { pathField.text = pane.listing.path || ""; }
                    }
                }
            }
            RowLayout { id: toolRow; Layout.fillWidth: true; spacing: 6 }
            Text { textFormat: Text.PlainText; visible: pane.error !== ""; text: pane.error; color: Theme.danger; font.pixelSize: 12; Layout.fillWidth: true; wrapMode: Text.WordWrap }
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: Theme.radiusSm
                color: Theme.bg
                border.color: Theme.border
                clip: true
                ListView {
                    id: list
                    objectName: pane.side + "List"
                    anchors.fill: parent
                    anchors.margins: 1
                    model: pane.rows
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { z: 2 }
                    delegate: Rectangle {
                        required property var modelData
                        required property int index
                        readonly property bool dropHere: modelData.dir && pane.dropRow === modelData.name
                        width: list.width
                        height: 30
                        color: dropHere ? Theme.accentA(0.32) : (pane.sel[modelData.name] ? Theme.accentA(0.18) : (listMouse.hoverIndex === index ? Theme.surface2 : "transparent"))
                        border.width: dropHere ? 1 : 0
                        border.color: Theme.accent
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10; anchors.rightMargin: 10
                            spacing: 8
                            Icon { name: modelData.dir ? "folder" : "file"; size: 15; color: modelData.dir ? "#e3b341" : Theme.textMuted }
                            Text { textFormat: Text.PlainText; text: modelData.name; color: Theme.textStrong; opacity: modelData.hidden ? 0.6 : 1; font.pixelSize: 13; elide: Text.ElideMiddle; Layout.fillWidth: true }
                            Text { text: modelData.dir ? "" : fm.human(modelData.size); color: Theme.textMuted; font.pixelSize: 12; Layout.preferredWidth: 70; horizontalAlignment: Text.AlignRight }
                            Text { visible: pane.width > 420; text: fm.when(modelData.mtime); color: Theme.textMuted; font.pixelSize: 12; Layout.preferredWidth: 130; elide: Text.ElideRight }
                        }
                    }
                    // One area for all rows (it outlives a listing that
                    // changes under a drag): click selects, double click
                    // opens, a drag carries the selection to the other side.
                    MouseArea {
                        id: listMouse
                        anchors.fill: parent
                        z: 1
                        hoverEnabled: true
                        // A drag carries entries; the wheel scrolls.
                        preventStealing: true
                        property string pressName: ""
                        property point pressAt: Qt.point(0, 0)
                        property bool moved: false
                        readonly property int hoverIndex: (containsMouse && !fm.carried) ? list.indexAt(mouseX + list.contentX, mouseY + list.contentY) : -1
                        function indexHere(mouse) { return list.indexAt(mouse.x + list.contentX, mouse.y + list.contentY); }
                        onPressed: (mouse) => {
                            var i = indexHere(mouse);
                            pressName = i >= 0 ? pane.rows[i].name : "";
                            pressAt = Qt.point(mouse.x, mouse.y);
                            moved = false;
                        }
                        onPositionChanged: (mouse) => {
                            if (!pressed) return;
                            var at = mapToItem(fm, mouse.x, mouse.y);
                            if (fm.carried) { fm.moveDrag(at.x, at.y); return; }
                            if (moved || pressName === "") return;
                            if (Math.abs(mouse.x - pressAt.x) + Math.abs(mouse.y - pressAt.y) < Application.styleHints.startDragDistance) return;
                            moved = true;
                            var i = pane.rows.findIndex(function (r) { return r.name === pressName; });
                            if (i < 0) return;
                            // An entry that is not selected: it alone is taken.
                            if (!pane.sel[pressName]) { var only = {}; only[pressName] = true; pane.anchorIndex = i; pane.selectionChanged(only); }
                            var s = pane.sel;
                            fm.beginDrag(pane.side, pane.rows.filter(function (r) { return s[r.name]; }).map(function (r) { return r.name; }), at.x, at.y);
                        }
                        onReleased: if (fm.carried) fm.endDrag()
                        onCanceled: fm.cancelDrag()
                        onClicked: (mouse) => {
                            if (moved) return;
                            var i = indexHere(mouse);
                            if (i >= 0) pane.clickRow(i, mouse.modifiers);
                            // Beside the entries: nothing stays selected.
                            else if (!(mouse.modifiers & (Qt.ControlModifier | Qt.ShiftModifier))) { pane.anchorIndex = -1; pane.selectionChanged({}); }
                        }
                        onDoubleClicked: (mouse) => { var i = indexHere(mouse); if (i >= 0) pane.activated(pane.rows[i]); }
                    }
                    Text {
                        anchors.centerIn: parent
                        width: parent.width - 40
                        visible: list.count === 0
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        textFormat: Text.PlainText
                        text: pane.emptyText
                        color: Theme.textMuted
                        font.pixelSize: 13
                    }
                }
            }
        }
        // A drop would land here: the whole side for the folder it shows,
        // an outline only when a folder row takes it.
        Rectangle {
            objectName: pane.side + "DropFrame"
            anchors.fill: parent
            radius: pane.radius
            visible: pane.dropActive
            color: pane.dropRow === "" ? Theme.accentA(0.12) : "transparent"
            border.color: Theme.accent
            border.width: 2
        }
    }

    // ---------------- body
    Item {
        id: body
        anchors.left: parent.left; anchors.right: parent.right
        anchors.top: header.bottom; anchors.bottom: transfers.top
        anchors.margins: 14

        Pane {
            id: localPane
            objectName: "localPane"
            side: "local"
            anchors.left: parent.left; anchors.top: parent.top; anchors.bottom: parent.bottom
            width: (parent.width - middle.width - 20) / 2
            title: I18n.t("This computer")
            listing: fm.local
            roots: fm.places.roots
            sel: fm.localSel
            error: fm.localError
            emptyText: I18n.t("This folder is empty")
            onNavigate: (p) => fm.loadLocal(p)
            onSelectionChanged: (s) => fm.localSel = s
            onActivated: (e) => { if (e.dir) fm.loadLocal(fm.joinLocal(fm.local.path, e.name)); }
            SecondaryButton { text: I18n.t("New folder"); onClicked: ask.prompt(I18n.t("New folder name"), I18n.t("New folder"), function (n) { if (n) { var err = bridge.filesLocalOp("mkdir", fm.joinLocal(fm.local.path, n), ""); fm.localError = err; fm.loadLocal(fm.local.path); } }) }
            SecondaryButton { text: I18n.t("Rename"); enabled: fm.names(fm.localSel).length === 1; onClicked: { var old = fm.names(fm.localSel)[0]; ask.prompt(I18n.t("Rename to"), old, function (n) { if (n && n !== old) { fm.localError = bridge.filesLocalOp("rename", fm.joinLocal(fm.local.path, old), n); fm.loadLocal(fm.local.path); } }); } }
            SecondaryButton { text: I18n.t("Delete"); danger: true; enabled: fm.names(fm.localSel).length > 0; onClicked: { var list = fm.names(fm.localSel); ask.confirm(I18n.t("Delete %1 item(s) on this computer?").arg(list.length), list.slice(0, 6).join("\n") + (list.length > 6 ? "\n…" : ""), function () { for (var i = 0; i < list.length; i++) { var err = bridge.filesLocalOp("remove", fm.joinLocal(fm.local.path, list[i]), ""); if (err) { fm.localError = err; break; } } fm.loadLocal(fm.local.path); }); } }
            Item { Layout.fillWidth: true }
        }

        // Copy buttons between the panes.
        Column {
            id: middle
            anchors.centerIn: parent
            width: 120
            spacing: 10
            PrimaryButton {
                width: parent.width
                text: I18n.t("Upload") + " →"
                enabled: fm.st.connected && fm.names(fm.localSel).length > 0
                onClicked: fm.upload()
            }
            SecondaryButton {
                width: parent.width
                text: "← " + I18n.t("Download")
                enabled: fm.st.connected && fm.names(fm.remoteSel).length > 0
                onClicked: fm.download()
            }
        }

        Pane {
            id: remotePane
            objectName: "remotePane"
            side: "remote"
            anchors.right: parent.right; anchors.top: parent.top; anchors.bottom: parent.bottom
            width: localPane.width
            title: (fm.st.host || I18n.t("Remote computer"))
            listing: fm.remote
            roots: fm.remoteRoots
            sel: fm.remoteSel
            enabledPane: fm.st.connected
            error: fm.st.error ? I18n.t(fm.st.error) : ""
            emptyText: fm.st.connected ? I18n.t("This folder is empty. Drop files here to upload them.") : (fm.st.status ? I18n.t(fm.st.status) : "")
            onNavigate: (p) => fm.loadRemote(p)
            onSelectionChanged: (s) => fm.remoteSel = s
            onActivated: (e) => { if (e.dir) fm.loadRemote(fm.joinRemote(fm.remote.path, e.name)); }
            SecondaryButton { text: I18n.t("New folder"); enabled: fm.st.connected; onClicked: ask.prompt(I18n.t("New folder name"), I18n.t("New folder"), function (n) { if (n) bridge.filesRemoteOp("mkdir", fm.joinRemote(fm.remote.path, n), ""); }) }
            SecondaryButton { text: I18n.t("Rename"); enabled: fm.st.connected && fm.names(fm.remoteSel).length === 1; onClicked: { var old = fm.names(fm.remoteSel)[0]; ask.prompt(I18n.t("Rename to"), old, function (n) { if (n && n !== old) bridge.filesRemoteOp("rename", fm.joinRemote(fm.remote.path, old), n); }); } }
            SecondaryButton { text: I18n.t("Delete"); danger: true; enabled: fm.st.connected && fm.names(fm.remoteSel).length > 0; onClicked: { var list = fm.names(fm.remoteSel); ask.confirm(I18n.t("Delete %1 item(s) on %2? This cannot be undone.").arg(list.length).arg(fm.st.host || ""), list.slice(0, 6).join("\n") + (list.length > 6 ? "\n…" : ""), function () { for (var i = 0; i < list.length; i++) bridge.filesRemoteOp("remove", fm.joinRemote(fm.remote.path, list[i]), ""); fm.remoteSel = ({}); }); } }
            Item { Layout.fillWidth: true }
        }
        // Files dropped on the remote side from outside the app (the
        // system's file manager) are uploaded into its folder, or into the
        // folder row they are dropped on.
        DropArea {
            id: outsideDrop
            objectName: "outsideDrop"
            anchors.fill: remotePane
            keys: ["text/uri-list"]
            enabled: fm.canDrop("remote") && !fm.carried
            function over(x, y) { var p = mapToItem(fm, x, y); fm.outsideOver(p.x, p.y); }
            onEntered: (drag) => over(drag.x, drag.y)
            onPositionChanged: (drag) => over(drag.x, drag.y)
            onExited: fm.outsideLeft()
            onDropped: (drop) => {
                if (drop.hasUrls && fm.outsideDrop(drop.urls)) drop.accept();
                else fm.outsideLeft();
            }
        }
    }

    // What is being dragged, beside the pointer: the name, or how many.
    Rectangle {
        id: dragBadge
        objectName: "dragBadge"
        readonly property string label: !fm.carried ? "" : (fm.carried.names.length === 1 ? fm.carried.names[0] : I18n.t("%1 items").arg(fm.carried.names.length))
        visible: fm.carried !== null
        z: 40
        x: Math.max(4, Math.min(fm.width - width - 4, fm.carriedPos.x + 14))
        y: Math.max(4, Math.min(fm.height - height - 4, fm.carriedPos.y + 16))
        width: badgeRow.implicitWidth + 20
        height: 28
        radius: Theme.radiusSm
        color: Theme.surface
        border.color: fm.dropSide !== "" ? Theme.accent : Theme.borderStrong
        opacity: fm.dropSide !== "" ? 1 : 0.75
        Row {
            id: badgeRow
            anchors.centerIn: parent
            spacing: 6
            Icon { anchors.verticalCenter: parent.verticalCenter; name: "copy"; size: 14; color: fm.dropSide !== "" ? Theme.accentFg : Theme.textMuted }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: dragBadge.label; color: Theme.textStrong; font.pixelSize: 12; elide: Text.ElideMiddle; width: Math.min(implicitWidth, 260) }
        }
    }
    // The pointer says whether letting go here copies.
    MouseArea {
        anchors.fill: parent
        z: 39
        visible: fm.carried !== null
        acceptedButtons: Qt.NoButton
        cursorShape: fm.dropSide !== "" ? Qt.DragCopyCursor : Qt.ForbiddenCursor
    }

    // ---------------- transfers
    Rectangle {
        id: transfers
        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
        height: Math.min(200, 44 + jobList.contentHeight + 8)
        color: Theme.surface
        Rectangle { anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; height: 1; color: Theme.border }
        RowLayout {
            id: transfersHead
            anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
            anchors.leftMargin: 18; anchors.rightMargin: 14; anchors.topMargin: 10
            spacing: 12
            Text { text: I18n.t("Transfers"); color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.DemiBold }
            Text {
                text: fm.st.active > 0 ? I18n.t("%1 in progress").arg(fm.st.active) : ((fm.st.jobs || []).length ? I18n.t("All done") : I18n.t("Nothing yet"))
                color: Theme.textMuted; font.pixelSize: 13
            }
            Item { Layout.fillWidth: true }
            SecondaryButton {
                visible: (fm.st.jobs || []).some(function (j) { return j.state !== "running" && j.state !== "queued"; })
                text: I18n.t("Clear finished")
                onClicked: bridge.filesClearFinished()
            }
        }
        ListView {
            id: jobList
            anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
            anchors.top: transfersHead.bottom
            anchors.leftMargin: 18; anchors.rightMargin: 14; anchors.topMargin: 6; anchors.bottomMargin: 6
            clip: true
            model: fm.st.jobs || []
            ScrollBar.vertical: ScrollBar {}
            delegate: RowLayout {
                required property var modelData
                width: jobList.width
                height: 26
                spacing: 10
                Text { text: modelData.up ? "↑" : "↓"; color: Theme.textMuted; font.pixelSize: 13 }
                Text { textFormat: Text.PlainText; text: modelData.name; color: Theme.textStrong; font.pixelSize: 12; elide: Text.ElideMiddle; Layout.preferredWidth: jobList.width * 0.32 }
                Rectangle {
                    Layout.fillWidth: true
                    height: 6; radius: 3
                    color: Theme.dark ? Qt.rgba(1, 1, 1, 0.08) : Qt.rgba(0, 0, 0, 0.08)
                    Rectangle {
                        height: parent.height; radius: 3
                        width: parent.width * (modelData.size > 0 ? Math.min(1, modelData.done / modelData.size) : (modelData.state === "done" ? 1 : 0))
                        color: modelData.state === "failed" ? Theme.danger : ((modelData.state === "done" || modelData.state === "skipped") ? Theme.success : Theme.accent)
                    }
                }
                Text {
                    Layout.preferredWidth: jobList.width * 0.26
                    elide: Text.ElideRight
                    font.pixelSize: 12
                    color: modelData.state === "failed" ? Theme.danger : Theme.textMuted
                    textFormat: Text.PlainText
                    text: {
                        var s = modelData.state;
                        if (s === "running") return fm.human(modelData.done) + " / " + fm.human(modelData.size) + (modelData.speed > 0 ? "  " + fm.human(modelData.speed) + "/s" : "");
                        if (s === "queued") return I18n.t("Waiting");
                        if (s === "done") return I18n.t("Done");
                        if (s === "skipped") return I18n.t(modelData.message || "Skipped");
                        if (s === "cancelled") return I18n.t("Cancelled");
                        return I18n.t(modelData.message || "Failed");
                    }
                }
                IconButton {
                    visible: modelData.state === "running" || modelData.state === "queued"
                    iconName: "close"; iconSize: 14; implicitWidth: 24; implicitHeight: 24
                    tip: I18n.t("Cancel")
                    onClicked: bridge.filesCancel(modelData.id)
                }
            }
        }
    }
}
