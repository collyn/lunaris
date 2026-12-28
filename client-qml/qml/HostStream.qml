import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// "Stream settings" of one computer, laid out as the web page's
// (web/src/components/StreamSettingsDialog.tsx): the sections on the left,
// their explained lines on the right.
//
// Two kinds of settings are in it, and each section says which it shows:
// the computer's own (`values`, kept by stream_memory.rs: they count for the
// sessions opened from this app) and this device's (`device`: ViewPrefs, for
// every computer). Nothing is kept before "Save".
DialogFrame {
    id: dialog
    objectName: "hostStream"
    property var home: null
    /// The computers listed (HomeView.hosts), and the one asked about.
    property var hosts: []
    property string of: ""
    property string name: ""
    readonly property var computer: computerOf(hosts, of)
    readonly property bool byId: /^\d{12}$/.test(of)
    /// Shown through another computer (VNC, Sunshine…).
    readonly property bool through: of.indexOf("/") >= 0
    readonly property string os: String(lists.os || computer.os || "")
    /// What it has to choose from (`state().lists`).
    property var lists: ({})

    property var values: ({})
    readonly property var more: values.more || ({})
    readonly property var windows: more.windows || ({})
    readonly property string display: more.display || "default"
    readonly property bool virtual: display.indexOf("virtual") === 0
    property var device: ({})
    property bool gameMouse: false
    property string part: "video"
    property real hz: 60
    property string systemKeys: "grab"
    readonly property bool narrow: width < 640
    /// The advanced sections and lines are shown (as they were left).
    readonly property bool advanced: ViewPrefs.advancedStream
    function fold() {
        var hides = parts.some(function (p) { return p.advanced && p.id === part; });
        ViewPrefs.advancedStream = !advanced;
        if (hides) part = "video";
    }

    readonly property var parts: [
        { id: "video", label: "Video", icon: "monitor" },
        { id: "display", label: "Display", icon: "display" },
        { id: "audio", label: "Audio", icon: "volume" },
        { id: "sharing", label: "Clipboard & files", icon: "clipboard" },
        { id: "controllers", label: "Controllers", icon: "gamepad", hidden: byId },
        // What most people never need: folded away.
        { id: "network", label: "Network", icon: "network", advanced: true },
        { id: "input", label: "Input", icon: "keyboard", advanced: true },
        { id: "host", label: "Remote computer", icon: "server", advanced: true },
        { id: "apps", label: "Application windows", icon: "windows", advanced: true, hidden: through || byId }
    ].filter(function (p) { return !p.hidden; })
    readonly property string partName: parts.filter(function (p) { return p.id === part; }).map(function (p) { return I18n.t(p.label); })[0] || ""

    width: Math.min(900, (parent ? parent.width : 900) - 24)
    height: Math.min(680, (parent ? parent.height : 680) - 24)
    padding: 0
    topPadding: 0
    // A press beside it must not lose what was changed.
    closePolicy: Popup.CloseOnEscape

    function computerOf(all, id) {
        for (var i = 0; i < (all || []).length; i++) if (String(all[i].id) === id) return all[i];
        return ({});
    }
    readonly property var deviceKeys: ["displayMode", "showStats", "audioEnabled", "volume", "hostMute", "hostPrivacy", "recordMicrophone",
        "clipboardSync", "fileTransfer", "gamepad", "mouseSpeed", "systemKeys", "vsync"]

    function ask(id, called) {
        of = id;
        name = called;
        part = "video";
        try { values = JSON.parse(home.streamOf(id)); } catch (e) { values = {}; }
        var now = {};
        deviceKeys.forEach(function (k) { now[k] = ViewPrefs[k]; });
        device = now;
        gameMouse = ViewPrefs.gameMouseFor(id);
        hz = home.screenRefreshRate();
        systemKeys = home.systemKeysSupport();
        lists = {};
        home.streamOpen(id, computer.status === "Online" || computer.status === "Busy");
        read();
        open();
    }
    function read() {
        var s = {};
        try { s = JSON.parse(home.state()); } catch (e) {}
        if (s.lists && s.lists.id === of) lists = s.lists;
    }
    Connections { target: dialog.visible ? dialog.home : null; function onChanged() { dialog.read(); } }
    onClosed: { home.streamOpen("", false); }

    function merged(into, part) {
        var next = JSON.parse(JSON.stringify(into || {}));
        for (var key in part) next[key] = part[key];
        return next;
    }
    function put(part) { values = merged(values, part); }
    function putMore(part) { put({ more: merged(more, part) }); }
    function putWindows(part) { putMore({ windows: merged(merged({ width: 0, height: 0, fps: 0, bitrate: 0, codec: "" }, windows), part) }); }
    function putDevice(key, value) { var part = {}; part[key] = value; device = merged(device, part); }
    function save() {
        home.setStream(of, JSON.stringify({ width: values.width, height: values.height, fps: values.fps, bitrate: values.bitrate, codec: values.codec, more: more }));
        deviceKeys.forEach(function (k) { if (ViewPrefs[k] !== device[k]) ViewPrefs[k] = device[k]; });
        if (gameMouse !== ViewPrefs.gameMouseFor(of)) ViewPrefs.setGameMouseFor(of, gameMouse);
        close();
    }

    // ---- The choices ----
    function sizeChoice(r) { return { value: r.value, label: r.label + " (" + r.value.replace("x", " × ") + ")" }; }
    readonly property var sizes: StreamOptions.resolutions.map(sizeChoice)
    readonly property var rates: StreamOptions.fps.map(function (f) { return { value: f, label: f + " FPS" }; })
    // A value that is not on the list (chosen by an older version) is shown too.
    function bitrateChoices(now) {
        var list = StreamOptions.bitrates.slice();
        if (now > 2 && list.indexOf(now) < 0) { list.push(now); list.sort(function (a, b) { return a - b; }); }
        return list.map(function (b) { return { value: b, label: StreamOptions.bitrateLabel(b) }; });
    }
    function screenLabel(d) {
        if (d.id === "virtual") return I18n.t("Virtual screen") + " (" + I18n.t("the stream's size") + ")";
        return d.name + (d.width > 0 ? " (" + d.width + " × " + d.height + (d.refresh_rate > 0 ? ", " + Math.round(d.refresh_rate) + " Hz" : "") + ")" : "") + (d.is_primary ? " ★" : "");
    }
    readonly property var screens: {
        var list = [{ value: "default", label: I18n.t("Default") }];
        (lists.displays || []).forEach(function (d) { list.push({ value: String(d.id), label: screenLabel(d) }); });
        var now = virtual ? "virtual" : display;
        // Chosen before, not listed now (the computer has not answered yet).
        if (!list.some(function (s) { return s.value === now; })) list.push({ value: now, label: virtual ? I18n.t("Virtual screen") : now });
        return list;
    }
    readonly property var encoderNames: ({ native: "Native GPU", ffmpeg: "FFmpeg GPU", nvenc: "NVENC", amf: "AMF", qsv: "QSV", vaapi: "VAAPI", software: "Software" })
    readonly property var encoders: {
        var known = (lists.encoders || []).map(function (e) { return String(e).toLowerCase(); }).filter(function (e) { return e !== "" && e !== "auto"; });
        if (known.length === 0) known = Object.keys(encoderNames);
        if (more.encoder && known.indexOf(more.encoder) < 0) known.push(more.encoder);
        return [{ value: "", label: "Auto (recommended)" }].concat(known.filter(function (e, i) { return known.indexOf(e) === i; })
            .map(function (e) { return { value: e, label: encoderNames[e] || e }; }));
    }
    readonly property var paths: [
        { value: "auto", label: I18n.t("Automatic") + " (" + I18n.t("recommended") + ")", hint: "The best path: LAN or a VPN first, then the internet, then a relay." },
        { value: "lan", label: I18n.t("LAN / VPN only"), hint: "Only on the same network or over a VPN; never through the internet. From elsewhere it does not connect." },
        { value: "direct", label: I18n.t("Direct only"), hint: "Straight between the two computers (LAN, a VPN or the internet), never through a relay." },
        { value: "relay", label: I18n.t("Relay only"), hint: "Always through a TURN relay: when a direct path is blocked, or to test a relay.", hidden: byId }
    ].filter(function (p) { return !p.hidden; })
    readonly property var facts: {
        var c = computer, out = [[I18n.t("Name"), name]];
        if (byId) out.push([I18n.t("ID"), of.replace(/(\d{3})(?=\d)/g, "$1 ")]);
        else out.push([I18n.t("Status"), I18n.t(String(c.status || "Offline"))]);
        if (through) out.push([I18n.t("Type"), I18n.t(String(c.kind || ""))], [I18n.t("Through"), String(c.via || "")]);
        if (!byId && (c.addresses || []).length > 0) out.push([I18n.t("Address"), c.addresses.join(", ")]);
        if (os !== "") out.push([I18n.t("System"), ({ windows: "Windows", linux: "Linux", macos: "macOS" })[os] || os]);
        if (c.version) out.push([I18n.t("Agent version"), String(c.version)]);
        if (lists.gpu) out.push([I18n.t("Graphics card"), String(lists.gpu).replace(/\s*\([^()]*vendor=[^()]*\)\s*$/i, "")]);
        return out.filter(function (f) { return f[1] !== ""; });
    }

    // ---- Building blocks ----
    component Block: ColumnLayout {
        id: block
        property string title: ""
        default property alias lines: inside.data
        Layout.fillWidth: true
        spacing: 8
        Text { visible: block.title !== ""; Layout.fillWidth: true; text: block.title; color: Theme.textStrong; font.pixelSize: 15; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: inside.implicitHeight + 32
            radius: Theme.radius
            color: Theme.surface
            border.color: Theme.border
            ColumnLayout { id: inside; anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 } spacing: 18 }
        }
    }
    component Note: Text { Layout.fillWidth: true; color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap; textFormat: Text.PlainText }
    component DeviceNote: Note { text: I18n.t("For this device, with every computer.") }
    component Choice: ThemedCombo { implicitWidth: 270 }
    // Shows and hides what is advanced.
    component Fold: AbstractButton {
        id: folder
        Layout.fillWidth: true
        implicitHeight: 36
        hoverEnabled: true
        Accessible.name: text
        Accessible.checkable: true
        Accessible.checked: dialog.advanced
        onClicked: dialog.fold()
        background: Rectangle { radius: Theme.radius; color: folder.hovered ? Theme.surface2 : "transparent"; border.width: folder.visualFocus ? 2 : 0; border.color: Theme.accent }
        contentItem: RowLayout {
            spacing: 10
            Icon { Layout.leftMargin: 10; name: "chevronDown"; size: 16; rotation: dialog.advanced ? 0 : -90; color: Theme.textMuted }
            Text { Layout.fillWidth: true; Layout.rightMargin: 8; text: folder.text; color: Theme.textMuted; font.pixelSize: 13; font.weight: Font.Medium; elide: Text.ElideRight }
        }
    }
    component PartButton: AbstractButton {
        id: nav
        required property var modelData
        readonly property bool on: dialog.part === modelData.id
        objectName: "streamPart-" + modelData.id
        Layout.fillWidth: true
        implicitHeight: 40
        hoverEnabled: true
        text: I18n.t(modelData.label)
        Accessible.role: Accessible.PageTab
        Accessible.name: text
        Accessible.selected: on
        onClicked: dialog.part = modelData.id
        background: Rectangle {
            radius: Theme.radius
            color: nav.on ? Theme.surface3 : nav.hovered ? Theme.surface2 : "transparent"
            border.width: nav.visualFocus ? 2 : 0
            border.color: Theme.accent
        }
        contentItem: RowLayout {
            spacing: 10
            Icon { Layout.leftMargin: 10; name: nav.modelData.icon; size: 18; color: nav.on ? Theme.textStrong : Theme.textMuted }
            Text { Layout.fillWidth: true; Layout.rightMargin: 8; text: nav.text; color: nav.on ? Theme.textStrong : Theme.text; font.pixelSize: 14; font.weight: nav.on ? Font.DemiBold : Font.Normal; elide: Text.ElideRight }
        }
    }
    // A switch of this device.
    component Switched: SettingLine {
        id: switched
        property string key: ""
        property bool open: true
        Toggle {
            objectName: "stream-" + switched.key
            Accessible.name: switched.title
            enabled: switched.open
            opacity: enabled ? 1 : 0.5
            checkable: false
            checked: dialog.device[switched.key] === true
            onClicked: dialog.putDevice(switched.key, !checked)
        }
    }
    component Range: SettingLine {
        id: range
        property string key: ""
        property alias from: slider.from
        property alias to: slider.to
        property alias stepSize: slider.stepSize
        property bool open: true
        Slider {
            id: slider
            objectName: "stream-" + range.key
            implicitWidth: 180
            enabled: range.open
            value: dialog.device[range.key] || 0
            onMoved: dialog.putDevice(range.key, Math.round(value))
            Accessible.name: range.title
        }
    }

    contentItem: ColumnLayout {
        spacing: 0
        RowLayout {
            Layout.fillWidth: true
            Layout.margins: 16
            Layout.leftMargin: 20
            spacing: 10
            Flow {
                Layout.fillWidth: true
                spacing: 8
                Text { height: 28; verticalAlignment: Text.AlignVCenter; text: I18n.t("Stream settings"); color: dialog.narrow ? Theme.textStrong : Theme.textMuted; font.pixelSize: 16; font.weight: Font.DemiBold }
                Text { visible: !dialog.narrow; height: 28; verticalAlignment: Text.AlignVCenter; text: "›"; color: Theme.textMuted; font.pixelSize: 16 }
                Text { objectName: "hostStreamPart"; visible: !dialog.narrow; height: 28; verticalAlignment: Text.AlignVCenter; text: dialog.partName; color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.DemiBold }
                Rectangle {
                    height: 28
                    width: Math.min(Math.ceil(chip.implicitWidth) + 22, 380, parent.width)
                    radius: 14
                    color: Theme.surface2
                    border.color: Theme.border
                    RowLayout {
                        id: chip
                        anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                        spacing: 6
                        Text { objectName: "hostStreamName"; Layout.maximumWidth: 220; text: dialog.name; textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 13; font.weight: Font.Medium; elide: Text.ElideRight }
                        Text { objectName: "hostStreamAddress"; visible: text !== ""; Layout.fillWidth: true; text: dialog.byId ? "" : (dialog.computer.addresses || []).join(", "); textFormat: Text.PlainText; color: Theme.textMuted; font.pixelSize: 12; elide: Text.ElideRight }
                    }
                }
            }
            IconButton { objectName: "hostStreamClose"; Layout.alignment: Qt.AlignTop; iconName: "close"; tip: I18n.t("Close"); onClicked: dialog.close() }
        }
        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border }

        // Little room: the sections are a drop-down.
        ThemedCombo {
            objectName: "hostStreamParts"
            visible: dialog.narrow
            Layout.fillWidth: true
            Layout.margins: 12
            Layout.bottomMargin: 0
            options: dialog.parts.filter(function (p) { return dialog.advanced || !p.advanced; }).map(function (p) { return { value: p.id, label: p.label }; })
            value: dialog.part
            onPicked: (v) => dialog.part = v
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0
            ColumnLayout {
                visible: !dialog.narrow
                Layout.alignment: Qt.AlignTop
                Layout.fillWidth: false
                Layout.preferredWidth: 212
                Layout.maximumWidth: 212
                Layout.margins: 10
                spacing: 2
                Repeater {
                    model: dialog.parts.filter(function (p) { return !p.advanced; })
                    PartButton {}
                }
                Fold { objectName: "hostStreamAdvanced"; Layout.topMargin: 6; text: I18n.t("Advanced") }
                Repeater {
                    model: dialog.parts.filter(function (p) { return p.advanced === true; })
                    PartButton { visible: dialog.advanced }
                }
            }
            Rectangle { visible: !dialog.narrow; Layout.fillHeight: true; implicitWidth: 1; color: Theme.border }

            Flickable {
                id: pane
                objectName: "hostStreamPane"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                contentWidth: width
                contentHeight: pages.implicitHeight + 36
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentHeight > height
                ScrollBar.vertical: ScrollBar { policy: pane.interactive ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
                Connections { target: dialog; function onPartChanged() { pane.contentY = 0; } }

                ColumnLayout {
                    id: pages
                    x: dialog.narrow ? 14 : 20
                    y: 18
                    width: pane.width - 2 * x - 6
                    spacing: 18

                    // ===== Video =====
                    ColumnLayout {
                        visible: dialog.part === "video"
                        Layout.fillWidth: true
                        spacing: 18
                        Block {
                            title: I18n.t("Picture")
                            SettingLine {
                                title: I18n.t("Resolution"); hint: I18n.t("Size of the picture the remote computer sends. Native: its screen's own size. This screen's: as many pixels as you can see here; with a virtual screen the remote desktop then fits this one exactly.")
                                Choice {
                                    objectName: "hostResolution"
                                    options: [{ value: "0x0", label: "Native (the remote screen's size)" }, { value: "1x1", label: "This screen's size" }].concat(dialog.sizes)
                                    value: dialog.values.width + "x" + dialog.values.height
                                    onPicked: (v) => { var wh = v.split("x"); dialog.put({ width: Number(wh[0]), height: Number(wh[1]) }); }
                                }
                            }
                            SettingLine {
                                title: I18n.t("Frame rate"); hint: I18n.t("Frames per second sent by the remote computer. It cannot send more than its screen's refresh rate. Match display: this screen's own refresh rate (a virtual screen is made at it too).")
                                Choice {
                                    objectName: "hostFps"
                                    options: [{ value: 0, label: I18n.t("Match display") + " (" + StreamOptions.displayFps(dialog.hz) + " FPS)" }].concat(dialog.rates)
                                    value: dialog.values.fps
                                    onPicked: (v) => dialog.put({ fps: v })
                                }
                            }
                            SettingLine {
                                title: I18n.t("Bitrate"); hint: I18n.t("Auto follows the network: more while it is free, less at once when it is full. A fixed one is sharper only if the network carries it.")
                                Choice { objectName: "hostBitrate"; options: StreamOptions.autoBitrates.concat(dialog.bitrateChoices(dialog.values.bitrate)); value: dialog.values.bitrate; onPicked: (v) => dialog.put({ bitrate: v }) }
                            }
                        }
                        Fold { objectName: "hostStreamMore"; text: I18n.t("Codec, chroma, decoder and more") }
                        Block {
                            visible: dialog.advanced
                            title: I18n.t("Compression")
                            SettingLine {
                                title: I18n.t("Codec"); hint: I18n.t("Auto takes the best one both computers handle.")
                                Choice {
                                    objectName: "hostCodec"
                                    options: StreamOptions.codecs
                                    value: StreamOptions.codecPart(dialog.values.codec)
                                    // 4:4:4 is H.264's only.
                                    onPicked: (v) => dialog.put({ codec: StreamOptions.composeCodec(v, v === "h264" ? StreamOptions.chromaPart(dialog.values.codec) : "420") })
                                }
                            }
                            SettingLine {
                                title: I18n.t("Chroma"); hint: I18n.t("4:4:4 keeps coloured text sharp. H.264 only; the remote computer needs an NVIDIA GPU (on Linux also the CPU can do it). Otherwise it sends 4:2:0.")
                                Choice {
                                    objectName: "hostChroma"
                                    options: StreamOptions.chromas
                                    value: StreamOptions.chromaPart(dialog.values.codec)
                                    onPicked: (v) => dialog.put({ codec: StreamOptions.composeCodec(v === "444" ? "h264" : StreamOptions.codecPart(dialog.values.codec), v) })
                                }
                            }
                        }
                        Block {
                            visible: dialog.advanced
                            title: I18n.t("Decoding")
                            SettingLine {
                                title: I18n.t("Decoder"); hint: I18n.t("GPU for the lowest latency (NVDEC, VAAPI, D3D11). Choose Software only if the picture stays black or breaks up.")
                                Choice {
                                    objectName: "hostDecoder"
                                    options: [{ value: "", label: "Auto (GPU)" }, { value: "native_gpu", label: "Prefer native GPU" }, { value: "software", label: "Software" }]
                                    value: dialog.more.decoder || ""
                                    onPicked: (v) => dialog.putMore({ decoder: v })
                                }
                            }
                            Switched {
                                visible: Qt.platform.os === "linux"
                                key: "vsync"; title: I18n.t("V-Sync"); hint: I18n.t("On: no tearing, but each frame waits for the screen, about one refresh later. For this device, with every computer.")
                            }
                        }
                    }

                    // ===== Application windows =====
                    ColumnLayout {
                        visible: dialog.part === "apps"
                        Layout.fillWidth: true
                        spacing: 18
                        Note { text: I18n.t("An application opened from the web page (Applications, Open in the Lunaris app) is sent window by window, at the size of its window. What is chosen here counts for those windows of this computer; the rest is as the web page says.") }
                        Block {
                            title: I18n.t("Picture")
                            SettingLine {
                                title: I18n.t("Largest size"); hint: I18n.t("A window is sent at its own size, up to this. A larger window (maximized on a big screen) is scaled down to it.")
                                Choice {
                                    objectName: "appSize"
                                    options: [{ value: "0x0", label: "As the web page says" }].concat(dialog.sizes)
                                    value: (dialog.windows.width || 0) + "x" + (dialog.windows.height || 0)
                                    onPicked: (v) => { var wh = v.split("x"); dialog.putWindows({ width: Number(wh[0]), height: Number(wh[1]) }); }
                                }
                            }
                            SettingLine {
                                title: I18n.t("Frame rate"); hint: I18n.t("An application rarely needs as many frames as a game: fewer use less network and less of the remote computer.")
                                Choice { objectName: "appFps"; options: [{ value: 0, label: "As the web page says" }].concat(dialog.rates); value: dialog.windows.fps || 0; onPicked: (v) => dialog.putWindows({ fps: v }) }
                            }
                            SettingLine {
                                title: I18n.t("Bitrate"); hint: I18n.t("Higher looks sharper but needs a faster network.")
                                Choice { objectName: "appBitrate"; options: [{ value: 0, label: "As the web page says" }].concat(dialog.bitrateChoices(0)); value: dialog.windows.bitrate || 0; onPicked: (v) => dialog.putWindows({ bitrate: v }) }
                            }
                        }
                        Block {
                            title: I18n.t("Compression")
                            SettingLine {
                                title: I18n.t("Codec"); hint: I18n.t("Auto takes the best one both computers handle.")
                                Choice {
                                    objectName: "appCodec"
                                    options: [{ value: "", label: "As the web page says" }].concat(StreamOptions.codecs)
                                    value: dialog.windows.codec ? StreamOptions.codecPart(dialog.windows.codec) : ""
                                    onPicked: (v) => dialog.putWindows({ codec: v })
                                }
                            }
                            SettingLine {
                                visible: !!dialog.windows.codec
                                title: I18n.t("Chroma"); hint: I18n.t("4:4:4 keeps coloured text sharp, which suits documents and code. H.264 only; the remote computer needs an NVIDIA GPU. Otherwise it sends 4:2:0.")
                                Choice {
                                    objectName: "appChroma"
                                    options: StreamOptions.chromas
                                    value: StreamOptions.chromaPart(dialog.windows.codec)
                                    onPicked: (v) => dialog.putWindows({ codec: StreamOptions.composeCodec(v === "444" ? "h264" : StreamOptions.codecPart(dialog.windows.codec), v) })
                                }
                            }
                        }
                    }

                    // ===== Display =====
                    ColumnLayout {
                        visible: dialog.part === "display"
                        Layout.fillWidth: true
                        spacing: 18
                        Block {
                            title: I18n.t("Remote screen")
                            Note { visible: dialog.through; text: I18n.t("Its screens are its own: choose one in the session, from the Screen menu.") }
                            SettingLine {
                                visible: !dialog.through
                                title: I18n.t("Screen")
                                hint: I18n.t("Which screen of the remote computer to show.") + (dialog.lists.asking ? " " + I18n.t("Asking the computer…")
                                    : (dialog.lists.displays || []).length === 0 ? " " + I18n.t("Its screens are listed once it has been reached.") : "")
                                Choice { objectName: "hostScreen"; options: dialog.screens; value: dialog.virtual ? "virtual" : dialog.display; onPicked: (v) => {
                                        dialog.putMore({ display: v === "default" ? "" : v });
                                        // It has no size of its own: this screen's fits best.
                                        if (v === "virtual" && dialog.values.width === 0) dialog.put({ width: 1, height: 1 });
                                    } }
                            }
                            Note { visible: !dialog.through && dialog.virtual; text: I18n.t("A screen made for this stream, no monitor needed: its size and rate are the stream's (Video, Resolution; This screen's size fits the remote desktop to this one). It goes away when the stream ends.") }
                            SettingLine {
                                visible: !dialog.through && dialog.virtual && dialog.os !== "macos"
                                title: I18n.t("The computer's monitors"); hint: I18n.t("While the virtual screen is shown. Off: windows open on it and the monitors stay dark; they come back when the stream ends.")
                                Choice { objectName: "hostMonitors"; options: [{ value: "virtual", label: "As they are" }, { value: "virtual:alone", label: "Off" }]; value: dialog.display === "virtual" ? "virtual" : "virtual:alone"; onPicked: (v) => dialog.putMore({ display: v }) }
                            }
                        }
                        Block {
                            title: I18n.t("Picture on screen")
                            DeviceNote {}
                            SettingLine {
                                title: I18n.t("Display mode"); hint: I18n.t("How the remote screen fits this window.")
                                Choice { objectName: "stream-displayMode"; options: ViewPrefs.displayModes; value: dialog.device.displayMode; onPicked: (v) => dialog.putDevice("displayMode", v) }
                            }
                            Switched { key: "showStats"; title: I18n.t("Statistics overlay"); hint: I18n.t("Frame rate, bitrate, latency and the codec in a corner of the stream.") }
                            Switched {
                                visible: !dialog.through && !dialog.byId && (dialog.os === "windows" || dialog.os === "")
                                key: "hostPrivacy"; title: I18n.t("Cover the computer's screens"); hint: I18n.t("Windows computers (10 version 2004 or later): while you are connected, the people there see the picture and words the administrator set (Computer settings, Covered screens) instead of what you do; you still see and work on the screens. Applies right away.")
                            }
                        }
                    }

                    // ===== Network =====
                    ColumnLayout {
                        visible: dialog.part === "network"
                        Layout.fillWidth: true
                        spacing: 10
                        Block {
                            title: I18n.t("Connection path")
                            Repeater {
                                model: dialog.paths
                                AbstractButton {
                                    id: way
                                    required property var modelData
                                    readonly property bool on: (dialog.more.path || "auto") === modelData.value
                                    objectName: "path-" + modelData.value
                                    Layout.fillWidth: true
                                    Accessible.role: Accessible.RadioButton
                                    Accessible.name: modelData.label
                                    Accessible.checked: on
                                    onClicked: dialog.putMore({ path: modelData.value })
                                    contentItem: RowLayout {
                                        spacing: 14
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 2
                                            Text { Layout.fillWidth: true; text: way.modelData.label; color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.Medium; wrapMode: Text.WordWrap }
                                            Note { text: I18n.t(way.modelData.hint) }
                                        }
                                        Rectangle {
                                            implicitWidth: 20; implicitHeight: 20; radius: 10
                                            color: "transparent"
                                            border.width: way.on ? 6 : 1
                                            border.color: way.on ? Theme.accent : way.visualFocus ? Theme.accent : Theme.borderStrong
                                        }
                                    }
                                }
                            }
                        }
                        Note { text: I18n.t("For this computer only. The statistics overlay shows the path in use under Network.") }
                    }

                    // ===== Audio =====
                    ColumnLayout {
                        visible: dialog.part === "audio"
                        Layout.fillWidth: true
                        spacing: 18
                        DeviceNote {}
                        Block {
                            title: I18n.t("Sound")
                            Switched { key: "audioEnabled"; title: I18n.t("Play sound"); hint: I18n.t("The remote computer's sound plays on this device.") }
                            Range { key: "volume"; title: I18n.t("Volume"); hint: dialog.device.volume + "%"; from: 0; to: 100; stepSize: 1; open: dialog.device.audioEnabled === true }
                            Switched { visible: !dialog.through && !dialog.byId; key: "hostMute"; title: I18n.t("Mute the remote computer"); hint: I18n.t("Its speakers stay silent while you are connected; you still hear it here. Applies right away.") }
                        }
                        Block {
                            visible: !dialog.byId && !dialog.through
                            title: I18n.t("Record")
                            Switched { key: "recordMicrophone"; title: I18n.t("Remote computer's microphone"); hint: I18n.t("Also send what its microphone hears, mixed with its sound. Only a Linux computer does this for now. Applies when you next connect.") }
                        }
                    }

                    // ===== Clipboard and files =====
                    ColumnLayout {
                        visible: dialog.part === "sharing"
                        Layout.fillWidth: true
                        spacing: 18
                        DeviceNote {}
                        Block {
                            title: I18n.t("Clipboard")
                            Switched { key: "clipboardSync"; title: I18n.t("Sync clipboard"); hint: I18n.t("Text you copy here can be pasted on the remote computer, and the other way round.") + " " + I18n.t("The remote computer can turn this off for itself.") }
                        }
                        Block {
                            title: I18n.t("Files")
                            Note { visible: dialog.byId; text: I18n.t("Files cannot be sent to a computer called by its ID yet.") }
                            Switched { visible: !dialog.byId; key: "fileTransfer"; title: I18n.t("File transfer"); hint: I18n.t("The Files button of the computer and of the session bar, and files dropped on the stream (they go to its Downloads/Lunaris).") }
                        }
                    }

                    // ===== Remote computer =====
                    ColumnLayout {
                        visible: dialog.part === "host"
                        Layout.fillWidth: true
                        spacing: 18
                        Block {
                            title: I18n.t("This computer")
                            Repeater {
                                model: dialog.facts
                                RowLayout {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    spacing: 14
                                    Text { Layout.preferredWidth: dialog.narrow ? 110 : 160; Layout.alignment: Qt.AlignTop; text: modelData[0]; color: Theme.textMuted; font.pixelSize: 14; wrapMode: Text.WordWrap }
                                    Text { Layout.fillWidth: true; text: modelData[1]; textFormat: Text.PlainText; color: Theme.text; font.pixelSize: 14; wrapMode: Text.WrapAtWordBoundaryOrAnywhere }
                                }
                            }
                        }
                        Block {
                            visible: !dialog.through
                            title: I18n.t("Encoding")
                            SettingLine {
                                title: I18n.t("Encoder"); hint: I18n.t("Auto picks the remote computer's hardware encoder (NVENC, VAAPI, QSV, AMF) and falls back to the CPU.")
                                Choice { objectName: "hostEncoder"; options: dialog.encoders; value: dialog.more.encoder || ""; onPicked: (v) => dialog.putMore({ encoder: v }) }
                            }
                        }
                        Note { visible: dialog.through; text: I18n.t("Its picture arrives as that computer encoded it, so there is no encoder to choose.") }
                    }

                    // ===== Input =====
                    ColumnLayout {
                        visible: dialog.part === "input"
                        Layout.fillWidth: true
                        spacing: 18
                        Block {
                            title: I18n.t("Mouse and keyboard")
                            SettingLine {
                                visible: !dialog.byId
                                title: I18n.t("Input protocol"); hint: I18n.t("WebTransport sends mouse and keyboard over QUIC datagrams, which lowers latency on lossy networks; WebRTC is used when it can't connect.")
                                Choice { objectName: "hostInput"; options: [{ value: "", label: "WebRTC data channels" }, { value: "webtransport", label: "WebTransport" }]; value: dialog.more.inputProtocol || ""; onPicked: (v) => dialog.putMore({ inputProtocol: v }) }
                            }
                            SettingLine {
                                title: I18n.t("Mouse queue limit"); hint: I18n.t("How much mouse movement may wait to be sent. Smaller drops old moves for responsiveness; 256 B suits most networks.")
                                Choice {
                                    objectName: "hostQueue"
                                    options: StreamOptions.mouseQueues.map(function (q) { return { value: q, label: q === 0 ? I18n.t("No limit") : (q >= 1024 ? (q / 1024) + " KB" : q + " B") + (q === 256 ? " " + I18n.t("(recommended)") : "") }; })
                                    value: typeof dialog.more.mouseQueue === "number" ? dialog.more.mouseQueue : 256
                                    onPicked: (v) => dialog.putMore({ mouseQueue: v })
                                }
                            }
                            SettingLine {
                                visible: !dialog.byId && !dialog.through && dialog.os === "windows"
                                title: I18n.t("Game mouse"); hint: I18n.t("A USB mouse the remote computer plugs in, for games with an anti-cheat (League of Legends, Valorant) that ignore the remote mouse. When on, clicking the picture locks the pointer; hold Esc to let it go. Needs usbip-win2 on that Windows computer.")
                                Toggle { objectName: "hostGameMouse"; Accessible.name: I18n.t("Game mouse"); checkable: false; checked: dialog.gameMouse; onClicked: dialog.gameMouse = !dialog.gameMouse }
                            }
                        }
                        Block {
                            title: I18n.t("This device")
                            DeviceNote {}
                            Range { key: "mouseSpeed"; title: I18n.t("Pointer speed in games"); hint: dialog.device.mouseSpeed + "% · " + I18n.t("While the pointer is locked (games). 100% moves as on this computer."); from: 10; to: 300; stepSize: 5 }
                            SettingLine {
                                visible: dialog.systemKeys !== "window"
                                title: I18n.t("System shortcuts")
                                hint: I18n.t("Alt+Tab, the Windows or Super key and others go to the remote computer. Ctrl+Alt+Esc gives them back to this computer.")
                                    + (dialog.systemKeys === "no" ? " " + I18n.t("This desktop does not allow it.") : "")
                                Choice {
                                    objectName: "stream-systemKeys"
                                    options: [{ value: "always", label: "While the pointer is over the picture" }, { value: "fullscreen", label: "In full screen only" }, { value: "off", label: "Never" }]
                                    value: dialog.device.systemKeys
                                    onPicked: (v) => dialog.putDevice("systemKeys", v)
                                }
                            }
                        }
                    }

                    // ===== Controllers =====
                    ColumnLayout {
                        visible: dialog.part === "controllers"
                        Layout.fillWidth: true
                        spacing: 18
                        DeviceNote {}
                        Block {
                            title: I18n.t("Game controllers")
                            Switched { key: "gamepad"; title: I18n.t("Use controllers in sessions"); hint: I18n.t("Controllers connected to this device act as Xbox controllers on the remote computer. Windows computers need the ViGEmBus driver.") }
                        }
                        Block {
                            title: I18n.t("Test")
                            Loader {
                                Layout.fillWidth: true
                                active: dialog.visible && dialog.part === "controllers"
                                sourceComponent: GamepadTester { objectName: "hostStreamTester"; source: dialog.home }
                            }
                        }
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border }
        GridLayout {
            Layout.fillWidth: true
            Layout.margins: 14
            Layout.leftMargin: 20
            columns: dialog.narrow ? 1 : 2
            columnSpacing: 16
            rowSpacing: 10
            Note {
                objectName: "hostStreamNote"
                text: (dialog.values.own === true ? I18n.t("%1 has its own settings; the ones not changed here follow the defaults.") : I18n.t("%1 uses the default settings. A change made here is kept for it only.")).replace("%1", dialog.name)
                    + " " + I18n.t("Counts from the next connection.")
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { objectName: "hostStreamDefaults"; enabled: dialog.values.own === true; text: I18n.t("Use defaults"); onClicked: { dialog.home.setStream(dialog.of, ""); dialog.close(); } }
                SecondaryButton { text: I18n.t("Cancel"); onClicked: dialog.close() }
                PrimaryButton { objectName: "hostStreamSave"; text: I18n.t("Save"); onClicked: dialog.save() }
            }
        }
    }
}
