import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// What an administrator does with one of the server's computers, asked about
// before it is done: a restart, its agent's update, the game mouse's driver,
// the address it was added by, its key, taking it off the server. The words
// are the web page's (App.tsx, AgentUpdateDialog.tsx); host_care.rs does it.
DialogFrame {
    id: dialog
    objectName: "hostCare"
    property var home: null
    /// `state().care`
    property var st: ({})
    /// The server's computers, as they are now.
    property var hosts: []
    property string what: ""
    /// The computer as it was when this was opened, and now.
    property var was: ({})
    readonly property var now: { for (var i = 0; i < hosts.length; i++) if (hosts[i].id === was.id) return hosts[i]; return was; }
    readonly property string name: String(was.name || "")
    readonly property bool busy: st.busy === true
    readonly property bool done: st.done === true
    readonly property int others: Number(st.others || 0)
    readonly property string server: String(st.server || "")
    readonly property bool older: (st.older || []).indexOf(was.id) >= 0
    readonly property bool online: now.status === "Online" || now.status === "Busy"
    readonly property bool updates: older && online && now.canUpdate === true
    /// What a restart restarts.
    property string which: "computer"
    /// An update: the computer is away while its installer runs.
    property bool installing: false
    property bool updated: false
    property bool late: false

    width: Math.min(480, (parent ? parent.width : 480) - 24)
    closePolicy: busy ? Popup.NoAutoClose : (Popup.CloseOnEscape | Popup.CloseOnPressOutside)

    function ask(host, kind) {
        was = host; what = kind; which = "computer";
        installing = false; updated = false; late = false;
        nameField.text = host.agentName || String(host.id).indexOf("address:") === 0 && host.name !== host.address ? host.name : "";
        addressField.text = String(host.address || "").replace(/^wss?:\/\//, "").replace(/\/$/, "");
        passwordField.text = "";
        home.careOpen(host.id, kind);
        open();
    }
    onClosed: { passwordField.text = ""; home.careOpen("", ""); }
    onDoneChanged: {
        if (!done || !opened) return;
        if (what === "update") installing = true;
        else if (what === "remove" || what === "key" || what === "address") Qt.callLater(close);
    }
    function act() {
        if (busy || done || !ready) return;
        home.careAct(JSON.stringify(what === "restart" ? { what: which, confirm: others > 0 }
            : what === "address" ? { address: addressField.text, password: passwordField.text, name: nameField.text } : {}));
    }
    readonly property bool ready: what !== "address" || addressField.text.trim() !== ""
    // Its agent says the new version once it is back.
    onOlderChanged: arrived()
    onNowChanged: arrived()
    function arrived() { if (installing && !older && now.version !== was.version) { installing = false; updated = true; } }
    Timer { interval: 3000; repeat: true; running: dialog.installing && dialog.opened; onTriggered: dialog.home.refreshHosts() }
    Timer { interval: 240000; running: dialog.installing && dialog.opened; onTriggered: { dialog.installing = false; dialog.late = true; } }

    readonly property string heading: {
        switch (what) {
        case "restart": return I18n.t("Restart %1").arg(name);
        case "update": return I18n.t("Lunaris agent on %1").arg(name);
        case "mouse": return I18n.t("Install the game mouse driver");
        case "address": return I18n.t("Edit computer");
        case "key": return I18n.t("Reset the key of %1?").arg(name);
        case "remove": return I18n.t("Remove the computer");
        }
        return "";
    }
    readonly property string words: {
        switch (what) {
        case "restart": return which === "agent" ? I18n.t("Sessions on it stop for a few seconds.") : I18n.t("Programs on it are closed and unsaved work there is lost.");
        case "update":
            if (updated) return I18n.t("Updated: the computer now runs version %1.").arg(now.version);
            if (installing) return I18n.t("Checked. Its installer is running: the computer comes back as the new version in about a minute…");
            if (busy) return I18n.t("The computer is downloading and checking the release…");
            if (String(now.version || "") === "") return I18n.t("Its agent has not said its version. Update it on that computer.");
            if (server === "") return I18n.t("This server's version is not known.");
            if (!older) return now.version === server ? I18n.t("It has the same version as this server.") : I18n.t("It is newer than this server (%1): update the server.").arg(server);
            return I18n.t("An update is available: %1 → %2.").arg(now.version).arg(server) + "\n" + (updates
                ? I18n.t("The computer downloads release %1 itself and installs it only when the release's signature is right. Its sessions end while it restarts (about a minute).").arg(server)
                : !online ? I18n.t("That computer is offline. Its agent can be updated while it is connected.")
                : I18n.t("It cannot be updated from here. On that computer, open Lunaris, This computer, Check for updates."));
        case "mouse": return done ? I18n.t("Game mouse driver installed.") : I18n.t("Install the game mouse driver (usbip-win2) on %1? It takes about a minute.").arg(name) + "\n"
            + I18n.t("Games with an anti-cheat (League of Legends, Valorant) then take the mouse while the pointer is locked.");
        case "address": return I18n.t("The server connects to this computer at its address. Saving connects to it again.");
        case "key": return I18n.t("Each computer proves it is itself with a key it made when it first connected. Resetting forgets that key: the computer is disconnected now, and the next Lunaris agent that connects with this computer's ID is accepted and its key is kept.")
            + "\n" + I18n.t("Use it when the computer was reinstalled or lost its settings and is refused. A computer that joined with an install token needs a valid install token again. Its groups stay.");
        case "remove":
            // One of another type: only its place in the list.
            if (String(was.id).indexOf("/") > 0) return I18n.t("Delete %1 from the list? It is reached through %2, which stays.").arg(name).arg(was.via);
            return I18n.t("Remove %1 from this server? Its running sessions stop.").arg(name);
        }
        return "";
    }
    readonly property string verb: {
        switch (what) {
        case "restart": return others > 0 ? I18n.t("Restart anyway") : I18n.t("Restart");
        case "update": return st.error || late ? I18n.t("Try again") : I18n.t("Update now");
        case "mouse": return I18n.t("Install driver");
        case "address": return I18n.t("Save");
        case "key": return I18n.t("Reset key");
        case "remove": return I18n.t("Remove");
        }
        return "";
    }
    readonly property bool finished: updated || installing || (done && !late) || (what === "update" && !updates && !busy)

    component Which: AbstractButton {
        id: choice
        property string value: ""
        checkable: false
        Layout.fillWidth: true
        implicitHeight: 40
        enabled: !dialog.busy && !dialog.done
        Accessible.role: Accessible.RadioButton
        Accessible.name: text
        Accessible.checked: dialog.which === value
        onClicked: dialog.which = value
        background: Rectangle { radius: Theme.radiusSm; color: dialog.which === choice.value ? Theme.accentA(0.16) : "transparent"; border.color: dialog.which === choice.value || choice.visualFocus ? Theme.accent : Theme.borderStrong }
        contentItem: Text { text: choice.text; color: Theme.textStrong; font.pixelSize: 14; verticalAlignment: Text.AlignVCenter; leftPadding: 12; elide: Text.ElideRight }
    }
    component Titled: ColumnLayout {
        id: titled
        property string label: ""
        default property alias inner: holder.data
        Layout.fillWidth: true
        spacing: 4
        Text { text: titled.label; color: Theme.text; font.pixelSize: 13 }
        ColumnLayout { id: holder; Layout.fillWidth: true }
    }

    contentItem: ColumnLayout {
        spacing: 14
        Text { objectName: "careTitle"; Layout.fillWidth: true; text: dialog.heading; textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
        RowLayout {
            visible: dialog.what === "restart"
            Layout.fillWidth: true
            spacing: 8
            Which { objectName: "careComputer"; value: "computer"; text: I18n.t("The computer") }
            Which { objectName: "careAgent"; value: "agent"; text: I18n.t("Only the agent") }
        }
        Text {
            objectName: "careWords"
            Layout.fillWidth: true
            text: dialog.what === "restart" && dialog.done ? (dialog.which === "agent" ? I18n.t("The agent is restarting.") : I18n.t("The computer is restarting. It comes back in the list by itself.")) : dialog.words
            textFormat: Text.PlainText
            color: Theme.text
            font.pixelSize: 14
            lineHeight: 1.25
            wrapMode: Text.WordWrap
        }
        ColumnLayout {
            visible: dialog.what === "address"
            Layout.fillWidth: true
            spacing: 12
            Titled { label: I18n.t("Name (optional)"); InputField { id: nameField; objectName: "careName"; input.maximumLength: 64; placeholder: String(dialog.was.agentName || "") || I18n.t("The name the computer reports"); onAccepted: dialog.act() } }
            Titled { label: I18n.t("Address"); InputField { id: addressField; objectName: "careAddress"; input.maximumLength: 256; placeholder: I18n.t("e.g. 192.168.1.20"); onAccepted: dialog.act() } }
            Titled { label: I18n.t("Password"); InputField { id: passwordField; objectName: "carePassword"; password: true; input.maximumLength: 128; placeholder: I18n.t("Empty keeps the saved password"); onAccepted: dialog.act() } }
        }
        Text { objectName: "careOthers"; visible: dialog.others > 0; Layout.fillWidth: true; text: I18n.t("%1 other person(s) are connected to this computer too: they lose their session. Restart anyway?").arg(dialog.others); color: Theme.warning; font.pixelSize: 14; wrapMode: Text.WordWrap }
        Text {
            objectName: "careError"
            readonly property string why: String(dialog.st.error || "")
            visible: why !== "" || dialog.late
            Layout.fillWidth: true
            text: why !== "" ? I18n.tError(why) : I18n.t("The installer was started, but the computer has not come back as the new version yet. Look again in a few minutes.")
            textFormat: Text.PlainText
            color: Theme.danger
            font.pixelSize: 14
            wrapMode: Text.WordWrap
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            BusyIndicator { visible: dialog.busy || dialog.installing; running: visible; implicitWidth: 26; implicitHeight: 26 }
            Item { Layout.fillWidth: true }
            SecondaryButton { objectName: "careCancel"; text: dialog.finished || dialog.busy ? I18n.t("Close") : I18n.t("Cancel"); onClicked: dialog.close() }
            PrimaryButton { objectName: "careDo"; danger: dialog.what === "remove" || dialog.what === "key" || dialog.what === "restart"; visible: !dialog.finished; text: dialog.verb; enabled: !dialog.busy && dialog.ready; onClicked: { if (dialog.late) dialog.ask(dialog.now, dialog.what); else dialog.act(); } }
        }
    }
}
