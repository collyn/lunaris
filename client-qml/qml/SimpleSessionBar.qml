import QtQuick

// The session bar: a few labelled buttons, each group of controls behind a
// click (Special keys, Mouse, Picture, More). The one bar of a session: every
// stream setting is in its menus. It grew from the web client's Simple bar
// (web/src/components/SimpleToolbar.tsx, its sizes and colours from
// web/src/App.css ".simple-*" and ".stream-submenu*"). It sits at the top,
// down the left or right edge (icons only), or behind a round button that
// can be dragged anywhere and opens the whole menu as a list
// (web/src/streamBar.ts).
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
    // The stream's settings (StreamSettings.qml): read here, changed by
    // `qualityPicked` and `settingPicked`.
    property var settings: null
    // "auto" | "smooth" | "sharp" | "custom"
    readonly property string quality: settings ? settings.quality : "auto"
    property string hostOs: "unknown"
    // The host's screens as it lists them ([{id, name, width, height,
    // refresh_rate, is_primary}]; id "virtual": the screen it can make for
    // a stream), and the one this session asked for ("" its main one,
    // "virtual" or "virtual:alone").
    property var displays: []
    // The codecs that can be chosen ("h264", "h265", "av1"; bridge
    // usableCodecs); empty: not known yet, all offered.
    property var usableCodecs: []
    property string askedDisplay: ""
    readonly property bool virtualShown: askedDisplay.indexOf("virtual") === 0
    // A Mac leaves its monitors as they are beside the virtual screen.
    readonly property bool monitorsOffOffered: hostOs !== "macos"
    // What the virtual screen's page has chosen, until it is opened.
    property int virtualFps: 60
    property string virtualOthers: "keep"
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
    // The sessions on the computer (bridge viewersUpdated): [{id, name,
    // client, ip, started_ms, you}], and whether this one may end others'.
    property var sessions: []
    property bool sessionsCanEnd: false
    // The session whose End was pressed once (a second press ends it).
    property string endAsked: ""
    property bool statsOn: false
    // Linux: V-Sync can be switched (main.qml vsyncSwitchable).
    property bool vsyncOffered: false
    property bool vsyncOn: false
    // The chat panel (ChatPanel.qml): shown, and the lines not read yet.
    property bool chatOpen: false
    // Reached by its ID: only what that computer said it takes.
    property bool chatOffered: true
    property bool filesOffered: true
    property int chatUnread: 0

    signal chatToggled()
    signal filesRequested()
    // Qt key codes, in the order pressed.
    signal keysRequested(var keys)
    signal qualityPicked(string preset)
    // One stream setting, by its name in StreamSettings.qml.
    signal settingPicked(string name, var value)
    // Another of the host's screens, and its virtual screen at `fps` with
    // its monitors "keep" or "off".
    signal displayPicked(string id)
    signal virtualOpened(int fps, string others)
    signal fullscreenToggled()
    signal soundToggled()
    signal lockToggled()
    signal localCursorToggled()
    signal gameMouseToggled()
    // The Sessions list is open (asked for again while it is) / one ends.
    signal sessionsOpened()
    signal sessionEndRequested(string id)
    signal statsToggled()
    signal vsyncToggled()
    signal pinnedToggled()
    signal placePicked(string place)
    signal spotMoved(real x, real y)
    signal sessionSettingsRequested()
    signal endRequested()
    // Hidden by the user ("Hide this bar").
    signal collapsed()

    // ---- state ----
    // Slid in (top, left, right). The round button is always there.
    property bool shown: false
    // "" | "keys" | "mouse" | "screen" | "picture" | "more"
    property string menu: ""
    // The setting whose choices the open menu lists instead of its lines
    // ("" for the lines): "quality", "resolution", "fps", "bitrate", "codec",
    // "chroma", "renderBackend", "mouseQueue", "inputProtocol".
    property string sub: ""
    onMenuChanged: sub = ""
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
    // ---- the settings with a list of choices ----
    function subTitle(name) {
        return name === "quality" ? I18n.t("Picture quality") : name === "resolution" ? I18n.t("Resolution")
             : name === "fps" ? I18n.t("Frame rate") : name === "bitrate" ? I18n.t("Bitrate")
             : name === "codec" ? I18n.t("Codec") : name === "chroma" ? I18n.t("Chroma")
             : name === "renderBackend" ? I18n.t("Decoder") : name === "mouseQueue" ? I18n.t("Mouse queue limit")
             : I18n.t("Input protocol");
    }
    // [{ value, label, small }]
    function choices(name) {
        if (!settings) return [];
        if (name === "quality")
            return StreamOptions.qualityPresets.map(function (q) {
                return { value: q, label: q === "auto" ? I18n.t("Automatic (recommended)") : qualityName(q), small: qualityHelp(q) };
            });
        if (name === "resolution")
            return [{ value: "native", label: I18n.t("Native"), small: I18n.t("The remote screen's own size") },
                    { value: "screen", label: I18n.t("This screen"), small: I18n.t("As large as the screen you are looking at") }].concat(
                StreamOptions.resolutions.map(function (r) { return { value: r.value, label: r.label, small: r.value.replace("x", " × ") }; }));
        if (name === "fps")
            return settings.fpsPresets.map(function (f) { return { value: f, label: f + " FPS", small: "" }; });
        if (name === "bitrate")
            return StreamOptions.autoBitrates.map(function (a) { return { value: a.value, label: I18n.t(a.label), small: I18n.t(a.small) }; }).concat(
                StreamOptions.bitrates.map(function (b) { return { value: b, label: StreamOptions.bitrateLabel(b), small: "" }; }));
        if (name === "codec")
            return StreamOptions.codecs.map(function (c) {
                var usable = c.value === "auto" || usableCodecs.length === 0 || usableCodecs.indexOf(c.value) !== -1;
                return { value: c.value, label: c.label, small: usable ? "" : I18n.t("Not supported by this computer"), enabled: usable };
            });
        if (name === "chroma")
            return StreamOptions.chromas.map(function (c) {
                return { value: c.value, label: c.label,
                         small: c.value === "444" ? I18n.t("4:4:4 keeps coloured text sharp. H.264 only, encoded on NVIDIA or the CPU and decoded on the CPU here.") : "" };
            });
        if (name === "renderBackend")
            return [{ value: "auto_gpu", label: I18n.t("Auto (GPU)"), small: "" },
                    { value: "native_gpu", label: I18n.t("Prefer native GPU"), small: "" },
                    { value: "software", label: I18n.t("Software"), small: "" }];
        if (name === "mouseQueue")
            return StreamOptions.mouseQueues.map(function (q) { return { value: q, label: q + " B", small: "" }; });
        if (name === "inputProtocol")
            return [{ value: "webrtc", label: "WebRTC (SCTP)", small: "" }, { value: "webtransport", label: "WebTransport", small: "" }];
        return [];
    }
    function isVirtual(d) { return String(d.id) === "virtual"; }
    function screenName(d) { return isVirtual(d) ? I18n.t("Virtual screen") : String(d.name || d.id); }
    function screenMode(d) {
        if (isVirtual(d)) return I18n.t("A screen made for this stream");
        if (!(d.width > 0)) return "";
        return d.width + " × " + d.height + (d.refresh_rate > 0 ? " · " + Math.round(d.refresh_rate) + " Hz" : "");
    }
    function screenShown(d) {
        if (isVirtual(d)) return virtualShown;
        if (virtualShown) return false;
        return askedDisplay === "" ? d.is_primary === true : askedDisplay === String(d.id);
    }
    function openVirtualPage() {
        virtualFps = settings ? settings.fps : 60;
        virtualOthers = askedDisplay === "virtual:alone" && monitorsOffOffered ? "off" : "keep";
        sub = "virtual";
    }
    // Shown already as the page has it: nothing to open.
    function virtualSame() {
        return virtualShown && settings && settings.fps === virtualFps
            && (!monitorsOffOffered || (askedDisplay === "virtual:alone") === (virtualOthers === "off"));
    }

    function currentOf(name) {
        if (!settings) return "";
        return name === "quality" ? quality : settings[name];
    }
    // The current choice, for the setting's line.
    function valueLabel(name) {
        if (name === "quality") return qualityName(quality);
        var list = choices(name), now = currentOf(name);
        for (var i = 0; i < list.length; i++)
            if (list[i].value === now) return list[i].label;
        return "";
    }
    function pick(name, value) {
        if (name === "quality") qualityPicked(value);
        else settingPicked(name, value);
        // Back to the menu's lines, which show what is chosen now.
        sub = "";
    }

    // "Web browser · 10.0.0.5 · 5 min ago" (web/src/viewerSessions.ts).
    function sessionDetail(v) {
        var parts = [I18n.t(v.client === "web" ? "Web browser" : "Lunaris app")];
        if (v.ip) parts.push(v.ip);
        var s = Math.max(0, Math.floor((Date.now() - Number(v.started_ms || 0)) / 1000));
        if (Number(v.started_ms) > 0)
            parts.push(s < 60 ? I18n.t("just now") : s < 3600 ? I18n.t("%1 min ago").arg(Math.floor(s / 60))
                       : s < 86400 ? I18n.t("%1 h ago").arg(Math.floor(s / 3600)) : I18n.t("%1 d ago").arg(Math.floor(s / 86400)));
        return parts.join(" · ");
    }
    function openSessions() {
        endAsked = "";
        sub = "sessions";
        sessionsOpened();
    }

    function placeName(pl) {
        return pl === "top" ? I18n.t("Top") : pl === "left" ? I18n.t("Left")
             : pl === "right" ? I18n.t("Right") : I18n.t("Round button");
    }

    // The key combinations offered.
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
            justHidden.restart();
        }
    }
    // The bar went just as the pointer came for it: that click opens it
    // again, and is not a click on the remote computer.
    Timer { id: justHidden; interval: 1200 }
    MouseArea {
        objectName: "barJustHidden"
        x: pill.restX; y: pill.restY; width: pill.width; height: pill.height
        enabled: justHidden.running && !bar.shown
        visible: enabled
        acceptedButtons: Qt.AllButtons
        onPressed: bar.open()
    }

    // A click elsewhere closes the open menu (and the list).
    MouseArea {
        objectName: "barClickAway"
        anchors.fill: parent
        enabled: bar.menu !== "" || bar.panelOpen
        // Not in the scene without a menu: a MouseArea that is only not
        // `enabled` still gives the window its pointer (an arrow), and this
        // one lies over the whole picture, above the stream's own area: the
        // host's pointer was never shown, and the system's never hidden.
        visible: enabled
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
        // One of the window's buttons (full screen, close), drawn
        // as a window's title bar has them: a thin glyph on a wide button,
        // the close one red under the pointer. In the list they are lines
        // like the others.
        property bool caption: false
        property bool closing: false
        readonly property bool captionLook: caption && !bar.floating
        // A count in its corner (new chat lines), 0 for none.
        property int badge: 0
        signal clicked()

        readonly property bool showLabel: bar.floating || (!bar.vertical && !iconOnly && (!bar.compact || danger))
        readonly property bool showCaret: caret && !bar.vertical && (bar.floating || !iconOnly)
        readonly property real pad: bar.floating ? 9.6 : bar.compact ? 8 : 10.4
        readonly property color ink: danger ? "#ffffff"
            : captionLook ? (closing && area.containsMouse ? "#ffffff" : Theme.live.textStrong)
            : (active || area.containsMouse) ? Theme.live.accentFg
            : (iconOnly && !bar.floating) ? Theme.live.ink(0.7) : Theme.live.textStrong

        width: bar.floating ? bar.listWidth : bar.vertical ? 36
             : captionLook ? 40 : iconOnly ? 32 : row.implicitWidth + 2 * pad
        height: bar.floating || bar.vertical ? 36 : 32
        radius: captionLook ? 6 : 8
        color: danger ? (area.containsMouse ? "#b91c1c" : Theme.live.danger)
             : captionLook ? (area.containsMouse ? (closing ? "#e81123" : Theme.live.ink(0.1)) : "transparent")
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

    // A line of a menu: a label, a smaller line under it, and at its right
    // a switch, the current choice with an arrow (it opens the choices), or
    // a check mark (the choice taken).
    component MenuRow: Rectangle {
        id: line
        property string label: ""
        property string small: ""
        property bool hasSwitch: false
        property bool on: false
        property bool hasArrow: false
        property string value: ""
        property bool checked: false
        // "‹ Title": back to the menu's lines.
        property bool back: false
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
            x: line.back ? 30 : 10
            width: parent.width - x - 10 - (line.hasSwitch ? 42 : line.hasArrow ? trail.width + 8 : line.checked ? 26 : 0)
            spacing: 2
            Text {
                width: parent.width
                text: line.label
                color: line.back ? Theme.live.textMuted : Theme.live.textStrong
                font.pixelSize: line.back ? 12 : 14
                font.weight: line.checked ? Font.DemiBold : Font.Normal
                wrapMode: Text.Wrap
            }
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
        Icon {
            visible: line.back
            anchors.verticalCenter: parent.verticalCenter
            x: 10
            size: 12
            strokeWidth: 3
            color: Theme.live.textMuted
            path: "M15 6l-6 6 6 6"
        }
        Row {
            id: trail
            visible: line.hasArrow
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            anchors.rightMargin: 8
            spacing: 4
            Text { anchors.verticalCenter: parent.verticalCenter; text: line.value; color: Theme.live.textMuted; font.pixelSize: 13 }
            Icon { anchors.verticalCenter: parent.verticalCenter; size: 12; strokeWidth: 3; color: Theme.live.ink(0.45); path: "M9 6l6 6-6 6" }
        }
        Icon {
            visible: line.checked
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            anchors.rightMargin: 10
            size: 14
            strokeWidth: 3
            color: Theme.live.accentFg
            path: "M5 12l5 5 9-10"
        }
        MouseArea {
            id: lineArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: line.enabled ? Qt.PointingHandCursor : Qt.ForbiddenCursor
            onClicked: line.clicked()
        }
    }

    // A setting's line: its name, the current choice, and the way to the choices.
    component SettingLine: MenuRow {
        property string name: ""
        objectName: "setting-" + name
        label: bar.subTitle(name)
        hasArrow: true
        value: bar.valueLabel(name)
        onClicked: bar.sub = name
    }

    // The pointer speed while it is locked (ViewPrefs.mouseSpeed, 10-300 %):
    // a slider in the Mouse menu, under the queue limit.
    component SpeedLine: Item {
        id: speed
        readonly property int lo: 10
        readonly property int hi: 300
        readonly property real frac: (ViewPrefs.mouseSpeed - lo) / (hi - lo)
        objectName: "setting-mouseSpeed"
        height: speedLabels.height + 34
        activeFocusOnTab: true
        Accessible.role: Accessible.Slider
        Accessible.name: I18n.t("Pointer speed in games")
        function setFrom(x) {
            var f = Math.max(0, Math.min(1, (x - track.x) / track.width));
            ViewPrefs.mouseSpeed = Math.round((lo + f * (hi - lo)) / 5) * 5;
        }
        Keys.onLeftPressed: ViewPrefs.mouseSpeed = Math.max(lo, ViewPrefs.mouseSpeed - 5)
        Keys.onRightPressed: ViewPrefs.mouseSpeed = Math.min(hi, ViewPrefs.mouseSpeed + 5)
        Column {
            id: speedLabels
            x: 10
            y: 8
            width: parent.width - 20
            spacing: 2
            Item {
                width: parent.width
                height: speedTitle.implicitHeight
                Text { id: speedTitle; text: I18n.t("Pointer speed in games"); color: Theme.live.textStrong; font.pixelSize: 14 }
                Text { anchors.right: parent.right; text: ViewPrefs.mouseSpeed + "%"; color: Theme.live.textMuted; font.pixelSize: 13 }
            }
            Text {
                width: parent.width
                text: I18n.t("While the pointer is locked (games). 100% moves as on this computer.")
                color: Theme.live.textMuted
                font.pixelSize: 12
                wrapMode: Text.Wrap
            }
        }
        Rectangle {
            id: track
            x: 18
            width: parent.width - 36
            y: parent.height - 15
            height: 4
            radius: 2
            color: Theme.live.ink(0.2)
            Rectangle { width: parent.width * speed.frac; height: parent.height; radius: 2; color: Theme.live.accentFg }
            Rectangle {
                x: parent.width * speed.frac - width / 2
                anchors.verticalCenter: parent.verticalCenter
                width: 14
                height: 14
                radius: 7
                color: "#ffffff"
                border.color: Theme.live.accentFg
                border.width: speed.activeFocus ? 3 : 2
            }
        }
        MouseArea {
            x: track.x - 10
            width: track.width + 20
            y: track.y - 10
            height: 24
            preventStealing: true
            onPressed: (mouse) => { speed.forceActiveFocus(); speed.setFrom(mouse.x + x); }
            onPositionChanged: (mouse) => { if (pressed) speed.setFrom(mouse.x + x); }
        }
    }

    // The sessions on the computer (`bar.sub` "sessions", in the More
    // menu): who, from what and where, since when; an administrator ends
    // another's with End, pressed twice.
    Component {
        id: sessionsList
        Column {
            spacing: 2
            MenuRow {
                objectName: "sessionsBack"
                width: parent.width
                back: true
                label: I18n.t("Sessions")
                onClicked: bar.sub = ""
            }
            Text {
                visible: bar.sessions.length === 0
                x: 10
                width: parent.width - 20
                text: I18n.t("Loading…")
                color: Theme.live.textMuted
                font.pixelSize: 13
            }
            Repeater {
                model: bar.sessions
                Item {
                    id: sessionRow
                    objectName: "session-" + modelData.id
                    readonly property bool endable: bar.sessionsCanEnd && !modelData.you
                    width: parent.width
                    height: sessionTexts.implicitHeight + 16
                    Column {
                        id: sessionTexts
                        anchors.verticalCenter: parent.verticalCenter
                        x: 10
                        width: parent.width - 20 - (sessionRow.endable ? endButton.width + 8 : 0)
                        spacing: 2
                        Text {
                            width: parent.width
                            text: modelData.name + (modelData.you ? " · " + I18n.t("You") : "")
                            color: Theme.live.textStrong
                            font.pixelSize: 14
                            font.weight: modelData.you ? Font.DemiBold : Font.Normal
                            elide: Text.ElideRight
                        }
                        Text {
                            width: parent.width
                            text: bar.sessionDetail(modelData)
                            color: Theme.live.textMuted
                            font.pixelSize: 12
                            wrapMode: Text.Wrap
                        }
                    }
                    Rectangle {
                        id: endButton
                        objectName: "endSession-" + modelData.id
                        readonly property bool asked: bar.endAsked === modelData.id
                        visible: sessionRow.endable
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        width: endLabel.implicitWidth + 20
                        height: 28
                        radius: 6
                        color: asked ? "#d9534f" : (endArea.containsMouse ? Theme.live.ink(0.1) : Theme.live.ink(0.05))
                        border.width: 1
                        border.color: asked ? "#d9534f" : Theme.live.ink(0.15)
                        Accessible.role: Accessible.Button
                        Accessible.name: endLabel.text
                        Text {
                            id: endLabel
                            anchors.centerIn: parent
                            text: endButton.asked ? I18n.t("End?") : I18n.t("End")
                            color: endButton.asked ? "white" : Theme.live.textStrong
                            font.pixelSize: 13
                        }
                        MouseArea {
                            id: endArea
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (endButton.asked) {
                                    bar.endAsked = "";
                                    bar.sessionEndRequested(modelData.id);
                                } else {
                                    bar.endAsked = modelData.id;
                                }
                            }
                        }
                    }
                }
            }
            Text {
                x: 10
                width: parent.width - 20
                visible: bar.sessions.length > 0
                text: bar.sessionsCanEnd ? I18n.t("Press End twice to end that person's session.")
                                         : I18n.t("Only an administrator or the manager of this computer's group can end another session.")
                color: Theme.live.textMuted
                font.pixelSize: 12
                wrapMode: Text.Wrap
            }
        }
    }

    // The choices of the setting `bar.sub`, in place of the menu's lines.
    Component {
        id: choiceList
        Column {
            spacing: 2
            MenuRow {
                objectName: "choiceBack"
                width: parent.width
                back: true
                label: bar.subTitle(bar.sub)
                onClicked: bar.sub = ""
            }
            Repeater {
                model: bar.choices(bar.sub)
                MenuRow {
                    objectName: "choice-" + modelData.value
                    width: parent.width
                    label: modelData.label
                    small: modelData.small
                    checked: bar.currentOf(bar.sub) === modelData.value
                    enabled: modelData.enabled !== false
                    onClicked: bar.pick(bar.sub, modelData.value)
                }
            }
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
        id: mouseMenu
        Column {
            spacing: 2
            Loader { width: parent.width; active: bar.sub !== ""; visible: active; sourceComponent: choiceList }
            Column {
                width: parent.width
                visible: bar.sub === ""
                spacing: 2
                MenuRow {
                    width: parent.width
                    objectName: "lockRow"
                    label: I18n.t("Lock the pointer")
                    small: I18n.t("For games: hold Esc to release it")
                    hasSwitch: true
                    on: bar.pointerLocked
                    onClicked: { bar.closeMenus(); bar.lockToggled(); }
                }
                MenuRow {
                    width: parent.width
                    visible: bar.gameMouseOffered
                    objectName: "gameMouseRow"
                    label: I18n.t("Game mouse")
                    small: bar.gameMouseWhy !== "" ? bar.gameMouseWhy : I18n.t("For games with an anti-cheat")
                    hasSwitch: true
                    on: bar.gameMouseOn
                    // On: the pointer is locked in the picture, the menu is in the way.
                    onClicked: { bar.gameMouseToggled(); if (bar.pointerLocked) bar.closeMenus(); }
                }
                MenuRow { width: parent.width; label: I18n.t("Local cursor"); hasSwitch: true; on: bar.localCursorOn; onClicked: bar.localCursorToggled() }
                MenuSeparator { width: parent.width }
                SettingLine { width: parent.width; name: "mouseQueue" }
                SpeedLine { width: parent.width }
                SettingLine { width: parent.width; name: "inputProtocol" }
            }
        }
    }

    // The host's screens; the virtual one opens a page: its frame rate and
    // what becomes of the host's monitors, then "Open".
    Component {
        id: screenMenu
        Column {
            spacing: 2
            Column {
                objectName: "screenList"
                width: parent.width
                visible: bar.sub !== "virtual"
                spacing: 2
                Repeater {
                    model: bar.displays
                    MenuRow {
                        objectName: "screen-" + modelData.id
                        width: parent.width
                        label: bar.screenName(modelData)
                        small: bar.screenMode(modelData)
                        checked: bar.screenShown(modelData) && !bar.isVirtual(modelData)
                        hasArrow: bar.isVirtual(modelData)
                        value: bar.isVirtual(modelData) && bar.virtualShown ? I18n.t("On") : ""
                        onClicked: {
                            if (bar.isVirtual(modelData)) { bar.openVirtualPage(); return; }
                            if (!bar.screenShown(modelData)) bar.displayPicked(String(modelData.id));
                            bar.closeMenus();
                        }
                    }
                }
            }
            Column {
                width: parent.width
                visible: bar.sub === "virtual"
                spacing: 2
                MenuRow { objectName: "virtualBack"; width: parent.width; back: true; label: I18n.t("Virtual screen"); onClicked: bar.sub = "" }
                MenuTitle { text: I18n.t("Frame rate") }
                Repeater {
                    model: bar.settings ? bar.settings.fpsPresets : []
                    MenuRow {
                        objectName: "virtualFps-" + modelData
                        width: parent.width
                        label: modelData + " FPS"
                        checked: bar.virtualFps === modelData
                        onClicked: bar.virtualFps = modelData
                    }
                }
                MenuTitle { visible: bar.monitorsOffOffered; text: I18n.t("The computer's monitors") }
                MenuRow {
                    objectName: "virtualOthers-keep"
                    width: parent.width
                    visible: bar.monitorsOffOffered
                    label: I18n.t("As they are")
                    checked: bar.virtualOthers === "keep"
                    onClicked: bar.virtualOthers = "keep"
                }
                MenuRow {
                    objectName: "virtualOthers-off"
                    width: parent.width
                    visible: bar.monitorsOffOffered
                    label: I18n.t("Off")
                    small: I18n.t("Windows open on the virtual screen; the monitors come back when the stream ends.")
                    checked: bar.virtualOthers === "off"
                    onClicked: bar.virtualOthers = "off"
                }
                MenuSeparator { width: parent.width }
                MenuRow {
                    objectName: "virtualOpen"
                    width: parent.width
                    enabled: !bar.virtualSame()
                    label: I18n.t("Open the virtual screen")
                    onClicked: {
                        bar.virtualOpened(bar.virtualFps, bar.monitorsOffOffered ? bar.virtualOthers : "keep");
                        bar.closeMenus();
                    }
                }
            }
        }
    }

    Component {
        id: pictureMenu
        Column {
            spacing: 2
            Loader { width: parent.width; active: bar.sub !== ""; visible: active; sourceComponent: choiceList }
            Column {
                width: parent.width
                visible: bar.sub === ""
                spacing: 2
                SettingLine { width: parent.width; name: "quality" }
                MenuSeparator { width: parent.width }
                SettingLine { width: parent.width; name: "resolution" }
                SettingLine { width: parent.width; name: "fps" }
                SettingLine { width: parent.width; name: "bitrate" }
                SettingLine { width: parent.width; name: "codec" }
                SettingLine { width: parent.width; name: "chroma" }
                SettingLine { width: parent.width; name: "renderBackend" }
                MenuSeparator { width: parent.width }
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
            }
        }
    }

    Component {
        id: moreMenu
        Column {
            spacing: 2
            Loader { width: parent.width; active: bar.sub === "sessions"; visible: active; sourceComponent: sessionsList }
            Column {
                width: parent.width
                spacing: 2
                visible: bar.sub === ""
                MenuRow { width: parent.width; label: I18n.t("Sound"); hasSwitch: true; on: bar.soundOn; onClicked: bar.soundToggled() }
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
                MenuRow { objectName: "sessionsLine"; width: parent.width; label: I18n.t("Sessions"); hasArrow: true; value: bar.sessions.length > 0 ? String(bar.sessions.length) : ""; onClicked: bar.openSessions() }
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
                visible: bar.chatOffered
                glyph: "M21 12a8 8 0 0 1-11.8 7L4 20l1.1-4.6A8 8 0 1 1 21 12z"
                label: I18n.t("Chat")
                active: bar.chatOpen
                badge: bar.chatUnread
                onClicked: { bar.closeMenus(); bar.chatToggled(); }
            }

            BarButton {
                objectName: "simpleFilesButton"
                visible: bar.filesOffered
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
                id: mouseButton
                objectName: "simpleMouseButton"
                glyph: "M12 3a5 5 0 0 1 5 5v8a5 5 0 0 1-10 0V8a5 5 0 0 1 5-5z M12 7v3"
                glyphStroke: 2.2
                label: I18n.t("Mouse")
                caret: true
                active: bar.menu === "mouse" || bar.gameMouseOn || bar.pointerLocked
                onClicked: bar.toggleMenu("mouse", mouseButton)
            }
            InlineMenu { menuId: "mouse"; content: mouseMenu }

            BarButton {
                id: screenButton
                objectName: "simpleScreenButton"
                visible: bar.displays.length > 1
                glyph: "M3 4h18v12H3z M8 20h8 M12 16v4"
                label: I18n.t("Screen")
                caret: true
                active: bar.menu === "screen"
                onClicked: bar.toggleMenu("screen", screenButton)
            }
            InlineMenu { menuId: "screen"; content: screenMenu }

            BarButton {
                id: pictureButton
                objectName: "simplePictureButton"
                glyph: "M18 20V10 M12 20V4 M6 20v-6"
                label: I18n.t("Picture")
                caret: true
                active: bar.menu === "picture"
                onClicked: bar.toggleMenu("picture", pictureButton)
            }
            InlineMenu { menuId: "picture"; content: pictureMenu }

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
            // The window's buttons, as a title bar has them.
            BarButton {
                objectName: "simpleFullscreenButton"
                caption: true
                iconOnly: true
                glyphSize: 14
                glyphStroke: 1.6
                glyph: bar.fullScreen ? "M8 8V5h11v11h-3 M5 8h11v11H5z" : "M5 5h14v14H5z"
                label: bar.fullScreen ? I18n.t("Exit full screen") : I18n.t("Full screen")
                onClicked: { bar.closeMenus(); bar.fullscreenToggled(); }
            }
            Item {
                // The list: End in the middle, a little apart.
                width: endButton.width
                height: endButton.height + (bar.floating ? 4 : 0)
                BarButton {
                    id: endButton
                    objectName: "simpleEndButton"
                    y: bar.floating ? 4 : 0
                    caption: true
                    closing: true
                    iconOnly: !bar.floating
                    danger: bar.floating
                    glyphSize: 14
                    glyphStroke: bar.floating ? 2.8 : 1.6
                    glyph: "M6 6l12 12 M18 6L6 18"
                    label: I18n.t("End the session")
                    onClicked: bar.endRequested()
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
        readonly property real wanted: bar.menu === "keys" ? 240 : bar.sub === "quality" || bar.sub === "chroma" ? 320 : 290
        readonly property real pad: 6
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
                sourceComponent: bar.menu === "keys" ? keysMenu : bar.menu === "mouse" ? mouseMenu
                               : bar.menu === "picture" ? pictureMenu : bar.menu === "screen" ? screenMenu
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
