import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// This computer's own agent in the home window: who is connected, who may
// connect by ID, its Lunaris server, the agent itself. Everything is asked
// of and done by the agent (this_computer.rs, id_app.rs); this page keeps
// only what is being typed.
HomePage {
    id: page
    title: I18n.t("This computer")
    widest: 1240
    property var home: null
    property var st: ({})
    readonly property var m: st.machine || ({})
    readonly property var here: (st.id || ({})).here || ({})
    readonly property bool busy: String(m.busy || "") !== "" || here.busy === true
    /// The server on this computer (this_computer.rs `ownServer`).
    readonly property var own: m.ownServer || ({})
    /// The address its server has at Lunadesk (this_computer.rs `lunadesk`).
    readonly property var luna: m.lunadesk || null
    function lunaOf(key) { return luna ? String(luna[key] || "") : ""; }
    readonly property bool lunaWaits: ["connecting", "reconnecting", "pending"].indexOf(lunaOf("phase")) >= 0
    readonly property string lunaSays: {
        switch (lunaOf("phase")) {
        case "connected": return I18n.t("Connected to Lunadesk");
        case "revoked": return I18n.t("Lunadesk no longer accepts this server. Link it again on its web page.");
        case "suspended": return I18n.t("Suspended by Lunadesk");
        }
        return lunaWaits ? I18n.t("Connecting to Lunadesk…") : I18n.t("Not connected to Lunadesk");
    }
    readonly property bool joined: m.joined === true || m.connected === true
    readonly property var people: m.people || []
    /// macOS: what it does not allow the agent yet (this_computer.rs).
    readonly property var missing: m.missing || []
    property bool serverForm: false
    property bool byCode: false
    // Moves the "for 5 min" words along.
    property int minute: 0

    function reload() {
        var next = {};
        try { next = JSON.parse(home ? home.state() : "{}") || {}; } catch (e) { next = {}; }
        var saved = String((next.machine || {}).said || "") !== "" && (next.machine || {}).bad !== true && (next.machine || {}).about === "server" && (next.machine || {}).codeNeeded !== true;
        if (saved && !(st.machine || {}).said) { serverForm = false; clearForm(); }
        st = next;
        // (The server's form stays open until it is said to be saved.)
        var link = String(m.link || "");
        if (link !== "" && home) { home.machineLinkOpened(); openLink(link); }
    }
    // (A property so that an off screen test opens no browser.)
    property var openLink: function (link) { if (/^https?:\/\//.test(link)) Qt.openUrlExternally(link); }
    property var openSettings: function (permission) {
        Qt.openUrlExternally("x-apple.systempreferences:com.apple.preference.security?" + (permission === "screen_recording" ? "Privacy_ScreenCapture" : "Privacy_Accessibility"));
    }
    // A new version is there, and the agent that runs is not it yet.
    readonly property bool updated: String(m.waiting || "") !== "" && !(m.update && m.update.newer === true)
    function clearForm() { passwordField.text = ""; codeField.text = ""; joinField.text = ""; }
    function since(at, minute) {
        var min = Math.floor(Math.max(0, Date.now() / 1000 - at) / 60);
        if (min < 1) return I18n.t("just now");
        if (min < 60) return I18n.t("for %1 min").arg(min);
        return I18n.t("for %1 h %2 min").arg(Math.floor(min / 60)).arg(min % 60);
    }
    function signIn() {
        home.machineSignIn(addressField.text, userField.text, passwordField.text, codeField.text);
    }
    function ask(title, text, yes, work) {
        question.title = title; question.text = text; question.yes = yes; question.work = work;
        question.open();
    }

    onHomeChanged: reload()
    Component.onCompleted: reload()
    onVisibleChanged: {
        if (home) home.machineSeen(visible);
        if (visible) { minute++; reload(); } else { serverForm = false; clearForm(); chosenField.text = ""; chooser.close(); question.close(); }
    }
    Connections {
        target: page.home
        ignoreUnknownSignals: true
        function onChanged() { page.reload(); }
    }
    Timer { interval: 20000; repeat: true; running: page.visible; onTriggered: page.minute++ }

    // What came of the last change, in the block it was made in.
    component Said: Text {
        property string about: ""
        visible: page.m.about === about && String(page.m.said || "") !== ""
        Layout.fillWidth: true
        text: visible ? I18n.tError(String(page.m.said)) : ""
        textFormat: Text.PlainText
        color: page.m.bad === true ? Theme.danger : Theme.text
        font.pixelSize: 13
        wrapMode: Text.WordWrap
    }
    component Note: Text { Layout.fillWidth: true; color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
    component Label: Text { color: Theme.text; font.pixelSize: 13 }

    // ---- Nobody shares this computer ----
    Card {
        objectName: "hereNoAgent"
        visible: page.m.known === true && page.m.running !== true
        title: I18n.t("Nobody can connect to this computer now")
        Note { text: page.here.error ? I18n.t(String(page.here.error)) : I18n.t("The part of Lunaris that shares this computer is not running. Turning on sharing starts it.") }
        PrimaryButton { objectName: "hereStart"; enabled: !page.busy; text: I18n.t("Turn on sharing"); onClicked: page.home.idShare(true) }
    }

    // ---- Turned off for everyone, a server's people too ----
    Card {
        objectName: "hereAllOff"
        visible: page.here.allOff === true
        border.color: Theme.warning
        title: I18n.t("Control of this computer is off")
        Note { text: I18n.t("Nobody can connect, by ID or through a server. The settings below stay as they are.") }
        PrimaryButton { objectName: "hereAllOn"; enabled: !page.busy; text: I18n.t("Turn on"); onClicked: page.home.machineId("remote-on", "") }
    }

    // ---- macOS: what the person allows once, in System Settings ----
    Card {
        objectName: "herePermissions"
        visible: page.missing.length > 0
        border.color: Theme.warning
        title: I18n.t("One more step: let macOS share this Mac")
        Note { text: I18n.t("In the window that opens, turn on Lunaris in the list. macOS may ask for your password or Touch ID.") }
        Repeater {
            model: ["screen_recording", "accessibility"]
            delegate: RowLayout {
                id: permission
                required property string modelData
                readonly property bool screen: modelData === "screen_recording"
                readonly property bool given: page.missing.indexOf(modelData) < 0
                Layout.fillWidth: true
                spacing: 12
                Rectangle { implicitWidth: 9; implicitHeight: 9; radius: 5; color: permission.given ? Theme.success : Theme.warning }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { Layout.fillWidth: true; text: permission.screen ? I18n.t("Screen & System Audio Recording") : I18n.t("Accessibility"); color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.Medium; wrapMode: Text.WordWrap }
                    Text { Layout.fillWidth: true; text: permission.screen ? I18n.t("So the other person sees this screen and hears its sound.") : I18n.t("So the other person can use the mouse and the keyboard here."); color: Theme.textMuted; font.pixelSize: 12; wrapMode: Text.WordWrap }
                }
                Text { objectName: "hereGiven-" + permission.modelData; visible: permission.given; text: I18n.t("Allowed"); color: Theme.success; font.pixelSize: 13 }
                PrimaryButton { objectName: "hereAllow-" + permission.modelData; visible: !permission.given; text: I18n.t("Open System Settings"); onClicked: page.openSettings(permission.modelData) }
            }
        }
        Note { text: I18n.t("This goes away by itself a few seconds after both are on.") }
    }

    PageColumns {
        objectName: "hereColumns"
        first: [
            // ---- Connected now ----
            Card {
                objectName: "herePeople"
                visible: page.m.running === true && Array.isArray(page.m.people)
                title: I18n.t("Connected now")
                Note { objectName: "hereNobody"; visible: page.people.length === 0; text: I18n.t("Nobody is connected to this computer.") }
                Repeater {
                    model: page.people
                    delegate: RowLayout {
                        id: person
                        required property var modelData
                        readonly property string shown: modelData.name || (modelData.viewerId ? "ID " + modelData.viewerId : I18n.t("Someone (name not known)"))
                        Layout.fillWidth: true
                        spacing: 12
                        Rectangle { implicitWidth: 9; implicitHeight: 9; radius: 5; color: Theme.success }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text { Layout.fillWidth: true; text: person.shown; textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.Medium; elide: Text.ElideRight }
                            Text { text: page.since(person.modelData.since, page.minute); color: Theme.textMuted; font.pixelSize: 12 }
                        }
                        SecondaryButton { objectName: "hereEnd-" + person.modelData.id; text: I18n.t("Disconnect"); onClicked: page.home.machineDisconnect(person.modelData.id) }
                    }
                }
                Said { about: "people" }
            },
            // ---- By ID ----
            Card {
                objectName: "hereId"
                visible: page.here.agent === "here"
                title: I18n.t("Control by ID")
                head: Toggle {
                    objectName: "hereShare"
                    Accessible.name: I18n.t("Let someone control this computer")
                    enabled: !page.busy && page.here.allOff !== true
                    checkable: false
                    checked: page.here.enabled === true
                    onClicked: page.home.idShare(!checked)
                }
                Note { text: page.here.enabled === true ? I18n.t("ID %1. The password is on the Connect page.").arg(page.here.id || "") : I18n.t("Off. Nobody can connect to this computer by ID. You can still control others.") }
                ColumnLayout {
                    visible: page.here.enabled === true
                    Layout.fillWidth: true
                    spacing: 14
                    SettingLine {
                        title: I18n.t("Password")
                        hint: page.here.chosen === true ? I18n.t("Chosen by you.") : I18n.t("Made by Lunaris.")
                        SecondaryButton { objectName: "hereChoose"; enabled: !page.busy; text: I18n.t("Choose…"); onClicked: { chosenField.text = ""; chooser.open(); chosenField.input.forceActiveFocus(); } }
                        SecondaryButton { objectName: "hereNewPassword"; enabled: !page.busy; text: I18n.t("New password"); onClicked: page.home.idNewPassword() }
                    }
                    SettingLine {
                        title: I18n.t("Anyone with the password")
                        hint: I18n.t("No Lunadesk account is needed: only the password protects this computer.")
                        Toggle { objectName: "hereGuests"; enabled: !page.busy; checkable: false; checked: page.here.guests === true; Accessible.name: I18n.t("Anyone with the password"); onClicked: page.home.machineId(checked ? "guests-off" : "guests-on", "") }
                    }
                    SettingLine {
                        title: I18n.t("Clipboard text")
                        hint: I18n.t("Copy and paste text between the two computers (from the next session).")
                        Toggle { objectName: "hereClipboard"; enabled: !page.busy; checkable: false; checked: page.here.clipboard === true; Accessible.name: I18n.t("Clipboard text"); onClicked: page.home.machineId(checked ? "clipboard-off" : "clipboard-on", "") }
                    }
                    SettingLine {
                        visible: typeof page.here.files === "boolean"
                        title: I18n.t("Send and get files")
                        hint: I18n.t("Someone who controls this computer can send files to it and take files from it.")
                        Toggle { objectName: "hereFiles"; enabled: !page.busy; checkable: false; checked: page.here.files === true; Accessible.name: I18n.t("Send and get files"); onClicked: page.home.machineId(checked ? "files-off" : "files-on", "") }
                    }
                    SettingLine {
                        visible: typeof page.here.askNew === "boolean"
                        title: I18n.t("Ask about new people")
                        hint: page.here.askNew === false ? I18n.t("Off. Someone who connects for the first time is not asked about.")
                            : I18n.t("Shows \"Do you know this person?\" here on a first visit. Turn it off if nobody sits at this computer (from the next session).")
                        Toggle { objectName: "hereAskNew"; enabled: !page.busy; checkable: false; checked: page.here.askNew === true; Accessible.name: I18n.t("Ask about new people"); onClicked: page.home.machineId(checked ? "ask-new-off" : "ask-new-on", "") }
                    }
                    SettingLine {
                        title: I18n.t("Lunadesk accounts")
                        hint: page.here.anyAccount === true ? I18n.t("Any signed-in account that knows the password may connect.")
                            : I18n.t("Accounts that may connect with the password. The link opens in your browser, where you are signed in.")
                        SecondaryButton { objectName: "hereClaim"; enabled: !page.busy; text: I18n.t("Allow an account"); onClicked: page.home.machineId("claim", "") }
                    }
                    Repeater {
                        model: page.here.accountList || []
                        delegate: RowLayout {
                            id: account
                            required property string modelData
                            Layout.fillWidth: true
                            Icon { name: "user"; size: 17; color: Theme.textMuted }
                            Text { Layout.fillWidth: true; text: I18n.t("Account %1").arg(account.modelData); textFormat: Text.PlainText; color: Theme.text; font.pixelSize: 13; elide: Text.ElideRight }
                            SecondaryButton {
                                objectName: "hereForget-" + account.modelData
                                enabled: !page.busy
                                text: I18n.t("Remove")
                                onClicked: page.ask(I18n.t("Remove this account?"), I18n.t("It can no longer connect by its account. Its open session ends within seconds."), I18n.t("Remove"), function () { page.home.machineId("forget", account.modelData); })
                            }
                        }
                    }
                    Repeater {
                        model: page.here.blocked || []
                        delegate: RowLayout {
                            id: blocked
                            required property var modelData
                            Layout.fillWidth: true
                            Icon { name: "shield"; size: 17; color: Theme.textMuted }
                            Text { Layout.fillWidth: true; text: I18n.t("Blocked: %1").arg(blocked.modelData.shown); textFormat: Text.PlainText; color: Theme.text; font.pixelSize: 13; elide: Text.ElideRight }
                            SecondaryButton { objectName: "hereUnblock-" + blocked.modelData.id; enabled: !page.busy; text: I18n.t("Unblock"); onClicked: page.home.machineId("unblock", blocked.modelData.id) }
                        }
                    }
                }
                Said { objectName: "hereIdSaid"; about: "id" }
                Text { visible: text !== ""; Layout.fillWidth: true; text: I18n.t(String(page.here.error || "")); color: Theme.danger; font.pixelSize: 13; wrapMode: Text.WordWrap }
            }
        ]
        second: [
            // ---- The server ----
            Card {
                objectName: "hereServer"
                visible: page.m.running === true || page.joined
                title: I18n.t("Lunaris server")
                SettingLine {
                    visible: page.joined
                    title: String(page.m.server || I18n.t("A server"))
                    hint: page.m.leaving === true ? I18n.t("Leaving the server…")
                        : page.m.connected === true ? (page.m.throughLunadesk === true ? I18n.t("Connected, through Lunadesk") : I18n.t("Connected")) : I18n.t("Not connected")
                    SecondaryButton { objectName: "hereWeb"; visible: /^https?:\/\//.test(String(page.m.server || "")); text: I18n.t("Open web page"); onClicked: page.openLink(String(page.m.server)) }
                }
                // Its address at Lunadesk, for an administrator signed in to it.
                ColumnLayout {
                    objectName: "hereLunadesk"
                    visible: page.joined && page.luna !== null
                    Layout.fillWidth: true
                    spacing: 10
                    Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 16
                        ColumnLayout {
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignTop
                            spacing: 4
                            Text { Layout.fillWidth: true; text: I18n.t("Address from anywhere (Lunadesk)"); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
                            Text { objectName: "hereLunadeskAddress"; Layout.fillWidth: true; text: page.lunaOf("address").replace(/^https:\/\//, ""); textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 15; font.weight: Font.DemiBold; wrapMode: Text.WrapAnywhere }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                Rectangle { implicitWidth: 8; implicitHeight: 8; radius: 4; color: page.lunaOf("phase") === "connected" ? Theme.success : page.lunaWaits ? Theme.warning : Theme.danger }
                                Text { objectName: "hereLunadeskState"; Layout.fillWidth: true; text: page.lunaSays; color: Theme.text; font.pixelSize: 13; wrapMode: Text.WordWrap }
                            }
                            Text {
                                objectName: "hereLunadeskTwoStep"
                                Layout.fillWidth: true
                                readonly property bool on: !!page.luna && page.luna.twoStep === true
                                text: on ? I18n.t("Signing in there needs two-step sign-in.") : I18n.t("A password alone is enough to sign in there. Requiring two-step sign-in on its web page is safer.")
                                color: on ? Theme.textMuted : Theme.warning
                                font.pixelSize: 13
                                wrapMode: Text.WordWrap
                            }
                            Flow {
                                Layout.fillWidth: true
                                Layout.topMargin: 6
                                spacing: 8
                                SecondaryButton { objectName: "hereLunadeskCopy"; text: addressCopied.running ? I18n.t("Copied") : I18n.t("Copy address"); onClicked: { clip.text = page.lunaOf("address"); clip.selectAll(); clip.copy(); clip.text = ""; addressCopied.restart(); } }
                                SecondaryButton { objectName: "hereLunadeskOpen"; text: I18n.t("Open web page"); onClicked: page.openLink(page.lunaOf("address")) }
                            }
                            Timer { id: addressCopied; interval: 1500 }
                            TextEdit { id: clip; visible: false }
                        }
                        ColumnLayout {
                            visible: page.lunaOf("qr") !== ""
                            Layout.alignment: Qt.AlignTop
                            spacing: 4
                            Image { objectName: "hereLunadeskQr"; Layout.preferredWidth: 104; Layout.preferredHeight: 104; source: page.lunaOf("qr"); fillMode: Image.PreserveAspectFit; smooth: false; Accessible.role: Accessible.Graphic; Accessible.name: I18n.t("QR code of the address") }
                            Text { Layout.preferredWidth: 104; horizontalAlignment: Text.AlignHCenter; text: I18n.t("For a phone"); color: Theme.textMuted; font.pixelSize: 12; wrapMode: Text.WordWrap }
                        }
                    }
                    Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border }
                }
                Note { visible: !page.joined; text: I18n.t("For companies and for several computers: a server of your own manages them and who may use them. It is not needed to connect by ID.") }
                Flow {
                    visible: !page.serverForm
                    Layout.fillWidth: true
                    spacing: 8
                    SecondaryButton { objectName: "hereJoin"; enabled: !page.busy; text: page.joined ? I18n.t("Use another server") : I18n.t("Add to a server"); onClicked: page.serverForm = true }
                    SecondaryButton {
                        objectName: "hereLeave"
                        visible: page.joined && page.m.leaving !== true
                        enabled: !page.busy
                        text: I18n.t("Leave server")
                        onClicked: page.ask(I18n.t("Leave this server?"), I18n.t("The server removes this computer from its list and nobody can connect to it through that server any more. The other settings stay."), I18n.t("Leave"), function () { page.home.machineLeave(); })
                    }
                }
                ColumnLayout {
                    objectName: "hereServerForm"
                    visible: page.serverForm
                    Layout.fillWidth: true
                    spacing: 8
                    ColumnLayout {
                        visible: !page.byCode
                        Layout.fillWidth: true
                        spacing: 6
                        Note { text: I18n.t("Sign in with an administrator account of the server.") }
                        Label { text: I18n.t("Server address") }
                        InputField { id: addressField; objectName: "hereAddress"; placeholder: "192.168.1.5:8443"; input.inputMethodHints: Qt.ImhUrlCharactersOnly; onAccepted: userField.input.forceActiveFocus() }
                        Label { text: I18n.t("Username") }
                        InputField { id: userField; objectName: "hereUser"; input.inputMethodHints: Qt.ImhNoAutoUppercase; onAccepted: passwordField.input.forceActiveFocus() }
                        Label { text: I18n.t("Password") }
                        InputField { id: passwordField; objectName: "herePassword"; password: true; onAccepted: page.signIn() }
                        Label { visible: codeField.visible; text: I18n.t("Two-step code") }
                        InputField { id: codeField; objectName: "hereCode"; visible: page.m.codeNeeded === true; placeholder: "123456"; input.inputMethodHints: Qt.ImhDigitsOnly; onAccepted: page.signIn() }
                    }
                    ColumnLayout {
                        visible: page.byCode
                        Layout.fillWidth: true
                        spacing: 6
                        Note { text: I18n.t("On the server's web page open \"Add computer\", copy the join code and paste it here.") }
                        InputField { id: joinField; objectName: "hereJoinCode"; placeholder: "LJ1.…"; onAccepted: page.home.machineJoin(text) }
                    }
                    Flow {
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        spacing: 8
                        PrimaryButton { objectName: "hereJoinGo"; enabled: !page.busy; text: page.m.busy === "join" ? I18n.t("Connecting…") : I18n.t("Connect"); onClicked: page.byCode ? page.home.machineJoin(joinField.text) : page.signIn() }
                        SecondaryButton { objectName: "hereOtherWay"; enabled: !page.busy; text: page.byCode ? I18n.t("Sign in instead") : I18n.t("Use a join code"); onClicked: page.byCode = !page.byCode }
                        SecondaryButton { text: I18n.t("Cancel"); onClicked: { page.serverForm = false; page.clearForm(); } }
                    }
                }
                Said { objectName: "hereServerSaid"; about: "server" }
            },
            // ---- A server on this computer ----
            Card {
                objectName: "hereOwnServer"
                visible: !!page.m.ownServer
                title: I18n.t("Server on this computer")
                head: Toggle {
                    objectName: "hereServerSwitch"
                    visible: page.own.installed === true
                    Accessible.name: I18n.t("Server on this computer")
                    enabled: !page.busy
                    checkable: false
                    checked: page.own.is === "on" || page.own.is === "starting"
                    onClicked: {
                        if (!checked) page.home.machineServer(true);
                        else page.ask(I18n.t("Turn off the server?"), I18n.t("Everyone who is connected through it is cut off, you too if you are here through it. It stays off after a restart. Accounts, computers and settings are kept."), I18n.t("Turn off"), function () { page.home.machineServer(false); });
                    }
                }
                Note {
                    objectName: "hereServerState"
                    text: page.m.busy === "serverSetUp" ? I18n.t("Setting the server up… Its page opens when it is ready.")
                        : page.own.installed !== true ? I18n.t("There is none. It is only needed to manage several computers and accounts yourself, and this computer would have to stay on.")
                        : page.m.busy === "serverOn" ? I18n.t("Turning the server on…") : page.m.busy === "serverOff" ? I18n.t("Turning the server off…")
                        : page.own.is === "failed" ? I18n.t("The server stopped because of an error. Turn it on to try again.")
                        : page.own.is === "off" ? I18n.t("Off. Nobody can sign in to it, and it does not start with the computer.")
                        : page.own.is === "starting" || page.own.answers !== true ? I18n.t("Starting…")
                        : page.own.setup === true ? I18n.t("On. It has no administrator yet: choose the name and the password on its page.")
                        : I18n.t("On. Its page on this computer: %1").arg(String(page.own.page))
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 8
                    visible: page.own.installed !== true || page.own.answers === true
                    PrimaryButton { objectName: "hereServerSetup"; visible: page.own.setup === true; text: I18n.t("Create the administrator account"); onClicked: page.openLink(String(page.own.page)) }
                    SecondaryButton { objectName: "hereServerPage"; visible: page.own.answers === true && page.own.setup !== true; text: I18n.t("Open web page"); onClicked: page.openLink(String(page.own.page)) }
                    SecondaryButton { objectName: "hereServerMake"; visible: page.own.installed !== true && page.own.canSetUp === true; enabled: !page.busy; text: I18n.t("Set up a server here"); onClicked: page.home.machineServerSetUp() }
                    SecondaryButton { objectName: "hereServerGet"; visible: page.own.installed !== true && page.own.canSetUp !== true; text: I18n.t("Get the server"); onClicked: page.openLink("https://lunadesk.net/#install") }
                }
                Said { objectName: "hereOwnServerSaid"; about: "ownServer" }
            },
            // ---- The agent ----
            Card {
                objectName: "hereAgent"
                visible: page.m.known === true
                title: "Lunaris"
                SettingLine {
                    title: page.m.update && page.m.update.newer === true ? I18n.t("Version %1 is available").arg(page.m.update.latest) : I18n.t("Version %1").arg(page.m.version || "")
                    hint: page.m.busy === "update" ? I18n.t("Downloading and checking the release, then installing it. You may be asked for an administrator's password.")
                        : page.m.update && page.m.update.newer === true ? I18n.t("This computer runs %1.").arg(page.m.version || "")
                        : page.updated ? I18n.t("Version %1 is installed, but sharing still runs the old one. Restart it to change over; open sessions end.").arg(page.m.waiting)
                        : page.m.checking === true ? I18n.t("Checking…") : page.m.update ? I18n.t("Up to date") : ""
                    PrimaryButton {
                        objectName: "hereUpdate"
                        visible: !!page.m.update && page.m.update.newer === true
                        enabled: !page.busy
                        text: page.m.busy === "update" ? I18n.t("Updating…") : page.m.update && page.m.update.how === "page" ? I18n.t("Open the releases page") : I18n.t("Update now")
                        onClicked: if (page.m.update.how === "page") page.openLink(String(page.m.update.page)); else page.home.machineUpdate()
                    }
                    PrimaryButton { objectName: "hereChangeOver"; visible: page.updated; enabled: !page.busy; text: I18n.t("Restart"); onClicked: page.home.machineRestart() }
                    SecondaryButton { objectName: "hereCheck"; visible: !page.updated && !(page.m.update && page.m.update.newer === true); enabled: page.m.checking !== true; text: I18n.t("Check for updates"); onClicked: page.home.machineCheckUpdate() }
                }
                SettingLine {
                    visible: typeof page.m.autostart === "boolean"
                    title: I18n.t("Start with the computer")
                    hint: I18n.t("This computer can be reached after a restart without opening Lunaris.")
                    Toggle { objectName: "hereAutostart"; enabled: !page.busy; checkable: false; checked: page.m.autostart === true; Accessible.name: I18n.t("Start with the computer"); onClicked: page.home.machineAutostart(!checked) }
                }
                SettingLine {
                    visible: page.m.running === true
                    title: I18n.t("Restart sharing")
                    hint: I18n.t("If this computer cannot be reached. Open sessions end.")
                    SecondaryButton { objectName: "hereRestart"; enabled: !page.busy; text: I18n.t("Restart"); onClicked: page.home.machineRestart() }
                }
                Said { objectName: "hereAgentSaid"; about: "agent" }
            }
        ]
    }
    Note { visible: Qt.platform.os === "windows"; text: I18n.t("Windows asks for an administrator when something here is changed.") }

    DialogFrame {
        id: question
        objectName: "hereQuestion"
        property string text: ""
        property string yes: ""
        property var work: null
        width: Math.min(420, page.width - 32)
        header: null
        onOpened: noButton.forceActiveFocus()
        contentItem: ColumnLayout {
            spacing: 14
            Text { Layout.fillWidth: true; text: question.title; color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
            Text { Layout.fillWidth: true; text: question.text; color: Theme.text; font.pixelSize: 14; wrapMode: Text.WordWrap }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { id: noButton; text: I18n.t("Cancel"); onClicked: question.close() }
                PrimaryButton { objectName: "hereYes"; text: question.yes; onClicked: { var work = question.work; question.close(); if (work) work(); } }
            }
        }
    }
    DialogFrame {
        id: chooser
        objectName: "hereChooser"
        width: Math.min(440, page.width - 32)
        onClosed: chosenField.text = ""
        function keep() { if (chosenField.text.trim() === "") return; page.home.machineId("password", chosenField.text); close(); }
        contentItem: ColumnLayout {
            spacing: 14
            Text { Layout.fillWidth: true; text: I18n.t("Choose the password"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
            InputField { id: chosenField; objectName: "hereChosen"; password: true; input.maximumLength: 128; onAccepted: chooser.keep() }
            Text { Layout.fillWidth: true; text: I18n.t("At least 12 characters (spaces do not count) and hard to guess; not the ID, the computer's name or your name."); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { text: I18n.t("Cancel"); onClicked: chooser.close() }
                PrimaryButton { objectName: "hereKeep"; text: I18n.t("Save"); onClicked: chooser.keep() }
            }
        }
    }
}
