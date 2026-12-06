import QtQuick

// The session bar of the Simple mode: fewer, labelled buttons. The same bar
// as the web client's (web/src/components/SimpleToolbar.tsx, its sizes and
// colours from web/src/App.css ".simple-*" and ".stream-submenu*"): keep the
// two in step. It sits at the top, down the left or right edge (icons
// only), or behind a round button that can be dragged anywhere and opens
// the whole menu as a list (web/src/streamBar.ts).
//
// Fills the stream area; only its own shapes take the mouse.
Item {
    id: bar

    // ---- what it shows ----
    property string hostName: ""
    // Round trip in ms (0: not known yet).
    property real pingMs: 0
    property bool streaming: true
    // "top" | "left" | "right" | "float"
    property string place: "top"
    // Where the round button is, as fractions of the area (0..1).
    property real spotX: 0
    property real spotY: 0
    // "Keep this bar shown": no hiding by itself.
    property bool pinned: false
    // "auto" | "smooth" | "sharp" | "custom"
    property string quality: "auto"
    property string hostOs: "unknown"
    property bool fullScreen: false
    property bool soundOn: true
    property bool pointerLocked: false
    property bool localCursorOn: false
    // Windows computers only.
    property bool gameMouseOffered: false
    property bool gameMouseOn: false
    // Why the game mouse cannot be turned on ("" when it can): shown under
    // its label; a click then says what to do (main.qml).
    property string gameMouseWhy: ""
    property bool statsOn: false
    // Linux: V-Sync can be switched (main.qml vsyncSwitchable).
    property bool vsyncOffered: false
    property bool vsyncOn: false
    // The chat panel (ChatPanel.qml): shown, and the lines not read yet.
    property bool chatOpen: false
    property int chatUnread: 0

    signal chatToggled()
    signal filesRequested()
    // Qt key codes, in the order pressed.
    signal keysRequested(var keys)
    signal qualityPicked(string preset)
    // Resolution, frame rate, codec: the Advanced bar has them.
    signal detailsRequested()
    signal fullscreenToggled()
    signal soundToggled()
    signal lockToggled()
    signal localCursorToggled()
    signal gameMouseToggled()
    signal statsToggled()
    signal vsyncToggled()
    signal pinnedToggled()
    signal placePicked(string place)
    signal spotMoved(real x, real y)
    signal sessionSettingsRequested()
    signal advancedRequested()
    signal endRequested()
    // Hidden by the user ("Hide this bar").
    signal collapsed()

    // ---- state ----
    // Slid in (top, left, right). The round button is always there.
    property bool shown: false
    // "" | "keys" | "quality" | "more"
    property string menu: ""
    // The round button's list.
    property bool panelOpen: false
    readonly property bool floating: place === "float"
    readonly property bool vertical: place === "left" || place === "right"
    // A narrow window: the top bar keeps its icons and drops the labels
    // (App.css @media max-width 1100px).
    readonly property bool compact: place === "top" && width < 1100
    // Where the open menu hangs from (the bar, not the list).
    property real anchorX: 0
    property real anchorY: 0
    property real anchorW: 0
    property real anchorH: 0

    readonly property int fabSize: 44
    readonly property int fabMargin: 12
    readonly property int listWidth: 290 - 16

    function open() {
        shown = true;
        if (!pinned) autoHide.restart();
    }
    function close() {
        menu = "";
        panelOpen = false;
        shown = false;
        autoHide.stop();
    }
    function closeMenus() {
        menu = "";
        panelOpen = false;
        if (!pinned) autoHide.restart();
    }
    function toggleMenu(id, button) {
        if (menu === id) { menu = ""; return; }
        if (button) {
            var p = button.mapToItem(bar, 0, 0);
            anchorX = p.x; anchorY = p.y; anchorW = button.width; anchorH = button.height;
        }
        menu = id;
    }
    onPinnedChanged: if (pinned) autoHide.stop(); else if (shown) autoHide.restart()
    onPlaceChanged: { menu = ""; panelOpen = false; }
    onWidthChanged: menu = ""
    onHeightChanged: menu = ""

    function linkWord(ping) {
        return ping <= 0 ? "" : ping < 60 ? I18n.t("Good") : ping < 150 ? I18n.t("Fair") : I18n.t("Slow");
    }
    readonly property string linkText: {
        var word = linkWord(pingMs);
        return word === "" ? "" : word + " · " + (pingMs < 1 ? "<1" : Math.round(pingMs)) + " ms";
    }
    function qualityName(q) {
        return q === "auto" ? I18n.t("Automatic") : q === "smooth" ? I18n.t("Smooth")
             : q === "sharp" ? I18n.t("Sharp") : I18n.t("Custom");
    }
    function qualityHelp(q) {
        return q === "auto" ? I18n.t("Fits both screens. Good for most uses.")
             : q === "smooth" ? I18n.t("Keeps motion fluid on a slower network. For games and video.")
             : I18n.t("Crisp text and true colours, a heavier stream. For office work and design.");
    }
    function placeName(pl) {
        return pl === "top" ? I18n.t("Top") : pl === "left" ? I18n.t("Left")
             : pl === "right" ? I18n.t("Right") : I18n.t("Round button");
    }

    // The key combinations offered (LunarisMenuBar.qml has the same list).
    // A Windows computer takes Ctrl+Alt+Del only from its own keyboard.
    readonly property var combos: {
        var list = [
            { label: "Alt+Tab", keys: [Qt.Key_Alt, Qt.Key_Tab] },
            { label: I18n.t("Windows key (Super)"), keys: [Qt.Key_Meta] },
            { label: "Alt+F4", keys: [Qt.Key_Alt, Qt.Key_F4] },
            { label: "Ctrl+Shift+Esc", keys: [Qt.Key_Control, Qt.Key_Shift, Qt.Key_Escape] },
            { label: "Print Screen", keys: [Qt.Key_Print] }
        ];
        if (hostOs.toLowerCase() !== "windows")
            list.push({ label: "Ctrl+Alt+Del", keys: [Qt.Key_Control, Qt.Key_Alt, Qt.Key_Delete] });
        return list;
    }

    Timer {
        id: autoHide
        interval: 4000
        onTriggered: {
            if (bar.pinned || bar.floating) return;
            // Not while it is in use.
            if (bar.menu !== "" || pillHover.hovered) { restart(); return; }
            bar.shown = false;
        }
    }

    // A click elsewhere closes the open menu (and the list).
    MouseArea {
        anchors.fill: parent
        enabled: bar.menu !== "" || bar.panelOpen
        acceptedButtons: Qt.AllButtons
        onPressed: bar.closeMenus()
    }

    // ---- pieces ----

    component Glyph: Icon {
        size: 16
        strokeWidth: 2.5
    }

    component Caret: Icon {
        size: 8
        strokeWidth: 4
        opacity: 0.6
        path: "M6 9l6 6 6-6"
    }

    component Separator: Rectangle {
        color: Theme.live.ink(0.15)
        width: bar.floating ? bar.listWidth - 4 : bar.vertical ? 20 : 1
        height: bar.floating || bar.vertical ? 1 : 18
    }

    // A button of the bar: an icon and a label ("simple-btn"), or an icon
    // alone that gets its label in the list ("simple-icon").
    component BarButton: Rectangle {
        id: btn
        property string glyph: ""
        property real glyphStroke: 2.5
        property real glyphSize: 16
        property string label: ""
        property bool iconOnly: false
        property bool caret: false
        property bool active: false
        property bool danger: false
        // A count in its corner (new chat lines), 0 for none.
        property int badge: 0
        signal clicked()

        readonly property bool showLabel: bar.floating || (!bar.vertical && !iconOnly && (!bar.compact || danger))
        readonly property bool showCaret: caret && !bar.vertical && (bar.floating || !iconOnly)
        readonly property real pad: bar.floating ? 9.6 : bar.compact ? 8 : 10.4
        readonly property color ink: danger ? "#ffffff"
            : (active || area.containsMouse) ? Theme.live.accentFg
            : (iconOnly && !bar.floating) ? Theme.live.ink(0.7) : Theme.live.textStrong

        width: bar.floating ? bar.listWidth : bar.vertical ? 36
             : iconOnly ? 32 : row.implicitWidth + 2 * pad
        height: bar.floating || bar.vertical ? 36 : 32
        radius: 8
        color: danger ? (area.containsMouse ? "#b91c1c" : Theme.live.danger)
             : active ? Theme.live.accentA(0.15)
             : area.containsMouse ? Theme.live.ink(0.06) : "transparent"
        Behavior on color { ColorAnimation { duration: 150 } }

        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.onPressAction: clicked()

        Row {
            id: row
            anchors.verticalCenter: parent.verticalCenter
            x: (bar.floating && !btn.danger) ? btn.pad : (btn.width - width) / 2
            spacing: bar.floating ? 9.6 : 6.4
            Glyph {
                anchors.verticalCenter: parent.verticalCenter
                size: btn.glyphSize
                strokeWidth: btn.glyphStroke
                path: btn.glyph
                color: btn.ink
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                visible: btn.showLabel
                text: btn.label
                color: btn.ink
                font.pixelSize: bar.floating ? 14 : 13
                font.weight: btn.danger ? Font.DemiBold : Font.Medium
            }
            Caret {
                anchors.verticalCenter: parent.verticalCenter
                visible: btn.showCaret && !bar.floating
                color: btn.ink
            }
        }
        Caret {
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            anchors.rightMargin: btn.pad
            visible: btn.showCaret && bar.floating
            color: btn.ink
        }
        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: btn.clicked()
        }
        Rectangle {
            visible: btn.badge > 0
            z: 5
            x: parent.width - width + 3
            y: -3
            width: Math.max(16, badgeText.implicitWidth + 8)
            height: 16
            radius: 8
            color: Theme.live.danger
            Text { id: badgeText; anchors.centerIn: parent; text: btn.badge > 9 ? "9+" : btn.badge; color: "#ffffff"; font.pixelSize: 10; font.bold: true }
        }
        // The label, where only the icon shows.
        Rectangle {
            visible: area.containsMouse && !btn.showLabel && btn.label !== "" && bar.menu === ""
            z: 10
            x: bar.place === "left" ? btn.width + 8 : bar.place === "right" ? -width - 8 : (btn.width - width) / 2
            y: bar.vertical ? (btn.height - height) / 2 : btn.height + 10
            width: tipText.implicitWidth + 16
            height: tipText.implicitHeight + 8
            radius: 6
            color: Theme.live.surfaceA(0.95)
            border.color: Theme.live.ink(0.15)
            Text { id: tipText; anchors.centerIn: parent; text: btn.label; color: Theme.live.textStrong; font.pixelSize: 11; font.bold: true }
        }
    }

    component MenuTitle: Text {
        leftPadding: 10
        rightPadding: 10
        topPadding: 4
        bottomPadding: 6
        color: Theme.live.textMuted
        font.pixelSize: 12
    }

    component MenuSeparator: Item {
        height: 9
        Rectangle { x: 6; y: 4; width: parent.width - 12; height: 1; color: Theme.live.ink(0.1) }
    }

    // A line of a menu: a label, a smaller line under it, and a switch.
    component MenuRow: Rectangle {
        id: line
        property string label: ""
        property string small: ""
        property bool hasSwitch: false
        property bool on: false
        signal clicked()

        height: Math.max(labels.implicitHeight, 18) + 16
        radius: 8
        color: lineArea.containsMouse && enabled ? Theme.live.ink(0.06) : "transparent"
        opacity: enabled ? 1 : 0.55
        Accessible.role: hasSwitch ? Accessible.CheckBox : Accessible.MenuItem
        Accessible.name: label
        Accessible.checked: on
        Accessible.onPressAction: clicked()

        Column {
            id: labels
            anchors.verticalCenter: parent.verticalCenter
            x: 10
            width: parent.width - 20 - (line.hasSwitch ? 42 : 0)
            spacing: 2
            Text { width: parent.width; text: line.label; color: Theme.live.textStrong; font.pixelSize: 14; wrapMode: Text.Wrap }
            Text { width: parent.width; visible: line.small !== ""; text: line.small; color: Theme.live.textMuted; font.pixelSize: 12; wrapMode: Text.Wrap }
        }
        Rectangle {
            visible: line.hasSwitch
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            anchors.rightMargin: 10
            width: 30
            height: 18
            radius: 9
            color: line.on ? Theme.live.accentFg : Theme.live.ink(0.2)
            Behavior on color { ColorAnimation { duration: 150 } }
            Rectangle {
                x: line.on ? 14 : 2
                y: 2
                width: 14
                height: 14
                radius: 7
                color: "#ffffff"
                Behavior on x { NumberAnimation { duration: 150 } }
            }
        }
        MouseArea {
            id: lineArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: line.enabled ? Qt.PointingHandCursor : Qt.ForbiddenCursor
            onClicked: line.clicked()
        }
    }

    // ---- the menus (hung from the bar, or inside the list) ----

    Component {
        id: keysMenu
        Column {
            spacing: 2
            Repeater {
                model: bar.combos
                MenuRow {
                    width: parent.width
                    label: modelData.label
                    onClicked: { bar.keysRequested(modelData.keys); bar.closeMenus(); }
                }
            }
        }
    }

    Component {
        id: qualityMenu
        Column {
            spacing: 6
            MenuTitle { text: I18n.t("Picture quality") }
            Repeater {
                model: ["auto", "smooth", "sharp"]
                Rectangle {
                    id: option
                    readonly property bool on: bar.quality === modelData
                    width: parent.width
                    height: optionText.implicitHeight + 20
                    radius: 10
                    color: on ? Theme.live.accentA(0.12) : optionArea.containsMouse ? Theme.live.ink(0.05) : "transparent"
                    border.width: 1
                    border.color: on ? Theme.live.accentFg : Theme.live.ink(0.12)
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: bar.qualityName(modelData)
                    Accessible.checked: on
                    Rectangle {
                        x: 10
                        y: 12
                        width: 16
                        height: 16
                        radius: 8
                        color: "transparent"
                        border.width: option.on ? 5 : 2
                        border.color: option.on ? Theme.live.accentFg : Theme.live.ink(0.45)
                    }
                    Column {
                        id: optionText
                        x: 36
                        y: 10
                        width: parent.width - 46
                        spacing: 2
                        Text {
                            width: parent.width
                            text: modelData === "auto" ? I18n.t("Automatic (recommended)") : bar.qualityName(modelData)
                            color: Theme.live.textStrong
                            font.pixelSize: 14
                            font.weight: Font.DemiBold
                            wrapMode: Text.Wrap
                        }
                        Text { width: parent.width; text: bar.qualityHelp(modelData); color: Theme.live.textMuted; font.pixelSize: 12; wrapMode: Text.Wrap }
                    }
                    MouseArea {
                        id: optionArea
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: { bar.qualityPicked(modelData); bar.closeMenus(); }
                    }
                }
            }
            Text {
                width: parent.width
                leftPadding: 4
                rightPadding: 4
                topPadding: 8
                bottomPadding: 6
                text: I18n.t("Detailed settings (resolution, frame rate, codec…)")
                color: Theme.live.accentFg
                font.pixelSize: 13
                font.underline: detailsArea.containsMouse
                wrapMode: Text.Wrap
                MouseArea {
                    id: detailsArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: { bar.closeMenus(); bar.detailsRequested(); }
                }
            }
        }
    }

    Component {
        id: moreMenu
        Column {
            spacing: 2
            MenuRow { width: parent.width; label: I18n.t("Sound"); hasSwitch: true; on: bar.soundOn; onClicked: bar.soundToggled() }
            MenuRow {
                width: parent.width
                label: I18n.t("Lock the pointer")
                small: I18n.t("For games: hold Esc to release it")
                hasSwitch: true
                on: bar.pointerLocked
                onClicked: { bar.closeMenus(); bar.lockToggled(); }
            }
            MenuRow { width: parent.width; label: I18n.t("Local cursor"); hasSwitch: true; on: bar.localCursorOn; onClicked: bar.localCursorToggled() }
            MenuRow {
                width: parent.width
                visible: bar.gameMouseOffered
                objectName: "gameMouseRow"
                label: I18n.t("Game mouse")
                small: bar.gameMouseWhy
                hasSwitch: true
                on: bar.gameMouseOn
                onClicked: bar.gameMouseToggled()
            }
            MenuRow {
                width: parent.width
                visible: bar.vsyncOffered
                label: I18n.t("V-Sync")
                small: I18n.t("Off: the lowest latency")
                hasSwitch: true
                on: bar.vsyncOn
                onClicked: bar.vsyncToggled()
            }
            MenuRow { width: parent.width; label: I18n.t("Connection details"); hasSwitch: true; on: bar.statsOn; onClicked: bar.statsToggled() }
            MenuRow {
                width: parent.width
                visible: !bar.floating
                label: I18n.t("Keep this bar shown")
                hasSwitch: true
                on: bar.pinned
                onClicked: bar.pinnedToggled()
            }
            // "Bar position"
            Item {
                width: parent.width
                height: 40
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    x: 10
                    text: I18n.t("Bar position")
                    color: Theme.live.textStrong
                    font.pixelSize: 14
                }
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.right: parent.right
                    anchors.rightMargin: 10
                    spacing: 4
                    Repeater {
                        model: ["top", "left", "right", "float"]
                        Rectangle {
                            id: placeOption
                            readonly property bool on: bar.place === modelData
                            readonly property color ink: on || placeArea.containsMouse ? Theme.live.accentFg : Theme.live.textMuted
                            width: 32
                            height: 28
                            radius: 6
                            color: on ? Theme.live.accentA(0.12) : "transparent"
                            border.width: 1
                            border.color: on ? Theme.live.accentFg : Theme.live.ink(0.12)
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: bar.placeName(modelData)
                            Accessible.checked: on
                            // A screen, and where the bar is on it.
                            Icon {
                                anchors.centerIn: parent
                                size: 16
                                strokeWidth: 2
                                color: placeOption.ink
                                path: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"
                            }
                            Icon {
                                anchors.centerIn: parent
                                size: 16
                                strokeWidth: modelData === "float" ? 4 : 2.5
                                color: placeOption.ink
                                path: modelData === "top" ? "M8.2 7.75h7.6" : modelData === "left" ? "M6.75 9.2v5.6"
                                    : modelData === "right" ? "M17.25 9.2v5.6" : "M8 9h.01"
                            }
                            MouseArea {
                                id: placeArea
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: { bar.closeMenus(); bar.placePicked(modelData); }
                            }
                        }
                    }
                }
            }
            MenuSeparator { width: parent.width }
            MenuRow { width: parent.width; label: I18n.t("Session settings…"); onClicked: { bar.closeMenus(); bar.sessionSettingsRequested(); } }
            MenuRow {
                width: parent.width
                visible: !bar.floating
                label: I18n.t("Hide this bar")
                onClicked: { bar.close(); bar.collapsed(); }
            }
            MenuSeparator { width: parent.width }
            MenuRow {
                width: parent.width
                label: I18n.t("Switch to Advanced")
                small: I18n.t("Every control in the bar")
                onClicked: { bar.closeMenus(); bar.advancedRequested(); }
            }
        }
    }

    // A menu inside the list, under its button.
    component InlineMenu: Rectangle {
        property string menuId: ""
        property Component content
        visible: bar.floating && bar.menu === menuId
        width: bar.listWidth
        height: visible ? inlineLoader.height + 12 : 0
        radius: 12
        color: Theme.live.ink(0.05)
        Loader {
            id: inlineLoader
            x: 6
            y: 6
            width: parent.width - 12
            active: parent.visible
            sourceComponent: parent.content
        }
    }

    // ---- the buttons, in a row, a column or the list ----

    Component {
        id: content
        Grid {
            id: grid
            rows: bar.floating || bar.vertical ? -1 : 1
            columns: bar.floating || bar.vertical ? 1 : -1
            spacing: bar.floating ? 2 : bar.vertical ? 3.2 : 4
            horizontalItemAlignment: bar.floating ? Grid.AlignLeft : Grid.AlignHCenter
            verticalItemAlignment: Grid.AlignVCenter

            // The computer and how the connection is.
            Item {
                width: bar.vertical ? 36 : hostRow.implicitWidth + (bar.floating ? 16 : 8)
                height: bar.vertical ? 18 : bar.floating ? 28 : 32
                Row {
                    id: hostRow
                    anchors.verticalCenter: parent.verticalCenter
                    x: bar.vertical ? (parent.width - width) / 2 : bar.floating ? 8 : 2.4
                    spacing: 7.2
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 8
                        height: 8
                        radius: 4
                        color: bar.streaming ? "#22c55e" : Theme.live.ink(0.35)
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: !bar.vertical
                        width: Math.min(implicitWidth, 180)
                        elide: Text.ElideRight
                        text: bar.hostName
                        color: Theme.live.textStrong
                        font.pixelSize: 14
                        font.weight: Font.DemiBold
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: !bar.vertical && !bar.compact && bar.linkText !== ""
                        text: bar.linkText
                        color: Theme.live.textMuted
                        font.pixelSize: 12
                    }
                }
            }
            Separator {}

            BarButton {
                objectName: "simpleChatButton"
                glyph: "M21 12a8 8 0 0 1-11.8 7L4 20l1.1-4.6A8 8 0 1 1 21 12z"
                label: I18n.t("Chat")
                active: bar.chatOpen
                badge: bar.chatUnread
                onClicked: { bar.closeMenus(); bar.chatToggled(); }
            }

            BarButton {
                objectName: "simpleFilesButton"
                glyph: "M12 16V4 M7 9l5-5 5 5 M4 16v4h16v-4"
                label: I18n.t("Send files")
                onClicked: { bar.closeMenus(); bar.filesRequested(); }
            }

            BarButton {
                id: keysButton
                objectName: "simpleKeysButton"
                glyph: "M4 6h16a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z M6 10h.01 M10 10h.01 M14 10h.01 M18 10h.01 M7 14h10"
                glyphStroke: 2.2
                label: I18n.t("Special keys")
                caret: true
                active: bar.menu === "keys"
                onClicked: bar.toggleMenu("keys", keysButton)
            }
            InlineMenu { menuId: "keys"; content: keysMenu }

            BarButton {
                id: qualityButton
                objectName: "simpleQualityButton"
                glyph: "M18 20V10 M12 20V4 M6 20v-6"
                label: I18n.t("Quality: %1").arg(bar.qualityName(bar.quality))
                caret: true
                active: bar.menu === "quality"
                onClicked: bar.toggleMenu("quality", qualityButton)
            }
            InlineMenu { menuId: "quality"; content: qualityMenu }

            BarButton {
                objectName: "simpleFullscreenButton"
                iconOnly: true
                glyphSize: 15
                glyph: bar.fullScreen ? "M9 4h9a2 2 0 0 1 2 2v9 M4 9h11v11H4z"
                                      : "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"
                label: bar.fullScreen ? I18n.t("Exit full screen") : I18n.t("Full screen")
                active: bar.fullScreen
                onClicked: { bar.closeMenus(); bar.fullscreenToggled(); }
            }

            BarButton {
                id: moreButton
                objectName: "simpleMoreButton"
                iconOnly: true
                glyph: "M5 12h.01 M12 12h.01 M19 12h.01"
                glyphStroke: 3.6
                label: I18n.t("More")
                caret: true
                active: bar.menu === "more"
                onClicked: bar.toggleMenu("more", moreButton)
            }
            InlineMenu { menuId: "more"; content: moreMenu }

            Separator {}
            Item {
                // The list: End in the middle, a little apart.
                width: endButton.width
                height: endButton.height + (bar.floating ? 4 : 0)
                BarButton {
                    id: endButton
                    objectName: "simpleEndButton"
                    y: bar.floating ? 4 : 0
                    glyph: "M18 6L6 18 M6 6l12 12"
                    glyphStroke: 2.8
                    glyphSize: 14
                    label: I18n.t("End")
                    danger: true
                    onClicked: bar.endRequested()
                    Accessible.name: I18n.t("End the session")
                }
            }
        }
    }

    // ---- the bar: a pill at the top, or down an edge ----

    Rectangle {
        id: pill
        visible: !bar.floating
        readonly property real restX: bar.place === "left" ? 10 : bar.place === "right" ? bar.width - width - 10 : (bar.width - width) / 2
        readonly property real restY: bar.vertical ? (bar.height - height) / 2 : 10
        width: pillLoader.width + (bar.vertical ? 9.6 : 24)
        height: bar.vertical ? pillLoader.height + 16 : 44
        x: bar.shown ? restX : bar.place === "left" ? -width - 20 : bar.place === "right" ? bar.width + 20 : restX
        y: bar.shown || bar.vertical ? restY : -height * 1.4
        opacity: bar.shown ? 1 : 0
        enabled: bar.shown
        radius: bar.vertical ? 22 : height / 2
        color: Theme.live.surfaceA(0.95)
        border.width: 1
        border.color: Theme.live.ink(0.08)
        Behavior on x { NumberAnimation { duration: 300; easing.type: Easing.OutExpo } }
        Behavior on y { NumberAnimation { duration: 300; easing.type: Easing.OutExpo } }
        Behavior on opacity { NumberAnimation { duration: 300 } }

        HoverHandler { id: pillHover }
        // Presses on the bar itself do not reach the stream.
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; hoverEnabled: true; onPositionChanged: if (!bar.pinned) autoHide.restart() }
        // Dragging the bar moves the window.
        DragHandler {
            target: null
            onActiveChanged: if (active) bar.Window.window.startSystemMove()
        }
        Loader {
            id: pillLoader
            anchors.centerIn: parent
            active: !bar.floating
            sourceComponent: content
        }
    }

    // The tab that brings a hidden side bar back (the top has the window's own).
    Rectangle {
        visible: bar.vertical && !bar.shown && !bar.pointerLocked
        x: bar.place === "left" ? -radius : bar.width - width + radius
        y: (bar.height - height) / 2
        width: (tabArea.containsMouse ? 18 : 14) + radius
        height: 32
        radius: 6
        color: tabArea.containsMouse ? Theme.live.surfaceA(0.8) : Qt.rgba(0, 0, 0, 0.05)
        border.width: 1
        border.color: tabArea.containsMouse ? Theme.live.accentA(0.35) : Theme.live.ink(0.04)
        opacity: tabArea.containsMouse ? 1 : 0.25
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            x: bar.place === "left" ? parent.width - width - 2 : 2
            size: 10
            strokeWidth: 3
            color: tabArea.containsMouse ? Theme.live.accentFg : Theme.live.ink(0.25)
            path: bar.place === "left" ? "M9 6l6 6-6 6" : "M15 6l-6 6 6 6"
        }
        MouseArea { id: tabArea; anchors.fill: parent; hoverEnabled: true; onClicked: bar.open() }
    }

    // The open menu, hung from its button.
    Rectangle {
        id: popup
        visible: !bar.floating && bar.menu !== ""
        readonly property real wanted: bar.menu === "quality" ? 320 : bar.menu === "more" ? 270 : 240
        readonly property real pad: bar.menu === "quality" ? 10 : 6
        width: wanted
        height: Math.min(popupLoader.height + 2 * pad, bar.height - 24)
        x: {
            if (bar.place === "left") return bar.anchorX + bar.anchorW + 14;
            if (bar.place === "right") return bar.anchorX - width - 14;
            // Under the button: in the middle of it, "More" by its right edge.
            var left = bar.menu === "more" ? bar.anchorX + bar.anchorW - width : bar.anchorX + (bar.anchorW - width) / 2;
            return Math.max(8, Math.min(bar.width - width - 8, left));
        }
        y: bar.vertical ? Math.max(12, Math.min(bar.height - height - 12, bar.anchorY + (bar.anchorH - height) / 2))
                        : bar.anchorY + bar.anchorH + 10
        radius: 12
        color: Theme.live.surfaceA(0.98)
        border.width: 1
        border.color: Theme.live.ink(0.1)
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; hoverEnabled: true }
        Flickable {
            anchors.fill: parent
            anchors.margins: popup.pad
            contentHeight: popupLoader.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Loader {
                id: popupLoader
                width: popup.width - 2 * popup.pad
                active: popup.visible
                sourceComponent: bar.menu === "keys" ? keysMenu : bar.menu === "quality" ? qualityMenu
                               : bar.menu === "more" ? moreMenu : null
            }
        }
    }

    // ---- the round button (like Parsec's) and its menu as a list ----

    function spotLeft(sx) { return fabMargin + sx * Math.max(0, width - fabSize - 2 * fabMargin); }
    function spotTop(sy) { return fabMargin + sy * Math.max(0, height - fabSize - 2 * fabMargin); }

    Rectangle {
        id: fab
        objectName: "simpleFab"
        visible: bar.floating && !bar.pointerLocked
        property bool dragging: false
        x: bar.spotLeft(bar.spotX)
        y: bar.spotTop(bar.spotY)
        width: bar.fabSize
        height: bar.fabSize
        radius: width / 2
        scale: dragging ? 1.08 : 1
        color: Theme.live.surfaceA(0.6)
        border.width: 1
        border.color: Theme.live.ink(0.15)
        opacity: fabArea.containsMouse || bar.panelOpen || dragging ? 1 : 0.45
        Behavior on opacity { NumberAnimation { duration: 200 } }
        Behavior on scale { NumberAnimation { duration: 150 } }
        Accessible.role: Accessible.Button
        Accessible.name: I18n.t("Menu")

        // The Lunaris mark: two displays.
        Icon {
            anchors.centerIn: parent
            size: 26
            strokeWidth: 1.9
            color: Theme.live.textStrong
            path: "M12 9V6a1 1 0 0 1 1-1h8a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-3 M3 9h10a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1z M8 17v3 M5.5 20h5"
        }
        Rectangle {
            x: parent.width - width - 1
            y: parent.height - height - 1
            width: 10
            height: 10
            radius: 5
            color: bar.streaming ? "#22c55e" : Theme.live.ink(0.35)
            border.width: 2
            border.color: Theme.live.surface
        }
        Rectangle {
            visible: bar.chatUnread > 0
            x: parent.width - width + 4
            y: -4
            width: Math.max(16, fabBadge.implicitWidth + 8)
            height: 16
            radius: 8
            color: Theme.live.danger
            Text { id: fabBadge; anchors.centerIn: parent; text: bar.chatUnread > 9 ? "9+" : bar.chatUnread; color: "#ffffff"; font.pixelSize: 10; font.bold: true }
        }
        MouseArea {
            id: fabArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: fab.dragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor
            property real startX: 0
            property real startY: 0
            property real fabX: 0
            property real fabY: 0
            onPressed: (mouse) => {
                var p = mapToItem(bar, mouse.x, mouse.y);
                startX = p.x; startY = p.y; fabX = fab.x; fabY = fab.y;
            }
            onPositionChanged: (mouse) => {
                if (!pressed) return;
                var p = mapToItem(bar, mouse.x, mouse.y);
                var dx = p.x - startX;
                var dy = p.y - startY;
                // A press that moved less than this is a click (streamBar.ts DRAG_SLOP_PX).
                if (!fab.dragging && Math.sqrt(dx * dx + dy * dy) < 5) return;
                if (!fab.dragging) { fab.dragging = true; bar.menu = ""; bar.panelOpen = false; }
                fab.x = Math.max(bar.fabMargin, Math.min(Math.max(bar.fabMargin, bar.width - bar.fabSize - bar.fabMargin), fabX + dx));
                fab.y = Math.max(bar.fabMargin, Math.min(Math.max(bar.fabMargin, bar.height - bar.fabSize - bar.fabMargin), fabY + dy));
            }
            onReleased: {
                if (fab.dragging) {
                    fab.dragging = false;
                    var rw = Math.max(0, bar.width - bar.fabSize - 2 * bar.fabMargin);
                    var rh = Math.max(0, bar.height - bar.fabSize - 2 * bar.fabMargin);
                    var sx = rw > 0 ? Math.max(0, Math.min(1, (fab.x - bar.fabMargin) / rw)) : 0;
                    var sy = rh > 0 ? Math.max(0, Math.min(1, (fab.y - bar.fabMargin) / rh)) : 0;
                    bar.spotMoved(sx, sy);
                    // Bound again to the spot (a resized window keeps it in place).
                    fab.x = Qt.binding(function () { return bar.spotLeft(bar.spotX); });
                    fab.y = Qt.binding(function () { return bar.spotTop(bar.spotY); });
                } else {
                    bar.menu = "";
                    bar.panelOpen = !bar.panelOpen;
                }
            }
            onCanceled: {
                fab.dragging = false;
                fab.x = Qt.binding(function () { return bar.spotLeft(bar.spotX); });
                fab.y = Qt.binding(function () { return bar.spotTop(bar.spotY); });
            }
        }
    }

    Rectangle {
        id: panel
        objectName: "simplePanel"
        visible: bar.floating && bar.panelOpen
        // Toward the larger side of the area (streamBar.ts menuSide).
        readonly property bool opensRight: bar.spotX <= 0.5
        readonly property bool opensDown: bar.spotY <= 0.5
        readonly property real room: opensDown ? bar.height - fab.y - bar.fabSize - 8 - bar.fabMargin : fab.y - 8 - bar.fabMargin
        width: 290
        height: Math.min(panelLoader.height + 16, Math.max(160, room))
        x: opensRight ? fab.x : fab.x + bar.fabSize - width
        y: opensDown ? fab.y + bar.fabSize + 8 : fab.y - 8 - height
        radius: 14
        color: Theme.live.surfaceA(0.97)
        border.width: 1
        border.color: Theme.live.border
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; hoverEnabled: true }
        Flickable {
            anchors.fill: parent
            anchors.margins: 8
            contentHeight: panelLoader.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Loader {
                id: panelLoader
                active: bar.floating && bar.panelOpen
                sourceComponent: content
            }
        }
    }
}
