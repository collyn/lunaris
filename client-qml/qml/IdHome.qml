import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// The app's first screen: this computer's ID and password for someone who
// helps here, and the box that reaches another computer by its ID. No
// server and no account (home_bridge.rs `id`, id_app.rs). The very first
// time it asks what the app is wanted for; this computer lets nobody in
// before that was answered with "help me".
// Under the box, the computers used before and, signed in to a Lunaris
// server, that server's (HomeView.qml).
Item {
    id: view

    // The HomeBridge object, and its state (read again on `changed()`).
    property var home: null
    property var st: ({})
    readonly property var ids: st.id || ({})
    readonly property var here: ids.here || ({})
    readonly property bool sharing: here.enabled === true
    readonly property bool agentHere: here.agent === "here"
    readonly property bool welcome: ids.welcome === true
    readonly property bool opening: String(st.connecting || "") !== ""
    // What went wrong with a stream or a link, else what was wrong with
    // what was typed here.
    property string localError: ""
    readonly property string errorText: localError !== "" ? I18n.t(localError) : I18n.tError(String(st.error || ""))
    // Shown with the eye only, and not for longer than it takes to read out.
    property bool passwordShown: false
    property alias passwordHides: hidePassword.interval
    Timer { id: hidePassword; interval: 30000; running: view.passwordShown; onTriggered: view.passwordShown = false }
    // "ID copied", for a moment.
    property string copiedText: ""
    readonly property bool narrow: width < 760 || height < 460

    signal serverRequested()
    /// This computer's own page (who may connect, its server).
    signal settingsRequested()
    /// The files of a computer of the server were opened (HomeView.qml).
    signal filesOpened(string id)

    function reload() {
        var next = {};
        try { next = JSON.parse(home ? home.state() : "{}") || {}; } catch (e) { next = {}; }
        st = next;
        var again = String((next.id || {}).askAgain || "");
        if (again !== "" && view.visible) {
            home.idAskedAgain();
            askPassword(again, "Wrong password.");
        }
    }

    function shownId(digits) {
        return String(digits || "").replace(/(\d{3})(?=\d)/g, "$1 ");
    }
    /// Lunadesk's page that connects by ID. The ID is after the "#": it
    /// stays in the browser.
    function webLink(id) { return "https://app.lunadesk.net/remote" + (id !== "" ? "#id=" + id : ""); }
    property var openLink: function (link) { Qt.openUrlExternally(link); }
    function opened(id) { return (st.open || []).indexOf(id) >= 0; }
    function digitsOf(text) { return String(text || "").replace(/[\s-]/g, ""); }
    function computer(id) {
        var all = ids.recent || [];
        for (var i = 0; i < all.length; i++) if (all[i].id === id) return all[i];
        return null;
    }
    function nameOf(id) {
        var c = computer(id);
        return c && c.name ? c.name : shownId(id);
    }

    // The ID typed: its password is asked for, unless it is remembered.
    function start(id) {
        if (!home || opening) return;
        // Open already: its window comes forward.
        if (opened(digitsOf(id)) && home.showWindow(digitsOf(id))) return;
        var digits = digitsOf(id);
        localError = "";
        if (!/^\d{12}$/.test(digits)) {
            localError = "An ID has 12 digits.";
            idField.input.forceActiveFocus();
            return;
        }
        home.dismiss();
        var c = computer(digits);
        if (c && c.remembered) {
            localError = home.idConnect(digits, "", false);
            return;
        }
        askPassword(digits, "");
    }
    function askPassword(id, why) {
        passwordDialog.computerId = id;
        passwordDialog.why = why;
        passwordField.text = "";
        rememberBox.checked = false;
        passwordDialog.open();
        passwordField.input.forceActiveFocus();
    }
    function sendPassword() {
        var why = home.idConnect(passwordDialog.computerId, passwordField.text, rememberBox.checked);
        if (why !== "") { passwordDialog.why = why; return; }
        passwordField.text = "";
        passwordDialog.close();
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

    function ago(seconds) {
        if (!seconds) return "";
        var days = Math.floor((Date.now() / 1000 - seconds) / 86400);
        if (days <= 0) return I18n.t("Today");
        if (days === 1) return I18n.t("Yesterday");
        if (days < 30) return I18n.t("%1 days ago").arg(days);
        return new Date(seconds * 1000).toLocaleDateString(Qt.locale(), Locale.ShortFormat);
    }

    function focusFirst() { if (!welcome) idField.input.forceActiveFocus(); }

    onHomeChanged: reload()
    Component.onCompleted: reload()
    onVisibleChanged: if (visible) reload(); else { passwordShown = false; passwordDialog.close(); chooser.close(); hereMenu.close(); passwordField.text = ""; }

    Connections {
        target: view.home
        ignoreUnknownSignals: true
        function onChanged() { view.reload(); }
    }
    TextEdit { id: clip; visible: false }
    Timer { id: copiedTimer; interval: 2500; onTriggered: view.copiedText = "" }

    Rectangle { anchors.fill: parent; color: Theme.bg }

    // ---- The first screen ever ----
    component Choice: AbstractButton {
        id: choice
        property string iconName: ""
        property string title: ""
        property string about: ""
        Layout.fillWidth: true
        implicitHeight: choiceRow.implicitHeight + 32
        hoverEnabled: true
        Accessible.name: title
        Accessible.description: about
        background: Rectangle {
            radius: Theme.radiusLg
            color: choice.hovered || choice.activeFocus ? Theme.surface2 : Theme.surface
            border.color: choice.hovered || choice.activeFocus ? Theme.accent : Theme.borderStrong
        }
        contentItem: Item {
            RowLayout {
                id: choiceRow
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 18; rightMargin: 18 }
                spacing: 16
                Icon { name: choice.iconName; size: 26; color: Theme.accentFg }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 3
                    Text { Layout.fillWidth: true; text: choice.title; color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
                    Text { Layout.fillWidth: true; text: choice.about; color: Theme.textMuted; font.pixelSize: 14; wrapMode: Text.WordWrap }
                }
            }
        }
    }

    ColumnLayout {
        objectName: "idWelcome"
        visible: view.welcome
        anchors.centerIn: parent
        width: Math.min(parent.width - 40, 580)
        spacing: 14
        Text {
            Layout.fillWidth: true
            Layout.bottomMargin: 8
            text: I18n.t("What do you want to use Lunaris for?")
            color: Theme.textStrong
            font.pixelSize: view.narrow ? 22 : 28
            font.weight: Font.Bold
            wrapMode: Text.WordWrap
        }
        Choice {
            objectName: "idWelcomeHelp"
            iconName: "monitor"
            title: I18n.t("Get help on this computer")
            about: I18n.t("Turns on an ID and a password for you to read to the person who helps. You can turn it off at any time.")
            onClicked: { view.home.idWelcomed(true); view.focusFirst(); }
        }
        Choice {
            objectName: "idWelcomeControl"
            iconName: "link"
            title: I18n.t("Control another computer")
            about: I18n.t("Nobody can connect to this computer until you turn that on.")
            onClicked: { view.home.idWelcomed(false); view.focusFirst(); }
        }
        Flow {
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 4
            Text { width: Math.min(implicitWidth, parent.width); height: Math.max(32, implicitHeight); verticalAlignment: Text.AlignVCenter; text: I18n.t("No account needed. Does your company have its own server?"); color: Theme.textMuted; font.pixelSize: 14; wrapMode: Text.WordWrap }
            LinkButton { objectName: "idWelcomeServer"; text: I18n.t("Sign in to it"); onClicked: { view.home.idWelcomed(false); view.serverRequested(); } }
        }
    }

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

    // A label and its value, beside a bar.
    component Barred: RowLayout {
        default property alias content: barredColumn.data
        Layout.fillWidth: true
        spacing: 12
        Rectangle { Layout.fillHeight: true; implicitWidth: 3; radius: 1.5; color: Theme.accent }
        ColumnLayout { id: barredColumn; Layout.fillWidth: true; spacing: 0 }
    }

    // ---- The screen ----
    // This computer beside the others; all of it one page that scrolls in a
    // narrow or low window (else only the list of computers does).
    Item {
        anchors.fill: parent
        visible: !view.welcome

        Flickable {
            id: scroller
            objectName: "idScroller"
            anchors.fill: parent
            clip: true
            contentWidth: width
            contentHeight: view.narrow ? page.implicitHeight + 40 : height
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            ScrollBar.vertical: ScrollBar { policy: scroller.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }

            GridLayout {
                id: page
                x: view.narrow ? 16 : 28
                y: 24
                width: scroller.width - 2 * x
                height: view.narrow ? implicitHeight : scroller.height - y
                columns: view.narrow ? 1 : 2
                columnSpacing: 40
                rowSpacing: 24

                // This computer: its ID and password, each beside a bar.
                Item {
                    objectName: "idPanel"
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: view.narrow
                    Layout.preferredWidth: view.narrow ? -1 : 290
                    // The other computer comes first in a narrow window.
                    Layout.row: view.narrow ? 1 : 0
                    Layout.column: 0
                    Layout.rowSpan: view.narrow ? 1 : 2
                    implicitHeight: hereColumn.implicitHeight + (view.narrow ? 24 : 0)

                    Rectangle { visible: view.narrow; width: parent.width; height: 1; color: Theme.border }
                    ColumnLayout {
                        id: hereColumn
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                        spacing: 6
                        RowLayout {
                            Layout.fillWidth: true
                            Text { Layout.fillWidth: true; text: I18n.t("This computer"); color: Theme.textStrong; font.pixelSize: 24; font.weight: Font.Bold; elide: Text.ElideRight }
                            BusyIndicator { visible: view.here.busy === true; running: visible; implicitWidth: 24; implicitHeight: 24 }
                            Toggle {
                                objectName: "idShare"
                                Accessible.name: I18n.t("Let someone control this computer")
                                enabled: view.here.busy !== true && view.here.agent !== "asking"
                                // The switch shows what the computer does,
                                // not what was pressed.
                                checkable: false
                                checked: view.sharing
                                onClicked: view.home.idShare(!view.sharing)
                            }
                        }
                        Text {
                            objectName: "idOffText"
                            visible: !view.sharing
                            Layout.fillWidth: true
                            text: view.here.agent === "asking" ? "" : I18n.t("Off. Nobody can connect to this computer by ID. You can still control others.")
                            color: Theme.textMuted
                            font.pixelSize: 14
                            lineHeight: 1.2
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            visible: view.sharing && view.here.guests === true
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

                        Barred {
                            visible: view.sharing
                            Layout.topMargin: 12
                            RowLayout {
                                Layout.fillWidth: true
                                Text { Layout.fillWidth: true; text: "ID"; color: Theme.textMuted; font.pixelSize: 13 }
                                IconButton { id: moreButton; objectName: "idMore"; iconName: "more"; tip: I18n.t("More"); onClicked: hereMenu.popup(this, 0, height) }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6
                                Text {
                                    objectName: "idHere"
                                    Layout.fillWidth: true
                                    Layout.maximumWidth: Math.ceil(implicitWidth) + 1
                                    text: view.here.id || ""
                                    color: Theme.textStrong
                                    font.pixelSize: 25
                                    fontSizeMode: Text.HorizontalFit
                                    minimumPixelSize: 16
                                    TapHandler { onTapped: view.copy(view.here.id, I18n.t("ID copied")) }
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                }
                                IconButton { objectName: "idCopy"; iconName: "copy"; tip: I18n.t("Copy the ID"); onClicked: view.copy(view.here.id, I18n.t("ID copied")) }
                                Item { Layout.fillWidth: true; Layout.minimumWidth: 0 }
                            }
                        }
                        Barred {
                            visible: view.sharing
                            Layout.topMargin: 12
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
                                IconButton { objectName: "idEye"; iconName: view.passwordShown ? "eyeOff" : "eye"; tip: view.passwordShown ? I18n.t("Hide the password") : I18n.t("Show the password"); onClicked: view.passwordShown = !view.passwordShown }
                                IconButton { objectName: "idNewPassword"; iconName: "refresh"; tip: I18n.t("New password"); enabled: view.here.busy !== true; onClicked: view.home.idNewPassword() }
                                IconButton { objectName: "idChoose"; iconName: "edit"; tip: I18n.t("Choose the password"); enabled: view.here.busy !== true; onClicked: chooser.open() }
                            }
                        }

                        RowLayout {
                            visible: view.sharing
                            Layout.topMargin: 12
                            Layout.fillWidth: true
                            spacing: 8
                            Rectangle { implicitWidth: 8; implicitHeight: 8; radius: 4; color: view.here.online === true ? Theme.success : Theme.warning }
                            Text {
                                objectName: "idOnline"
                                Layout.fillWidth: true
                                text: view.copiedText !== "" ? view.copiedText : view.here.online === true ? I18n.t("Ready for connections") : I18n.t("Connecting to Lunadesk…")
                                color: Theme.textMuted
                                font.pixelSize: 13
                                wrapMode: Text.WordWrap
                            }
                        }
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
                }

                // Another computer.
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    Layout.row: 0
                    Layout.column: view.narrow ? 0 : 1
                    spacing: 8
                    Text { Layout.fillWidth: true; text: I18n.t("Control another computer"); color: Theme.textStrong; font.pixelSize: 24; font.weight: Font.Bold; wrapMode: Text.WordWrap }
                    Text { Layout.topMargin: 6; text: I18n.t("ID of the other computer"); color: Theme.text; font.pixelSize: 14 }
                    GridLayout {
                        id: idRow
                        Layout.fillWidth: true
                        // The browser's button beside the other where it fits.
                        readonly property bool roomy: width >= 540
                        columns: roomy ? 3 : 2
                        columnSpacing: 10
                        rowSpacing: 8
                        InputField {
                            id: idField
                            objectName: "idField"
                            implicitHeight: 46
                            fontSize: 19
                            placeholder: "123 456 789 012"
                            input.inputMethodHints: Qt.ImhDigitsOnly
                            input.maximumLength: 32
                            Connections {
                                target: idField.input
                                function onTextEdited() {
                                    // Grouped as it is read out, while the
                                    // end is being typed.
                                    view.localError = "";
                                    var digits = view.digitsOf(idField.text);
                                    if (/^\d{0,12}$/.test(digits) && idField.input.cursorPosition === idField.text.length)
                                        idField.text = view.shownId(digits);
                                }
                            }
                            onAccepted: view.start(text)
                        }
                        PrimaryButton { objectName: "idConnect"; implicitHeight: 46; leftPadding: 24; rightPadding: 24; text: view.opening ? I18n.t("Connecting…") : I18n.t("Connect"); enabled: !view.opening; onClicked: view.start(idField.text) }
                        SecondaryButton {
                            objectName: "idWeb"
                            implicitHeight: idRow.roomy ? 46 : 36
                            Layout.columnSpan: idRow.roomy ? 1 : 2
                            text: I18n.t("Open in the browser")
                            onClicked: { var d = view.digitsOf(idField.text); view.openLink(view.webLink(/^\d{12}$/.test(d) ? d : "")); }
                        }
                    }
                    RowLayout {
                        objectName: "idNotice"
                        visible: view.errorText !== "" && !passwordDialog.visible
                        Layout.fillWidth: true
                        Text { objectName: "idNoticeText"; Layout.fillWidth: true; text: view.errorText; color: Theme.danger; font.pixelSize: 14; wrapMode: Text.WordWrap; textFormat: Text.PlainText }
                        IconButton { iconName: "close"; tip: I18n.t("Close"); onClicked: { view.localError = ""; view.home.dismiss(); } }
                    }

                }

                HomeView {
                    id: computers
                    objectName: "homeView"
                    Layout.row: view.narrow ? 2 : 1
                    Layout.column: view.narrow ? 0 : 1
                    Layout.fillWidth: true
                    Layout.fillHeight: !view.narrow
                    Layout.minimumHeight: 0
                    Layout.topMargin: 8
                    margin: 0
                    flat: view.narrow
                    quiet: true
                    home: view.home
                    openLink: function (link) { if (link !== "") view.openLink(link); }
                    onFilesOpened: (id) => view.filesOpened(id)
                    onSignInAsked: view.serverRequested()
                    onIdAsked: (id) => view.start(id)
                    onIdMenuAsked: (id, item) => { rowMenu.of = view.computer(id) || ({ id: id }); rowMenu.popup(item, 0, item.height); }
                    onReached: (y, size) => {
                        var top = page.y + computers.y + y;
                        if (top < scroller.contentY) scroller.contentY = Math.max(0, top - 8);
                        else if (top + size > scroller.contentY + scroller.height) scroller.contentY = top + size - scroller.height + 8;
                    }
                }
            }
        }
    }

    ThemedMenu {
        id: hereMenu
        MenuItem { objectName: "idCopyBoth"; text: I18n.t("Copy the ID and the password"); onTriggered: view.copy(view.invitation(), I18n.t("ID and password copied")) }
        MenuItem { objectName: "idHereSettings"; text: I18n.t("Who can connect…"); onTriggered: view.settingsRequested() }
    }
    DialogFrame {
        id: chooser
        objectName: "idChooser"
        width: Math.min(440, view.width - 32)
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

    ThemedMenu {
        id: rowMenu
        property var of: ({})
        MenuItem { objectName: "idRowWeb"; text: I18n.t("Open in the browser"); onTriggered: view.openLink(view.webLink(rowMenu.of.id)) }
        MenuItem { objectName: "idRename"; text: I18n.t("Name…"); onTriggered: { renameField.text = rowMenu.of.name || ""; renameDialog.of = rowMenu.of.id; renameDialog.open(); renameField.input.forceActiveFocus(); } }
        MenuItem { objectName: "idForget"; text: I18n.t("Remove from the list"); onTriggered: view.home.idForget(rowMenu.of.id) }
    }

    DialogFrame {
        id: renameDialog
        property string of: ""
        width: Math.min(400, view.width - 32)
        contentItem: ColumnLayout {
            spacing: 14
            Text { Layout.fillWidth: true; text: I18n.t("Name of %1").arg(view.shownId(renameDialog.of)); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
            InputField { id: renameField; objectName: "idRenameField"; placeholder: I18n.t("Name"); input.maximumLength: 64; onAccepted: renameDialog.keep() }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { text: I18n.t("Cancel"); onClicked: renameDialog.close() }
                PrimaryButton { text: I18n.t("Save"); onClicked: renameDialog.keep() }
            }
        }
        function keep() { view.home.idRename(of, renameField.text); close(); }
    }

    DialogFrame {
        id: passwordDialog
        objectName: "idPasswordDialog"
        property string computerId: ""
        property string why: ""
        width: Math.min(440, view.width - 32)
        onClosed: passwordField.text = ""
        contentItem: ColumnLayout {
            spacing: 14
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                Text { objectName: "idPasswordTitle"; Layout.fillWidth: true; text: I18n.t("Connect to %1").arg(view.nameOf(passwordDialog.computerId)); textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 20; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
                Text { visible: view.nameOf(passwordDialog.computerId) !== view.shownId(passwordDialog.computerId); text: "ID " + view.shownId(passwordDialog.computerId); color: Theme.textMuted; font.pixelSize: 13 }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6
                Text { text: I18n.t("Password"); color: Theme.text; font.pixelSize: 14 }
                // Shown as typed: it is read out by someone, and is good
                // for that computer only.
                InputField { id: passwordField; objectName: "idPasswordField"; implicitHeight: 46; fontSize: 18; placeholder: ""; input.inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData; input.maximumLength: 200; onAccepted: view.sendPassword() }
                Text { objectName: "idPasswordWhy"; visible: passwordDialog.why !== ""; Layout.fillWidth: true; text: I18n.t(passwordDialog.why); color: Theme.danger; font.pixelSize: 13; wrapMode: Text.WordWrap }
                Text { Layout.fillWidth: true; text: I18n.t("Ask the person at the other computer. The password is right below the ID in their app."); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
            }
            CheckRow { id: rememberBox; objectName: "idRemember"; text: I18n.t("Remember the password on this computer") }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { implicitHeight: 42; text: I18n.t("Back"); onClicked: passwordDialog.close() }
                PrimaryButton { objectName: "idPasswordConnect"; implicitHeight: 42; text: I18n.t("Connect"); onClicked: view.sendPassword() }
            }
        }
    }
}
