import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// The app's first screen: this computer's ID and password for someone who
// helps here, and the box that reaches another computer by its ID. No
// server and no account (home_bridge.rs `id`, id_app.rs). The very first
// time it asks what the app is wanted for; this computer lets nobody in
// before that was answered with "help me".
// A Lunaris server's computers are behind "Sign in to a server".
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
    property bool passwordShown: true
    // "ID copied", for a moment.
    property string copiedText: ""
    readonly property bool narrow: width < 760
    // What the window goes back to: someone signed in to a server.
    property bool canGoBack: false

    signal serverRequested()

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
    onVisibleChanged: if (visible) reload(); else { passwordDialog.close(); passwordField.text = ""; }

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
            LinkButton { objectName: "idWelcomeServer"; text: I18n.t("Sign in to it"); onClicked: view.serverRequested() }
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

    // ---- The screen ----
    ColumnLayout {
        anchors.fill: parent
        visible: !view.welcome
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 56
            color: Theme.surface
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }
            RowLayout {
                anchors { fill: parent; leftMargin: 20; rightMargin: 14 }
                spacing: 10
                Image { source: "icon.png"; sourceSize.width: 48; sourceSize.height: 48; Layout.preferredWidth: 24; Layout.preferredHeight: 24 }
                Text { text: "Lunaris"; color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.Bold }
                Item { Layout.fillWidth: true }
                SecondaryButton {
                    objectName: "idServer"
                    text: view.canGoBack ? I18n.t("My server's computers") : I18n.t("Sign in to a server")
                    onClicked: view.serverRequested()
                }
            }
        }

        Flickable {
            id: scroller
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: page.implicitHeight + 48
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            ScrollBar.vertical: ScrollBar { policy: scroller.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }

            GridLayout {
                id: page
                x: Math.max(16, Math.round((scroller.width - width) / 2))
                y: 24
                width: Math.min(scroller.width - 32, 1000)
                columns: view.narrow ? 1 : 2
                columnSpacing: 28
                rowSpacing: 24

                // This computer.
                Rectangle {
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: view.narrow
                    Layout.preferredWidth: view.narrow ? -1 : 330
                    // The other computer comes first in a narrow window.
                    Layout.row: view.narrow ? 1 : 0
                    Layout.column: 0
                    implicitHeight: hereColumn.implicitHeight + 40
                    radius: Theme.radiusLg
                    color: Theme.surface
                    border.color: Theme.border

                    ColumnLayout {
                        id: hereColumn
                        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 20 }
                        spacing: 12
                        RowLayout {
                            Layout.fillWidth: true
                            Text { Layout.fillWidth: true; text: I18n.t("This computer"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold }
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

                        ColumnLayout {
                            visible: view.sharing
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: "ID"; color: Theme.textMuted; font.pixelSize: 13 }
                            RowLayout {
                                Layout.fillWidth: true
                                Text {
                                    objectName: "idHere"
                                    Layout.fillWidth: true
                                    text: view.here.id || ""
                                    color: Theme.textStrong
                                    font.pixelSize: 26
                                    font.weight: Font.DemiBold
                                    fontSizeMode: Text.HorizontalFit
                                    minimumPixelSize: 16
                                }
                                IconButton { objectName: "idCopy"; iconName: "copy"; tip: I18n.t("Copy the ID"); implicitWidth: 36; implicitHeight: 36; onClicked: view.copy(view.here.id, I18n.t("ID copied")) }
                            }
                            Text { Layout.topMargin: 8; text: I18n.t("Password"); color: Theme.textMuted; font.pixelSize: 13 }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 2
                                Text {
                                    objectName: "idPassword"
                                    Layout.fillWidth: true
                                    text: view.passwordShown ? (view.here.password || "") : "•••• •••• ••••"
                                    color: Theme.textStrong
                                    font.pixelSize: 20
                                    font.weight: Font.DemiBold
                                    elide: Text.ElideRight
                                }
                                IconButton { objectName: "idEye"; iconName: "eye"; tip: view.passwordShown ? I18n.t("Hide the password") : I18n.t("Show the password"); implicitWidth: 36; implicitHeight: 36; onClicked: view.passwordShown = !view.passwordShown }
                                IconButton { objectName: "idNewPassword"; iconName: "refresh"; tip: I18n.t("New password"); implicitWidth: 36; implicitHeight: 36; enabled: view.here.busy !== true; onClicked: view.home.idNewPassword() }
                            }
                        }
                        SecondaryButton {
                            objectName: "idCopyBoth"
                            visible: view.sharing
                            Layout.fillWidth: true
                            implicitHeight: 40
                            text: I18n.t("Copy the ID and the password")
                            onClicked: view.copy(view.invitation(), I18n.t("ID and password copied"))
                        }
                        RowLayout {
                            visible: view.sharing
                            Layout.fillWidth: true
                            spacing: 8
                            Rectangle { implicitWidth: 9; implicitHeight: 9; radius: 5; color: view.here.online === true ? Theme.success : Theme.warning }
                            Text {
                                objectName: "idOnline"
                                Layout.fillWidth: true
                                text: view.copiedText !== "" ? view.copiedText : view.here.online === true ? I18n.t("Ready for connections") : I18n.t("Connecting to Lunadesk…")
                                color: Theme.text
                                font.pixelSize: 13
                                wrapMode: Text.WordWrap
                            }
                        }
                        // Set up for accounts only: the password alone is
                        // not enough, and the person should know.
                        ColumnLayout {
                            objectName: "idAccountsOnly"
                            visible: view.sharing && view.here.guests !== true
                            Layout.fillWidth: true
                            spacing: 0
                            Text { Layout.fillWidth: true; text: I18n.t("Only the Lunadesk accounts you allowed can connect."); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
                            LinkButton { objectName: "idLetAnyone"; enabled: view.here.busy !== true; text: I18n.t("Let in anyone with the password"); onClicked: view.home.idLetAnyone() }
                        }
                        Text {
                            objectName: "idOffText"
                            visible: !view.sharing
                            Layout.fillWidth: true
                            text: view.here.agent === "asking" ? "" : I18n.t("Off. Nobody can connect to this computer by ID. You can still control others.")
                            color: Theme.text
                            font.pixelSize: 14
                            lineHeight: 1.2
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            objectName: "idHereError"
                            visible: text !== ""
                            Layout.fillWidth: true
                            text: I18n.t(String(view.here.error || ""))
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
                    Text { Layout.fillWidth: true; Layout.topMargin: view.narrow ? 0 : 10; text: I18n.t("Control another computer"); color: Theme.textStrong; font.pixelSize: 24; font.weight: Font.Bold; wrapMode: Text.WordWrap }
                    Text { Layout.topMargin: 6; text: I18n.t("ID of the other computer"); color: Theme.text; font.pixelSize: 14 }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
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
                    }
                    RowLayout {
                        objectName: "idNotice"
                        visible: view.errorText !== "" && !passwordDialog.visible
                        Layout.fillWidth: true
                        Text { objectName: "idNoticeText"; Layout.fillWidth: true; text: view.errorText; color: Theme.danger; font.pixelSize: 14; wrapMode: Text.WordWrap; textFormat: Text.PlainText }
                        IconButton { iconName: "close"; tip: I18n.t("Close"); onClicked: { view.localError = ""; view.home.dismiss(); } }
                    }

                    Text { Layout.topMargin: 16; visible: recent.count > 0; text: I18n.t("Recent"); color: Theme.textStrong; font.pixelSize: 15; font.weight: Font.DemiBold }
                    Repeater {
                        id: recent
                        model: view.ids.recent || []
                        delegate: Rectangle {
                            id: row
                            required property var modelData
                            objectName: "idRow-" + modelData.id
                            Layout.fillWidth: true
                            implicitHeight: 58
                            color: "transparent"
                            Rectangle { width: parent.width; height: 1; color: Theme.border }
                            RowLayout {
                                anchors.fill: parent
                                spacing: 12
                                Icon { name: "monitor"; size: 20; color: Theme.textMuted }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 1
                                    Text { Layout.fillWidth: true; text: row.modelData.name || row.modelData.shown; textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
                                    Text { Layout.fillWidth: true; text: [row.modelData.name ? row.modelData.shown : "", view.ago(row.modelData.lastUsed)].filter(function (t) { return t !== ""; }).join(" · "); color: Theme.textMuted; font.pixelSize: 12; elide: Text.ElideRight }
                                }
                                IconButton { objectName: "idMore-" + row.modelData.id; iconName: "more"; tip: I18n.t("More"); implicitWidth: 34; implicitHeight: 34; onClicked: { rowMenu.of = row.modelData; rowMenu.popup(this, 0, height); } }
                                SecondaryButton { objectName: "idAgain-" + row.modelData.id; implicitHeight: 38; text: I18n.t("Connect"); enabled: !view.opening; onClicked: view.start(row.modelData.id) }
                            }
                        }
                    }
                }
            }
        }
    }

    ThemedMenu {
        id: rowMenu
        property var of: ({})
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
