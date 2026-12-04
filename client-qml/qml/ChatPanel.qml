import QtQuick
import QtQuick.Controls
import Qt.labs.platform as Platform

// The chat of the computer shown, beside the stream: the people watching it
// and the person at it write to each other and send files. The same panel
// as the web client's (web/src/components/ChatPanel.tsx, its look from
// web/src/App.css ".chat-*"): keep the two in step.
//
// Lines come and go through the stream's own connection (bridge.chatSend,
// chat.rs). A file goes to the computer's Downloads/Lunaris folder over the
// file connection (files.rs), and the line that names it follows; a file
// named in a line is saved to this computer's Downloads folder. The whole
// file manager stays one button away.
Rectangle {
    id: chat

    property string hostName: ""
    // Files may be sent and fetched (this device's "File transfer" setting).
    property bool filesAllowed: true
    // Shown. The lines are followed while it is not, to count the new ones.
    property bool opened: false
    // Lines of others that came while it was closed.
    property int unread: 0
    signal browseRequested()
    signal closed()

    // chat.rs state_json: { connected, lines: [{ id, text, file, from, fromHost, mine, sentAt }] }
    property var lines: []
    property bool connected: false
    property int seenVersion: -1
    // files.rs state_json, while a file of the chat is on its way.
    property var jobs: []
    property int seenFiles: -1
    // Files on their way: name -> "up", or the local folder a download goes to.
    property var waiting: ({})
    // Jobs of the file connection that are the chat's (id -> true), and the
    // ones done with (id -> true): the file manager has jobs of its own.
    property var own: ({})
    property var settled: ({})
    property string notice: ""

    function open() {
        opened = true;
        unread = 0;
        input.forceActiveFocus();
        list.positionViewAtEnd();
    }
    function close() {
        if (!opened) return;
        opened = false;
        closed();
    }
    function toggle() { if (opened) close(); else open(); }

    function humanSize(b) {
        return b >= 1073741824 ? (b / 1073741824).toFixed(1) + " GB" : b >= 1048576 ? (b / 1048576).toFixed(1) + " MB"
             : b >= 1024 ? Math.round(b / 1024) + " KB" : b + " B";
    }
    function timeOf(ms) {
        var d = new Date(ms);
        function two(n) { return n < 10 ? "0" + n : String(n); }
        return two(d.getHours()) + ":" + two(d.getMinutes());
    }
    function writer(l) {
        if (l.mine) return I18n.t("You");
        if (l.fromHost) return l.from ? I18n.t("%1 (at the computer)").arg(l.from) : chat.hostName;
        return l.from || I18n.t("Someone");
    }
    function baseName(path) {
        var cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
        return cut === -1 ? path : path.slice(cut + 1);
    }
    function dirName(path) {
        var cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
        // "/a.txt" is in "/", "C:\a.txt" in "C:\".
        return cut <= 0 ? path.slice(0, cut + 1) : (path.charAt(cut - 1) === ":" ? path.slice(0, cut + 1) : path.slice(0, cut));
    }

    function submit() {
        var text = input.text.trim();
        if (text === "") return;
        // The server's limit, in bytes (common CHAT_MAX_TEXT).
        if (unescape(encodeURIComponent(text)).length > 4000) { notice = I18n.t("This message is too long."); return; }
        if (bridge.chatSend(text)) {
            input.text = "";
            notice = "";
        } else {
            notice = I18n.t("Not connected: the message was not sent.");
        }
    }

    // The jobs there are now are not the chat's.
    function settleOldJobs() {
        var st;
        try { st = JSON.parse(bridge.filesState()); } catch (e) { return; }
        var done = Object.assign({}, settled);
        var list = st.jobs || [];
        for (var i = 0; i < list.length; i++) if (!own[list[i].id]) done[list[i].id] = true;
        settled = done;
    }

    // Local paths or file:// URLs -> the computer's Downloads/Lunaris; each
    // one is named in a line when it is there.
    function sendFiles(urls) {
        if (!urls || urls.length === 0) return;
        if (!filesAllowed) { notice = I18n.t("File transfer is turned off in the session settings"); return; }
        if (!bridge.filesOpenCurrent()) { notice = I18n.t("Not connected: the message was not sent."); return; }
        notice = "";
        settleOldJobs();
        var next = Object.assign({}, waiting);
        var paths = [];
        for (var i = 0; i < urls.length; i++) {
            var u = String(urls[i]);
            paths.push(u);
            next[baseName(decodeURIComponent(u.replace(/\/+$/, "")))] = "up";
        }
        waiting = next;
        bridge.filesUploadDropped(paths.join("\n"));
    }

    // A file named in a line -> this computer's Downloads folder.
    function save(file) {
        if (!file || !file.path) return;
        if (!filesAllowed) { notice = I18n.t("File transfer is turned off in the session settings"); return; }
        if (!bridge.filesOpenCurrent()) return;
        var places;
        try { places = JSON.parse(bridge.filesLocalPlaces()); } catch (e) { return; }
        var folder = places.home;
        for (var i = 0; i < (places.roots || []).length; i++)
            if (places.roots[i].name === "Downloads") folder = places.roots[i].path;
        notice = "";
        settleOldJobs();
        var next = Object.assign({}, waiting);
        next[file.name] = folder;
        waiting = next;
        bridge.filesDownload(baseName(file.path), dirName(file.path), folder);
    }

    function pollChat() {
        var v = bridge.chatVersion();
        if (v === seenVersion) return;
        var first = seenVersion === -1;
        seenVersion = v;
        var st;
        try { st = JSON.parse(bridge.chatState()); } catch (e) { return; }
        var had = lines.length;
        var atEnd = list.atYEnd;
        connected = !!st.connected;
        lines = st.lines || [];
        if (!first && !opened) {
            var fresh = 0;
            // The list only grows (or loses its oldest lines at its limit).
            for (var i = Math.max(0, had); i < lines.length; i++) if (!lines[i].mine) fresh++;
            unread += fresh;
        }
        if (opened && atEnd) Qt.callLater(list.positionViewAtEnd);
    }

    function pollFiles() {
        if (Object.keys(waiting).length === 0 && Object.keys(own).length === 0) return;
        var v = bridge.filesVersion();
        if (v === seenFiles) return;
        seenFiles = v;
        var st;
        try { st = JSON.parse(bridge.filesState()); } catch (e) { return; }
        var all = st.jobs || [];
        var mine = Object.assign({}, own), done = Object.assign({}, settled), wait = Object.assign({}, waiting);
        var shown = [];
        // Oldest first (state_json lists the newest first).
        for (var i = all.length - 1; i >= 0; i--) {
            var j = all[i];
            if (done[j.id]) continue;
            if (!mine[j.id]) {
                var w = wait[j.name];
                if (w === undefined || (w === "up") !== !!j.up) continue;
                mine[j.id] = w;
                delete wait[j.name];
            }
            if (j.state === "done" || j.state === "skipped") {
                if (j.up) bridge.chatSendFile(j.name, j.size, j.remote);
                else notice = I18n.t("Saved to %1").arg(mine[j.id]);
                done[j.id] = true;
                delete mine[j.id];
            } else if (j.state === "cancelled") {
                done[j.id] = true;
                delete mine[j.id];
            } else {
                shown.push(j);
            }
        }
        own = mine; settled = done; waiting = wait;
        jobs = shown;
        if (opened) Qt.callLater(list.positionViewAtEnd);
    }
    function hideJob(id) {
        var done = Object.assign({}, settled), mine = Object.assign({}, own);
        done[id] = true;
        delete mine[id];
        settled = done; own = mine;
        jobs = jobs.filter(function (j) { return j.id !== id; });
    }

    Timer {
        interval: 250
        repeat: true
        running: chat.enabled
        onTriggered: { chat.pollChat(); chat.pollFiles(); }
    }

    visible: opened
    anchors.right: parent.right
    anchors.bottom: parent.bottom
    anchors.rightMargin: parent.width <= 640 ? 8 : 16
    anchors.bottomMargin: 72
    width: Math.min(360, parent.width - 2 * anchors.rightMargin)
    height: Math.max(220, Math.min(480, parent.height - 144))
    radius: Theme.radiusLg
    color: Theme.live.surfaceA(0.96)
    border.width: dropArea.containsDrag ? 2 : 1
    border.color: dropArea.containsDrag ? Theme.live.accent : Theme.live.borderStrong
    clip: true
    Accessible.role: Accessible.Dialog
    Accessible.name: I18n.t("Chat with %1").arg(hostName)

    // Presses and the wheel on the panel do not reach the stream.
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onWheel: (wheel) => wheel.accepted = true
    }
    DropArea {
        id: dropArea
        anchors.fill: parent
        keys: ["text/uri-list"]
        onDropped: (drop) => {
            if (!drop.hasUrls) return;
            chat.sendFiles(drop.urls.map(function (u) { return u.toString(); }));
            drop.accept();
        }
    }

    component HeadButton: Rectangle {
        id: head
        property string glyph: ""
        property string label: ""
        signal clicked()
        width: 32
        height: 32
        radius: Theme.radiusSm
        color: headArea.containsMouse && enabled ? Theme.live.ink(0.08) : "transparent"
        opacity: enabled ? 1 : 0.4
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.onPressAction: clicked()
        Icon { anchors.centerIn: parent; size: 16; strokeWidth: 2; path: head.glyph; color: headArea.containsMouse && head.enabled ? Theme.live.textStrong : Theme.live.textMuted }
        MouseArea { id: headArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: head.clicked() }
        ToolTip.visible: headArea.containsMouse && label !== ""
        ToolTip.delay: 500
        ToolTip.text: label
    }

    component LinkText: Text {
        id: link
        signal clicked()
        color: Theme.live.accentFg
        font.pixelSize: 14
        font.weight: Font.DemiBold
        font.underline: linkArea.containsMouse
        Accessible.role: Accessible.Button
        Accessible.name: text
        Accessible.onPressAction: clicked()
        MouseArea { id: linkArea; anchors.fill: parent; anchors.margins: -3; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: link.clicked() }
    }

    // ---- head ----
    Item {
        id: head
        width: parent.width
        height: 48
        Text {
            anchors.verticalCenter: parent.verticalCenter
            x: 14
            width: parent.width - 14 - 8 - 32 - 4 - 32 - 4
            elide: Text.ElideRight
            text: I18n.t("Chat with %1").arg(chat.hostName)
            color: Theme.live.textStrong
            font.pixelSize: 14
            font.weight: Font.DemiBold
        }
        HeadButton {
            objectName: "chatBrowseButton"
            anchors.verticalCenter: parent.verticalCenter
            x: parent.width - 8 - 32 - 4 - 32
            glyph: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"
            label: I18n.t("Browse the files of the remote computer")
            onClicked: chat.browseRequested()
        }
        HeadButton {
            objectName: "chatCloseButton"
            anchors.verticalCenter: parent.verticalCenter
            x: parent.width - 8 - 32
            glyph: "M6 6l12 12 M18 6L6 18"
            label: I18n.t("Close")
            onClicked: chat.close()
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.live.border }
    }

    // ---- lines, then the files on their way ----
    ListView {
        id: list
        objectName: "chatLines"
        anchors.top: head.bottom
        anchors.bottom: noticeBar.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 10
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        clip: true
        spacing: 8
        boundsBehavior: Flickable.StopAtBounds
        model: chat.lines
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        delegate: Item {
            id: row
            required property var modelData
            width: list.width
            height: bubble.height
            Rectangle {
                id: bubble
                x: row.modelData.mine ? row.width - width : 0
                width: Math.min(row.width * 0.88, Math.max(meta.implicitWidth, body.visible ? natural.implicitWidth : 0, fileRow.visible ? 240 : 0) + 20)
                height: col.height + 12
                radius: 12
                color: row.modelData.mine ? Theme.live.accentA(0.28)
                     : row.modelData.fromHost ? Qt.rgba(34 / 255, 197 / 255, 94 / 255, 0.16) : Theme.live.ink(0.07)
                // The text's width when nothing wraps it.
                Text { id: natural; visible: false; textFormat: Text.PlainText; text: row.modelData.text; font.pixelSize: 14 }
                Column {
                    id: col
                    x: 10
                    y: 6
                    width: parent.width - 20
                    spacing: 2
                    Row {
                        id: meta
                        spacing: 8
                        Text {
                            width: Math.min(implicitWidth, list.width * 0.88 - 70)
                            elide: Text.ElideRight
                            text: chat.writer(row.modelData)
                            color: Theme.live.textMuted
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Text { text: chat.timeOf(row.modelData.sentAt); color: Theme.live.textMuted; font.pixelSize: 12 }
                    }
                    // Plain text: what someone wrote is never taken as markup.
                    TextEdit {
                        id: body
                        visible: row.modelData.text !== ""
                        width: parent.width
                        text: row.modelData.text
                        textFormat: TextEdit.PlainText
                        readOnly: true
                        selectByMouse: true
                        wrapMode: TextEdit.Wrap
                        color: Theme.live.textStrong
                        selectionColor: Theme.live.accent
                        font.pixelSize: 14
                    }
                    Row {
                        id: fileRow
                        visible: !!row.modelData.file
                        width: parent.width
                        spacing: 8
                        topPadding: 2
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            size: 16
                            strokeWidth: 2
                            color: Theme.live.textMuted
                            path: "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z M14 3v5h5"
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 16 - sizeText.width - (saveLink.visible ? saveLink.width + 8 : 0) - 16
                            elide: Text.ElideMiddle
                            textFormat: Text.PlainText
                            text: row.modelData.file ? row.modelData.file.name : ""
                            color: Theme.live.textStrong
                            font.pixelSize: 14
                        }
                        Text {
                            id: sizeText
                            anchors.verticalCenter: parent.verticalCenter
                            text: row.modelData.file ? chat.humanSize(row.modelData.file.size) : ""
                            color: Theme.live.textMuted
                            font.pixelSize: 12
                        }
                        LinkText {
                            id: saveLink
                            anchors.verticalCenter: parent.verticalCenter
                            visible: !!row.modelData.file && !!row.modelData.file.path && chat.filesAllowed
                            text: I18n.t("Save")
                            onClicked: chat.save(row.modelData.file)
                        }
                    }
                }
            }
        }

        footer: Column {
            width: list.width
            topPadding: chat.jobs.length > 0 && chat.lines.length > 0 ? 8 : 0
            spacing: 8
            Repeater {
                model: chat.jobs
                Rectangle {
                    id: jobRow
                    required property var modelData
                    readonly property bool failed: modelData.state === "failed"
                    width: list.width
                    height: 34
                    radius: 10
                    color: "transparent"
                    border.width: 1
                    border.color: Theme.live.borderStrong
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        x: 10
                        width: parent.width - 20 - jobNote.width - jobLink.width - 16
                        elide: Text.ElideMiddle
                        textFormat: Text.PlainText
                        text: (jobRow.modelData.up ? "↑ " : "↓ ") + jobRow.modelData.name
                        color: Theme.live.textMuted
                        font.pixelSize: 14
                    }
                    Text {
                        id: jobNote
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.right: jobLink.left
                        anchors.rightMargin: 8
                        width: Math.min(implicitWidth, parent.width * 0.45)
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: jobRow.failed ? (jobRow.modelData.message || I18n.t("Failed"))
                            : jobRow.modelData.size > 0 ? Math.min(100, Math.floor(jobRow.modelData.done / jobRow.modelData.size * 100)) + "%"
                            : chat.humanSize(jobRow.modelData.done)
                        color: jobRow.failed ? Theme.live.danger : Theme.live.textMuted
                        font.pixelSize: 12
                    }
                    LinkText {
                        id: jobLink
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        text: jobRow.failed ? I18n.t("Hide") : I18n.t("Cancel")
                        onClicked: {
                            if (jobRow.failed) chat.hideJob(jobRow.modelData.id);
                            else bridge.filesCancel(jobRow.modelData.id);
                        }
                    }
                }
            }
        }

        Text {
            visible: chat.lines.length === 0 && chat.jobs.length === 0
            anchors.centerIn: parent
            width: parent.width - 8
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            lineHeight: 1.3
            text: I18n.t("Write to the person at this computer and to everyone else watching it. Drop a file here to send it to the computer (Downloads/Lunaris).")
            color: Theme.live.textMuted
            font.pixelSize: 14
        }
    }

    Rectangle {
        id: noticeBar
        objectName: "chatNotice"
        anchors.bottom: foot.top
        width: parent.width
        height: chat.notice !== "" ? noticeText.implicitHeight + 12 : 0
        visible: chat.notice !== ""
        color: "transparent"
        Rectangle { width: parent.width; height: 1; color: Theme.live.border }
        Text {
            id: noticeText
            x: 14
            y: 6
            width: parent.width - 28
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: chat.notice
            color: Theme.live.warning
            font.pixelSize: 13
        }
    }

    // ---- foot: a file, the message, send ----
    Item {
        id: foot
        anchors.bottom: parent.bottom
        width: parent.width
        height: Math.min(96, Math.max(32, input.implicitHeight)) + 16
        Rectangle { width: parent.width; height: 1; color: Theme.live.border }
        HeadButton {
            objectName: "chatAttachButton"
            x: 8
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 8
            enabled: chat.filesAllowed
            glyph: "M21 11.5l-8.5 8.5a5.5 5.5 0 0 1-7.8-7.8l8.5-8.5a3.7 3.7 0 0 1 5.2 5.2l-8.5 8.5a1.8 1.8 0 0 1-2.6-2.6l7.8-7.8"
            label: chat.filesAllowed ? I18n.t("Send files to the remote computer (Downloads/Lunaris)")
                                     : I18n.t("File transfer is turned off in the session settings")
            onClicked: fileDialog.open()
        }
        Rectangle {
            x: 8 + 32 + 4
            y: 8
            width: parent.width - 16 - 2 * (32 + 4)
            height: parent.height - 16
            radius: Theme.radiusSm
            color: Theme.live.ink(0.06)
            border.width: 1
            border.color: input.activeFocus ? Theme.live.accentFg : Theme.live.border
            Flickable {
                id: inputView
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                contentHeight: input.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                TextEdit {
                    id: input
                    objectName: "chatInput"
                    width: inputView.width
                    topPadding: 6
                    bottomPadding: 6
                    textFormat: TextEdit.PlainText
                    wrapMode: TextEdit.Wrap
                    selectByMouse: true
                    color: Theme.live.textStrong
                    selectionColor: Theme.live.accent
                    font.pixelSize: 14
                    Accessible.name: I18n.t("Write a message")
                    onCursorRectangleChanged: {
                        if (cursorRectangle.y < inputView.contentY) inputView.contentY = cursorRectangle.y;
                        else if (cursorRectangle.y + cursorRectangle.height > inputView.contentY + inputView.height)
                            inputView.contentY = cursorRectangle.y + cursorRectangle.height - inputView.height;
                    }
                    // Enter sends, Shift+Enter starts a new line.
                    Keys.onPressed: (event) => {
                        if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !(event.modifiers & Qt.ShiftModifier)) {
                            event.accepted = true;
                            chat.submit();
                        } else if (event.key === Qt.Key_Escape) {
                            event.accepted = true;
                            chat.close();
                        }
                    }
                    Text {
                        visible: input.text === "" && input.preeditText === ""
                        y: input.topPadding
                        text: I18n.t("Write a message")
                        color: Theme.live.textSubtle
                        font.pixelSize: 14
                    }
                }
            }
        }
        Rectangle {
            id: sendButton
            objectName: "chatSendButton"
            readonly property bool can: input.text.trim() !== ""
            x: parent.width - 8 - 32
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 8
            width: 32
            height: 32
            radius: Theme.radiusSm
            color: sendArea.containsMouse && can ? Theme.live.accentHover : Theme.live.accent
            opacity: can ? 1 : 0.45
            Accessible.role: Accessible.Button
            Accessible.name: I18n.t("Send")
            Accessible.onPressAction: chat.submit()
            Icon { anchors.centerIn: parent; size: 16; strokeWidth: 2; color: Theme.live.textOnAccent; path: "M4 12l16-8-6 16-3-6z" }
            MouseArea { id: sendArea; anchors.fill: parent; hoverEnabled: true; cursorShape: sendButton.can ? Qt.PointingHandCursor : Qt.ArrowCursor; onClicked: chat.submit() }
        }
    }

    Platform.FileDialog {
        id: fileDialog
        fileMode: Platform.FileDialog.OpenFiles
        onAccepted: chat.sendFiles(files.map(function (u) { return u.toString(); }))
    }
}
