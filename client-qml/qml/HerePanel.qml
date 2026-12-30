import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// This computer: the switch that lets others in by its ID, the ID and the
// password (home_bridge.rs `id.here`). In the menu beside the pages
// (NavBar.qml), or on the first page (IdHome.qml) where that has no room.
ColumnLayout {
    id: view
    property var home: null
    /// In the menu: narrow, and called by what its switch does (a page of
    /// the menu is called "This computer").
    property bool beside: false
    /// On a page that scrolls: with the sentence that says what it is for.
    property bool roomy: false
    /// This computer's own page (who may connect, its server).
    signal settingsRequested()

    property var st: ({})
    readonly property var here: (st.id || ({})).here || ({})
    readonly property bool sharing: here.enabled === true
    readonly property var machine: st.machine || ({})
    /// Turned off for everyone, by the ID or not.
    readonly property bool allOff: here.allOff === true
    /// Reached in other ways than by its ID: a server's people, or its address.
    readonly property bool throughServer: machine.joined === true || machine.connected === true
    readonly property bool otherWays: here.agent === "here" && machine.running === true && (throughServer || machine.direct === true)
    /// Someone can get in.
    readonly property bool open: sharing || (otherWays && !allOff)
    readonly property bool busy: here.busy === true || String(machine.busy || "") !== ""
    readonly property string serverName: String(machine.server || "").replace(/^https?:\/\//, "").replace(/\/$/, "")
    function turn() {
        if (!open) {
            if (allOff && otherWays) home.machineId("remote-on", ""); else home.idShare(true);
        } else if (otherWays) offDialog.open();
        else home.idShare(false);
    }
    /// macOS does not let the agent show or control this Mac yet.
    readonly property bool barred: sharing && ((st.machine || {}).missing || []).length > 0
    // Shown with the eye only, and not for longer than it takes to read out.
    property bool passwordShown: false
    property alias passwordHides: hidePassword.interval
    Timer { id: hidePassword; interval: 30000; running: view.passwordShown; onTriggered: view.passwordShown = false }
    // "ID copied", for a moment.
    property string copiedText: ""

    function reload() {
        try { st = JSON.parse(home ? home.state() : "{}") || {}; } catch (e) { st = {}; }
    }
    function copy(text, what) {
        clip.text = text;
        clip.selectAll();
        clip.copy();
        clip.text = "";
        copiedText = what;
        copiedTimer.restart();
    }
    function invitation() {
        return I18n.t("My Lunaris ID: %1\nPassword: %2").arg(here.id || "").arg(here.password || "");
    }

    onHomeChanged: reload()
    Component.onCompleted: reload()
    onVisibleChanged: if (visible) reload(); else { passwordShown = false; chooser.close(); offDialog.close(); hereMenu.close(); }
    Connections {
        target: view.home
        ignoreUnknownSignals: true
        function onChanged() { view.reload(); }
    }
    TextEdit { id: clip; visible: false }
    Timer { id: copiedTimer; interval: 2500; onTriggered: view.copiedText = "" }

    component LinkButton: AbstractButton {
        id: link
        implicitHeight: 32
        implicitWidth: linkText.implicitWidth + 8
        hoverEnabled: true
        Accessible.name: text
        contentItem: Text {
            id: linkText
            text: link.text
            color: Theme.accentFg
            font.pixelSize: 14
            font.weight: Font.Medium
            font.underline: link.hovered || link.activeFocus
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
    }

    // A label and its value.
    component Named: ColumnLayout { Layout.fillWidth: true; spacing: 0 }

    ThemedMenu {
        id: hereMenu
        MenuItem { objectName: "idCopyBoth"; text: I18n.t("Copy the ID and the password"); onTriggered: view.copy(view.invitation(), I18n.t("ID and password copied")) }
        MenuItem { objectName: "idNewPassword"; text: I18n.t("New password"); enabled: view.here.busy !== true; onTriggered: view.home.idNewPassword() }
        MenuItem { objectName: "idChoose"; text: I18n.t("Choose the password"); enabled: view.here.busy !== true; onTriggered: chooser.open() }
        MenuItem { objectName: "idHereSettings"; text: I18n.t("Who can connect…"); onTriggered: view.settingsRequested() }
    }
    DialogFrame {
        id: chooser
        objectName: "idChooser"
        width: Math.min(440, (Overlay.overlay ? Overlay.overlay.width : 440) - 32)
        onOpened: chosenField.input.forceActiveFocus()
        onClosed: chosenField.text = ""
        function keep() { if (chosenField.text.trim() === "") return; view.home.machineId("password", chosenField.text); close(); }
        contentItem: ColumnLayout {
            spacing: 14
            Text { Layout.fillWidth: true; text: I18n.t("Choose the password"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
            InputField { id: chosenField; objectName: "idChosen"; password: true; input.maximumLength: 128; onAccepted: chooser.keep() }
            Text { Layout.fillWidth: true; text: I18n.t("At least 12 characters (spaces do not count) and hard to guess; not the ID, the computer's name or your name."); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { text: I18n.t("Cancel"); onClicked: chooser.close() }
                PrimaryButton { objectName: "idChooseKeep"; text: I18n.t("Save"); onClicked: chooser.keep() }
            }
        }
    }

    // This computer is a server's too: said before its people lose it.
    DialogFrame {
        id: offDialog
        objectName: "idOffDialog"
        width: Math.min(440, (Overlay.overlay ? Overlay.overlay.width : 440) - 32)
        onOpened: offNo.forceActiveFocus()
        contentItem: ColumnLayout {
            spacing: 14
            Text { Layout.fillWidth: true; text: I18n.t("Turn off all control of this computer?"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
            Text {
                objectName: "idOffDialogText"
                Layout.fillWidth: true
                text: (view.throughServer ? I18n.t("This computer belongs to the server %1. Its people, you from elsewhere too, can no longer connect until it is turned on again at this computer.").arg(view.serverName || I18n.t("A server"))
                    : I18n.t("Nobody, you from elsewhere too, can connect until it is turned on again at this computer.")) + " " + I18n.t("Open sessions end.")
                textFormat: Text.PlainText; color: Theme.text; font.pixelSize: 14; wrapMode: Text.WordWrap
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { id: offNo; text: I18n.t("Cancel"); onClicked: offDialog.close() }
                PrimaryButton { objectName: "idOffYes"; text: I18n.t("Turn off"); onClicked: { offDialog.close(); view.home.machineId("remote-off", ""); } }
            }
        }
    }

    spacing: 6
    RowLayout {
        Layout.fillWidth: true
        Text { Layout.fillWidth: true; objectName: "idPanelTitle"; text: view.beside ? I18n.t("Allow control") : I18n.t("This computer"); color: Theme.textStrong; font.pixelSize: view.beside ? 14 : 24; font.weight: Font.Bold; elide: Text.ElideRight }
        IconButton { id: moreButton; objectName: "idMore"; visible: view.sharing; iconName: "more"; tip: I18n.t("More"); onClicked: hereMenu.popup(this, 0, height) }
        BusyIndicator { visible: view.busy; running: visible; implicitWidth: 24; implicitHeight: 24 }
        Toggle {
            objectName: "idShare"
            Accessible.name: I18n.t("Let someone control this computer")
            enabled: !view.busy && view.here.agent !== "asking"
            // The switch shows what the computer does,
            // not what was pressed.
            checkable: false
            checked: view.open
            onClicked: view.turn()
        }
    }
    Text {
        objectName: "idOffText"
        visible: !view.sharing
        Layout.fillWidth: true
        text: view.here.agent === "asking" ? "" : view.allOff ? I18n.t("Off. Nobody can connect to this computer. You can still control others.")
            : view.open ? (view.throughServer ? I18n.t("People of the server %1 can connect. By ID: off.").arg(view.serverName || I18n.t("A server")) : I18n.t("Those who know its address can connect. By ID: off."))
            : I18n.t("Off. Nobody can connect to this computer by ID. You can still control others.")
        color: Theme.textMuted
        font.pixelSize: 14
        lineHeight: 1.2
        wrapMode: Text.WordWrap
    }
    LinkButton { objectName: "idAlso"; visible: view.open && !view.sharing; enabled: !view.busy; text: I18n.t("Also let people in by ID"); onClicked: view.home.idShare(true) }
    Text {
        visible: view.roomy && view.sharing && view.here.guests === true
        Layout.fillWidth: true
        text: I18n.t("Give this ID and password to someone you trust, and they can control this computer.")
        color: Theme.textMuted
        font.pixelSize: 14
        lineHeight: 1.2
        wrapMode: Text.WordWrap
    }
    // Set up for accounts only: the password alone is
    // not enough, and the person should know.
    ColumnLayout {
        objectName: "idAccountsOnly"
        visible: view.sharing && view.here.guests !== true
        Layout.fillWidth: true
        spacing: 0
        Text { Layout.fillWidth: true; text: I18n.t("Only the Lunadesk accounts you allowed can connect."); color: Theme.textMuted; font.pixelSize: 14; wrapMode: Text.WordWrap }
        LinkButton { objectName: "idLetAnyone"; enabled: view.here.busy !== true; text: I18n.t("Let in anyone with the password"); onClicked: view.home.idLetAnyone() }
    }

    // Side by side where both fit.
    GridLayout {
        visible: view.sharing
        Layout.fillWidth: true
        Layout.topMargin: view.roomy ? 12 : view.beside ? 10 : 4
        columns: view.width >= 400 ? 2 : 1
        columnSpacing: 16
        rowSpacing: 12
        Named {
            Layout.preferredWidth: 235
            Text { Layout.fillWidth: true; text: "ID"; color: Theme.textMuted; font.pixelSize: 13 }
            RowLayout {
                Layout.fillWidth: true
                spacing: 4
                Text {
                    objectName: "idHere"
                    Layout.fillWidth: true
                    Layout.maximumWidth: Math.ceil(implicitWidth) + 1
                    text: view.here.id || ""
                    color: Theme.textStrong
                    font.pixelSize: 24
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: 16
                    TapHandler { onTapped: view.copy(view.here.id, I18n.t("ID copied")) }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                }
                IconButton { objectName: "idCopy"; iconName: "copy"; tip: I18n.t("Copy the ID"); onClicked: view.copy(view.here.id, I18n.t("ID copied")) }
                Item { Layout.fillWidth: true; Layout.minimumWidth: 0 }
            }
        }
        // (A new one and one's own are in the menu.)
        Named {
            Layout.preferredWidth: 190
            Text { Layout.fillWidth: true; text: I18n.t("Password"); color: Theme.textMuted; font.pixelSize: 13 }
            RowLayout {
                Layout.fillWidth: true
                spacing: 0
                Text {
                    objectName: "idPassword"
                    Layout.fillWidth: true
                    text: view.passwordShown ? (view.here.password || "") : "••••••••"
                    textFormat: Text.PlainText
                    color: Theme.textStrong
                    font.pixelSize: 17
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: 12
                    elide: Text.ElideRight
                }
                IconButton { objectName: "idCopyPassword"; iconName: "copy"; tip: I18n.t("Copy the password"); enabled: !!view.here.password; onClicked: view.copy(view.here.password, I18n.t("Password copied")) }
                IconButton { objectName: "idEye"; iconName: view.passwordShown ? "eyeOff" : "eye"; tip: view.passwordShown ? I18n.t("Hide the password") : I18n.t("Show the password"); onClicked: view.passwordShown = !view.passwordShown }
            }
        }
    }

    RowLayout {
        visible: view.sharing
        Layout.topMargin: view.roomy ? 12 : view.beside ? 10 : 4
        Layout.fillWidth: true
        spacing: 8
        Rectangle { implicitWidth: 8; implicitHeight: 8; radius: 4; color: view.here.online === true && !view.barred ? Theme.success : Theme.warning }
        Text {
            objectName: "idOnline"
            Layout.fillWidth: true
            text: view.copiedText !== "" ? view.copiedText : view.barred ? I18n.t("macOS does not allow it yet.") : view.here.online === true ? I18n.t("Ready for connections") : I18n.t("Connecting to Lunadesk…")
            color: Theme.textMuted
            font.pixelSize: 13
            wrapMode: Text.WordWrap
        }
    }
    LinkButton { objectName: "idAllow"; visible: view.barred; text: I18n.t("Allow it…"); onClicked: view.settingsRequested() }
    Text {
        objectName: "idHereError"
        visible: text !== ""
        Layout.fillWidth: true
        // A password that was not taken says why.
        readonly property var m: view.st.machine || ({})
        text: view.here.error ? I18n.t(String(view.here.error)) : m.about === "id" && m.bad === true ? I18n.tError(String(m.said || "")) : ""
        textFormat: Text.PlainText
        color: Theme.danger
        font.pixelSize: 13
        wrapMode: Text.WordWrap
    }
}
