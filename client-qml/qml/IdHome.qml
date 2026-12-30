import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// The app's first screen: this computer's ID and password for someone who
// helps here (HerePanel.qml), and the box that reaches another computer by its ID. No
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
    readonly property bool welcome: ids.welcome === true
    readonly property bool opening: String(st.connecting || "") !== ""
    // What went wrong with a stream or a link, else what was wrong with
    // what was typed here.
    property string localError: ""
    readonly property string errorText: localError !== "" ? I18n.t(localError) : I18n.tError(String(st.error || ""))
    property alias passwordShown: herePanel.passwordShown
    property alias passwordHides: herePanel.passwordHides
    function invitation() { return herePanel.invitation(); }
    /// This computer's ID and password are in the menu beside this page.
    property bool panelBeside: false
    readonly property bool narrow: width < 760 || height < 460

    /// How the computers are listed (HomeView.qml), kept by the window.
    property alias look: computers.look
    property alias type: computers.type
    property alias order: computers.order
    signal looked()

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
    property var openLink: function (link) { return Qt.openUrlExternally(link); }
    /// Opens a page and says so: a browser that is open already may take it
    /// as a tab behind this window or on another screen.
    function browse(link) {
        linkSaid.link = link;
        linkSaid.failed = openLink(link) === false;
        linkGone.restart();
    }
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

    // The ID typed: its password is asked for, unless it is remembered. A
    // computer of the server signed in to is opened there, without one;
    // `byId`: by its ID all the same.
    function start(id, byId) {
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
        var served = byId === true ? "" : computers.servedAs(digits);
        if (served !== "") { home.connectTo(served); return; }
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

    // ---- The screen ----
    // This computer beside the box for another one, and under both the list
    // of computers, as wide as the page; all of it one page that scrolls in
    // a narrow or low window (else only the list does).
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
                /// The menu has this computer: the box for another one is a line.
                readonly property bool slim: view.panelBeside && !view.narrow
                x: view.narrow ? 16 : 28
                y: slim ? 16 : 24
                width: scroller.width - 2 * x
                height: view.narrow ? implicitHeight : scroller.height - y
                columns: view.narrow ? 1 : 2
                columnSpacing: 40
                rowSpacing: slim ? 10 : 24

                // This computer, unless the menu beside this page has it.
                Item {
                    objectName: "idPanel"
                    visible: !view.panelBeside
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: view.narrow
                    Layout.preferredWidth: view.narrow ? -1 : Math.min(460, Math.round(page.width * 0.47))
                    // The other computer comes first in a narrow window.
                    Layout.row: view.narrow ? 1 : 0
                    Layout.column: 0
                    implicitHeight: herePanel.implicitHeight + (view.narrow ? 24 : 0)

                    Rectangle { visible: view.narrow; width: parent.width; height: 1; color: Theme.border }
                    Rectangle { visible: !view.narrow; x: parent.width + page.columnSpacing / 2; width: 1; height: parent.height; color: Theme.border }
                    HerePanel {
                        id: herePanel
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                        home: view.home
                        roomy: view.narrow
                        onSettingsRequested: view.settingsRequested()
                    }
                }

                // Another computer.
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    Layout.row: 0
                    Layout.column: view.narrow || view.panelBeside ? 0 : 1
                    Layout.columnSpan: view.panelBeside && !view.narrow ? 2 : 1
                    spacing: 8
                    Text { visible: !page.slim; Layout.fillWidth: true; text: I18n.t("Quick connect"); color: Theme.textStrong; font.pixelSize: 24; font.weight: Font.Bold; wrapMode: Text.WordWrap }
                    Text { visible: !page.slim; Layout.topMargin: 6; text: I18n.t("ID of the other computer"); color: Theme.text; font.pixelSize: 14 }
                    GridLayout {
                        id: idRow
                        Layout.fillWidth: true
                        Layout.maximumWidth: page.slim ? 760 : Number.POSITIVE_INFINITY
                        readonly property int tall: page.slim ? 38 : 46
                        // The field has a line of its own where it is short.
                        readonly property bool tight: width < 380
                        function openWeb() { var d = view.digitsOf(idField.text); view.browse(view.webLink(/^\d{12}$/.test(d) ? d : "")); }
                        columns: page.slim ? 4 : tight ? 2 : 3
                        columnSpacing: 10
                        rowSpacing: 8
                        Text { objectName: "idTitle"; visible: page.slim; Layout.rightMargin: 6; text: I18n.t("Quick connect"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold }
                        InputField {
                            id: idField
                            objectName: "idField"
                            Layout.columnSpan: idRow.tight && !page.slim ? 2 : 1
                            implicitHeight: idRow.tall
                            fontSize: page.slim ? 16 : 19
                            placeholder: page.slim ? I18n.t("ID of the other computer") : "123 456 789 012"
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
                        PrimaryButton { objectName: "idConnect"; Layout.fillWidth: idRow.tight && !page.slim; implicitHeight: idRow.tall; leftPadding: 24; rightPadding: 24; text: view.opening ? I18n.t("Connecting…") : I18n.t("Connect"); enabled: !view.opening; onClicked: view.start(idField.text) }
                        IconButton {
                            objectName: "idWeb"
                            implicitWidth: idRow.tall; implicitHeight: idRow.tall; iconSize: page.slim ? 18 : 20
                            iconName: "globe"; tip: I18n.t("Open in the browser")
                            onClicked: idRow.openWeb()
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
                    Layout.column: 0
                    Layout.columnSpan: view.narrow ? 1 : 2
                    Layout.fillWidth: true
                    Layout.fillHeight: !view.narrow
                    Layout.minimumHeight: 0
                    Layout.topMargin: page.slim ? 0 : 8
                    margin: 0
                    flat: view.narrow
                    quiet: true
                    home: view.home
                    openLink: function (link) { if (link !== "") view.browse(link); }
                    onFilesOpened: (id) => view.filesOpened(id)
                    onSignInAsked: view.serverRequested()
                    onLooked: view.looked()
                    onIdAsked: (id) => view.start(id, false)
                    onIdWanted: (id) => view.start(id, true)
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
        id: rowMenu
        property var of: ({})
        MenuItem { objectName: "idRowWeb"; text: I18n.t("Open in the browser"); onTriggered: view.browse(view.webLink(rowMenu.of.id)) }
        MenuItem { objectName: "idRowStream"; text: I18n.t("Stream settings…"); onTriggered: computers.streamSettings(rowMenu.of.id, view.nameOf(rowMenu.of.id)) }
        MenuItem { objectName: "idRename"; text: I18n.t("Name…"); onTriggered: { renameField.text = rowMenu.of.name || ""; renameDialog.of = rowMenu.of.id; renameDialog.open(); renameField.input.forceActiveFocus(); } }
        MenuItem { objectName: "idForget"; text: I18n.t("Remove from the list"); onTriggered: { forgetDialog.of = rowMenu.of.id; forgetDialog.open(); } }
    }

    DialogFrame {
        id: forgetDialog
        objectName: "idForgetDialog"
        property string of: ""
        width: Math.min(420, view.width - 32)
        onOpened: forgetNo.forceActiveFocus()
        contentItem: ColumnLayout {
            spacing: 14
            Text { Layout.fillWidth: true; text: I18n.t("Remove %1 from the list?").arg(view.nameOf(forgetDialog.of)); textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
            Text { Layout.fillWidth: true; text: I18n.t("Its name and the password kept here go too. You can connect again with its ID and password."); color: Theme.text; font.pixelSize: 14; wrapMode: Text.WordWrap }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { id: forgetNo; text: I18n.t("Cancel"); onClicked: forgetDialog.close() }
                PrimaryButton { objectName: "idForgetYes"; text: I18n.t("Remove"); onClicked: { view.home.idForget(forgetDialog.of); forgetDialog.close(); } }
            }
        }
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

    Rectangle {
        id: linkSaid
        objectName: "linkSaid"
        property string link: ""
        property bool failed: false
        visible: link !== ""
        z: 10
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 20 }
        width: Math.min(view.width - 32, saidRow.implicitWidth + 28)
        height: saidRow.implicitHeight + 16
        radius: Theme.radius
        color: Theme.surface3
        border.width: 1; border.color: Theme.borderStrong
        Timer { id: linkGone; interval: 12000; onTriggered: linkSaid.link = "" }
        RowLayout {
            id: saidRow
            anchors { fill: parent; leftMargin: 14; rightMargin: 8 }
            spacing: 10
            Text {
                objectName: "linkSaidText"
                Layout.fillWidth: true
                text: linkSaid.failed ? I18n.t("The browser could not be opened. Copy the link and open it yourself.")
                                      : I18n.t("Opened in your browser. It may be behind this window or on another screen.")
                color: Theme.textStrong; font.pixelSize: 13; wrapMode: Text.WordWrap
            }
            SecondaryButton { objectName: "linkSaidCopy"; implicitHeight: 32; text: I18n.t("Copy link"); onClicked: { clip.text = linkSaid.link; clip.selectAll(); clip.copy(); clip.text = ""; linkSaid.link = ""; } }
            IconButton { iconName: "close"; tip: I18n.t("Close"); onClicked: linkSaid.link = "" }
        }
    }
}
