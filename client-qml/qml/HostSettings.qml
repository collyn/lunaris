import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// "Computer settings": a Lunaris computer's own settings, for the server's
// administrators, the same as the web page's
// (web/src/components/ComputerSettingsDialog.tsx). They are asked of that
// computer each time (host_settings.rs, `state().computer`); nothing is
// changed before "Save".
DialogFrame {
    id: dialog
    objectName: "hostSettings"
    property var home: null
    /// `state().computer`
    property var st: ({})
    property string name: ""
    readonly property var loaded: st.values || null
    property var draft: null
    property string part: "security"
    readonly property bool busy: st.busy === true
    readonly property bool linked: loaded !== null && loaded.linked_by_address === true
    readonly property bool editable: loaded !== null && loaded.remote_changes === true && !busy
    readonly property var changed: changesOf(loaded, draft)
    readonly property bool dirty: Object.keys(changed).length > 0
    readonly property string problem: problemOf(draft)
    readonly property bool narrow: width < 460
    property string shownFor: ""

    width: Math.min(640, (parent ? parent.width : 640) - 24)
    height: Math.min(620, (parent ? parent.height : 620) - 24)
    // A press beside it must not lose what was changed.
    closePolicy: dirty || busy ? Popup.NoAutoClose : (Popup.CloseOnEscape | Popup.CloseOnPressOutside)

    function ask(id, called) {
        name = called;
        part = "security";
        draft = null;
        shownFor = "";
        home.hostOpen(id);
        open();
    }
    onClosed: { ownPassword.text = ""; draft = null; home.hostClose(); }
    // New values from the computer: what was being changed is done with.
    onLoadedChanged: {
        var text = JSON.stringify(loaded);
        if (text === shownFor) return;
        shownFor = text;
        draft = loaded ? JSON.parse(text) : null;
    }
    onStChanged: if (st.notice) ownPassword.text = ""

    // web/src/computerSettings.ts has the same.
    readonly property var fields: ["direct_enabled", "direct_port", "approve_mode", "server_sessions", "allow_clipboard", "allow_file_transfer",
        "file_access", "rustdesk_enabled", "rustdesk_port", "rustdesk_file_transfer", "wayland_capture", "cover_text", "id_ask_new"]
    function changesOf(was, now) {
        var out = {};
        if (was && now) fields.forEach(function (f) { if (f === "cover_text" ? (was[f] || "") !== (now[f] || "") : was[f] !== now[f]) out[f] = now[f]; });
        return out;
    }
    function badPort(port) { return !(Math.floor(port) === port && port >= 1024 && port <= 65535); }
    function problemOf(d) {
        if (!d) return "";
        if (badPort(d.direct_port) || badPort(d.rustdesk_port)) return "Use a port from 1024 to 65535";
        return d.rustdesk_enabled && d.rustdesk_port === d.direct_port ? "That port is the one for direct connections" : "";
    }
    function passwordOk(text) { return text.length >= 12 && text.length <= 128 && text.trim() === text; }
    function put(key, value) {
        var next = JSON.parse(JSON.stringify(draft));
        next[key] = value;
        draft = next;
    }
    function save() { if (dirty && problem === "" && editable) home.hostSave(JSON.stringify(changed)); }

    component Heading: Text {
        Layout.fillWidth: true
        Layout.topMargin: 6
        color: Theme.textStrong
        font.pixelSize: 15
        font.weight: Font.DemiBold
        wrapMode: Text.WordWrap
    }
    // A switch, a choice and a port of the settings.
    component Switched: SettingLine {
        id: switched
        property string key: ""
        property bool open: true
        Toggle {
            objectName: "host-" + switched.key
            Accessible.name: switched.title
            enabled: dialog.editable && switched.open
            checkable: false
            checked: dialog.draft !== null && dialog.draft[switched.key] === true
            onClicked: dialog.put(switched.key, !checked)
        }
    }
    component Chosen: SettingLine {
        id: chosen
        property string key: ""
        property var options: []
        ThemedCombo {
            objectName: "host-" + chosen.key
            implicitWidth: dialog.narrow ? 190 : 270
            enabled: dialog.editable
            options: chosen.options
            value: dialog.draft ? dialog.draft[chosen.key] : ""
            onPicked: (v) => dialog.put(chosen.key, v)
        }
    }
    component Port: SettingLine {
        id: port
        property string key: ""
        property bool open: true
        InputField {
            id: portField
            objectName: "host-" + port.key
            Layout.fillWidth: false
            Layout.preferredWidth: 96
            enabled: dialog.editable && port.open
            input.inputMethodHints: Qt.ImhDigitsOnly
            input.maximumLength: 5
            input.validator: IntValidator { bottom: 0; top: 99999 }
            readonly property string now: dialog.draft ? String(dialog.draft[port.key]) : ""
            onNowChanged: if (text !== now && !(text === "" && now === "0")) text = now
            Component.onCompleted: text = now
            Connections { target: portField.input; function onTextEdited() { dialog.put(port.key, Number(portField.text)); } }
        }
    }

    contentItem: ColumnLayout {
        spacing: 14
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                Text { Layout.fillWidth: true; text: I18n.t("Computer settings"); color: Theme.textStrong; font.pixelSize: 18; font.weight: Font.DemiBold; elide: Text.ElideRight }
                Text { objectName: "hostSettingsName"; Layout.fillWidth: true; text: dialog.name; textFormat: Text.PlainText; color: Theme.textMuted; font.pixelSize: 13; elide: Text.ElideRight }
            }
            BusyIndicator { visible: dialog.busy; running: visible; implicitWidth: 26; implicitHeight: 26 }
            IconButton { objectName: "hostSettingsClose"; Layout.alignment: Qt.AlignTop; iconName: "close"; tip: I18n.t("Close"); onClicked: dialog.close() }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 6
            visible: dialog.draft !== null
            Repeater {
                model: [{ id: "security", label: "Security" }, { id: "network", label: "Network" }, { id: "capture", label: "Capture" }, { id: "cover", label: "Covered screens" }]
                AbstractButton {
                    id: partButton
                    required property var modelData
                    readonly property bool on: dialog.part === modelData.id
                    objectName: "hostPart-" + modelData.id
                    hoverEnabled: true
                    implicitHeight: 34
                    leftPadding: 14; rightPadding: 14
                    text: I18n.t(modelData.label)
                    Accessible.role: Accessible.PageTab
                    Accessible.name: text
                    Accessible.selected: on
                    onClicked: { dialog.part = modelData.id; pane.contentY = 0; }
                    background: Rectangle {
                        radius: Theme.radius
                        color: partButton.on ? Theme.surface3 : partButton.hovered ? Theme.surface2 : "transparent"
                        border.width: partButton.visualFocus ? 2 : 0
                        border.color: Theme.accent
                    }
                    contentItem: Text { text: partButton.text; color: partButton.on ? Theme.textStrong : Theme.textMuted; font.pixelSize: 14; font.weight: partButton.on ? Font.DemiBold : Font.Medium; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                }
            }
        }

        // Not there yet, or why not.
        ColumnLayout {
            visible: dialog.draft === null
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 12
            Item { Layout.fillHeight: true }
            Text {
                objectName: "hostSettingsWhy"
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: dialog.st.loadError ? I18n.tError(String(dialog.st.loadError)) : I18n.t("Asking the computer…")
                textFormat: Text.PlainText
                color: dialog.st.loadError ? Theme.danger : Theme.textMuted
                font.pixelSize: 14
                wrapMode: Text.WordWrap
            }
            SecondaryButton { objectName: "hostSettingsRetry"; Layout.alignment: Qt.AlignHCenter; visible: !!dialog.st.loadError; enabled: !dialog.busy; text: I18n.t("Retry"); onClicked: dialog.home.hostLoad() }
            Item { Layout.fillHeight: true }
        }

        Flickable {
            id: pane
            objectName: "hostSettingsPane"
            visible: dialog.draft !== null
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: lines.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            ScrollBar.vertical: ScrollBar { policy: pane.interactive ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }

            ColumnLayout {
                id: lines
                width: pane.width - 16
                spacing: 14
                Text {
                    objectName: "hostSettingsReadOnly"
                    visible: dialog.loaded !== null && dialog.loaded.remote_changes !== true
                    Layout.fillWidth: true
                    text: I18n.t("This computer runs a Lunaris agent from before 0.9.6, which lets the server change its settings only when allowed there, so they are shown read-only. Update the agent on that computer; or run lunaris-agent set server-settings allow there (add --system for the system service; as root or administrator) and restart the agent.")
                    color: Theme.warning
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                }

                ColumnLayout {
                    visible: dialog.part === "security"
                    Layout.fillWidth: true
                    spacing: 14
                    Heading { text: I18n.t("Access password") }
                    SettingLine {
                        title: I18n.t("Password")
                        hint: dialog.linked ? I18n.t("This computer was added by its address with this password: it can only be changed on that computer.")
                            : I18n.t("Direct and RustDesk clients sign in with it. It is sent here only when you show it.")
                        readonly property bool shown: typeof dialog.st.password === "string"
                        Text {
                            objectName: "hostPassword"
                            Layout.maximumWidth: 190
                            text: parent.parent.shown ? dialog.st.password : dialog.loaded && dialog.loaded.has_password ? "••••••••" : I18n.t("(none)")
                            textFormat: Text.PlainText
                            color: Theme.textStrong
                            font.pixelSize: 14
                            elide: Text.ElideRight
                        }
                        IconButton { objectName: "hostPasswordCopy"; visible: parent.parent.shown; iconName: "copy"; tip: I18n.t("Copy the password"); onClicked: { clip.text = dialog.st.password; clip.selectAll(); clip.copy(); clip.text = ""; } }
                        IconButton { objectName: "hostPasswordShow"; iconName: parent.parent.shown ? "eyeOff" : "eye"; tip: parent.parent.shown ? I18n.t("Hide the password") : I18n.t("Show the password"); enabled: parent.parent.shown || (dialog.editable && dialog.loaded.has_password === true); onClicked: dialog.home.hostPassword(parent.parent.shown ? "hide" : "show", "") }
                    }
                    SettingLine {
                        title: I18n.t("New random password")
                        hint: I18n.t("Clients that use the old password have to be given the new one.")
                        SecondaryButton { objectName: "hostPasswordRandom"; enabled: dialog.editable && !dialog.linked; text: I18n.t("Generate"); onClicked: dialog.home.hostPassword("random", "") }
                    }
                    SettingLine {
                        title: I18n.t("Set a password")
                        hint: I18n.t("12 to 128 characters. Sent once to the computer over its secure connection.")
                        InputField { id: ownPassword; objectName: "hostPasswordOwn"; implicitWidth: 170; password: true; enabled: dialog.editable && !dialog.linked; input.maximumLength: 128 }
                        SecondaryButton { objectName: "hostPasswordSet"; enabled: ownPassword.enabled && dialog.passwordOk(ownPassword.text); text: I18n.t("Set"); onClicked: dialog.home.hostPassword("set", ownPassword.text) }
                    }
                    Heading { text: I18n.t("Accepting connections") }
                    Chosen {
                        key: "approve_mode"; title: I18n.t("Direct connections"); hint: I18n.t("How a client connecting straight to this computer is let in.")
                        options: [{ value: "password-click", label: "Password, or accept on the computer" }, { value: "password", label: "Password only" }, { value: "click", label: "Accept on the computer only" }]
                    }
                    Chosen {
                        key: "server_sessions"; title: I18n.t("Sessions through this server"); hint: I18n.t("Trusted: whoever this server lets through connects at once (unattended access). Ask: the person at the computer accepts each session.")
                        options: [{ value: "trusted", label: "Trusted" }, { value: "ask", label: "Ask on the computer" }]
                    }
                    Switched {
                        key: "id_ask_new"; visible: dialog.draft !== null && typeof dialog.draft.id_ask_new === "boolean"
                        title: I18n.t("Ask about new people"); hint: I18n.t("Someone who connects by ID for the first time: ask \"Do you know this person?\" at the computer. Turn it off if nobody sits there. Sessions through this server never ask it.")
                    }
                    Heading { text: I18n.t("Clipboard & files") }
                    Switched { key: "allow_clipboard"; title: I18n.t("Allow clipboard"); hint: I18n.t("Clients may share the clipboard with this computer, both ways.") }
                    Switched { key: "allow_file_transfer"; title: I18n.t("Allow file transfer"); hint: I18n.t("Clients may send files to this computer and take files from it.") }
                    Chosen {
                        key: "file_access"; title: I18n.t("File access"); hint: I18n.t("What file transfer may reach on this computer.")
                        readonly property string other: dialog.loaded && ["home", "full"].indexOf(dialog.loaded.file_access) < 0 ? String(dialog.loaded.file_access) : ""
                        options: [{ value: "home", label: "Home folder" }, { value: "full", label: "Whole disk" }].concat(other !== "" ? [{ value: other, label: other }] : [])
                    }
                }

                ColumnLayout {
                    visible: dialog.part === "network"
                    Layout.fillWidth: true
                    spacing: 14
                    Heading { text: I18n.t("Direct access") }
                    Switched {
                        key: "direct_enabled"; open: !dialog.linked; title: I18n.t("Direct connections")
                        hint: dialog.linked ? I18n.t("This server reaches the computer through it: it can only be turned off or moved on that computer.")
                            : I18n.t("Clients on the LAN or a VPN connect straight to this computer with its password. The connection to this server stays either way.")
                    }
                    Port { key: "direct_port"; open: !dialog.linked; title: I18n.t("Port"); hint: I18n.t("Port for direct connections (default 8091).") }
                    Heading { text: I18n.t("RustDesk clients") }
                    Switched { key: "rustdesk_enabled"; title: I18n.t("Allow RustDesk clients"); hint: I18n.t("RustDesk can connect to this computer by its IP address (unencrypted: for a LAN or a VPN), with the access password.") }
                    Text {
                        visible: dialog.draft !== null && dialog.draft.rustdesk_enabled === true
                        Layout.fillWidth: true
                        text: I18n.t("RustDesk connections are not encrypted: the picture, keystrokes and the access password cross the network readable by anyone on it. Allow them only on a LAN or through a VPN, never from the internet.")
                        color: Theme.warning
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                    Port { key: "rustdesk_port"; open: dialog.draft !== null && dialog.draft.rustdesk_enabled === true; title: I18n.t("RustDesk port"); hint: I18n.t("Default 21128. RustDesk itself uses 21118, often taken when RustDesk is installed here. In RustDesk, connect to address:port.") }
                    Switched { key: "rustdesk_file_transfer"; open: dialog.draft !== null && dialog.draft.rustdesk_enabled === true; title: I18n.t("RustDesk file manager"); hint: I18n.t("RustDesk clients may also use their file manager here, when file transfer is allowed.") }
                }

                ColumnLayout {
                    visible: dialog.part === "capture"
                    Layout.fillWidth: true
                    spacing: 14
                    Heading { text: I18n.t("Screen capture") }
                    Chosen {
                        key: "wayland_capture"; title: I18n.t("Wayland capture"); hint: I18n.t("Linux with Wayland. Auto uses the capture service or KMS without asking; Portal always asks the person at the computer and shows that the screen is shared.")
                        options: [{ value: "auto", label: "Auto" }, { value: "portal", label: "Portal" }]
                    }
                    Heading { text: I18n.t("This computer") }
                    Repeater {
                        model: dialog.loaded ? [
                            [I18n.t("Remote keyboard and mouse"), dialog.loaded.input_ready ? I18n.t("Ready") : I18n.t("Not ready (/dev/uinput is not writable)")],
                            [I18n.t("Agent version"), dialog.loaded.version || "—"],
                            [I18n.t("System"), dialog.loaded.os || "—"]
                        ] : []
                        RowLayout {
                            required property var modelData
                            Layout.fillWidth: true
                            spacing: 12
                            Text { Layout.fillWidth: true; text: modelData[0]; color: Theme.textMuted; font.pixelSize: 14; wrapMode: Text.WordWrap }
                            Text { Layout.maximumWidth: 280; text: modelData[1]; textFormat: Text.PlainText; color: Theme.text; font.pixelSize: 14; wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignRight }
                        }
                    }
                }

                ColumnLayout {
                    visible: dialog.part === "cover"
                    Layout.fillWidth: true
                    spacing: 10
                    Heading { text: I18n.t("Words") }
                    Text { Layout.fillWidth: true; text: I18n.t("Shown in the middle of each covered screen. Empty: \"This computer is being used remotely.\""); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
                    InputField {
                        id: coverField
                        objectName: "host-cover_text"
                        Layout.fillWidth: true
                        enabled: dialog.editable
                        placeholder: I18n.t("This computer is being used remotely.")
                        input.maximumLength: 500
                        readonly property string now: dialog.draft ? String(dialog.draft.cover_text || "") : ""
                        onNowChanged: if (text !== now) text = now
                        Connections { target: coverField.input; function onTextEdited() { dialog.put("cover_text", coverField.text); } }
                    }
                    Text { Layout.fillWidth: true; text: I18n.t("The picture for covered screens is chosen on the web page."); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
                }
            }
        }

        Text {
            objectName: "hostSettingsSaid"
            visible: dialog.draft !== null && text !== ""
            Layout.fillWidth: true
            readonly property bool bad: !!dialog.st.error || (dialog.editable && dialog.problem !== "")
            text: dialog.st.error ? I18n.tError(String(dialog.st.error)) : dialog.editable && dialog.problem !== "" ? I18n.t(dialog.problem)
                : dialog.dirty ? I18n.t("Saving restarts the sharing on that computer: sessions on it end.") : dialog.st.notice ? I18n.t(String(dialog.st.notice)) : ""
            textFormat: Text.PlainText
            color: bad ? Theme.danger : Theme.textMuted
            font.pixelSize: 13
            wrapMode: Text.WordWrap
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 10
            SecondaryButton { text: dialog.dirty ? I18n.t("Cancel") : I18n.t("Close"); onClicked: dialog.close() }
            PrimaryButton { objectName: "hostSettingsSave"; visible: dialog.loaded !== null && dialog.loaded.remote_changes === true; enabled: dialog.dirty && dialog.problem === "" && !dialog.busy; text: I18n.t("Save"); onClicked: dialog.save() }
        }
        TextEdit { id: clip; visible: false }
    }
}
