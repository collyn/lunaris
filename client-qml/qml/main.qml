import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import com.lunaris.client 1.0

// The app's window: its home (this computer, the others, the settings), the
// stream of a window opened for one computer, and the tabs.
ApplicationWindow {
    id: window
    width: 1280
    height: 720
    visible: false
    /// The session of this window when it was opened for one computer.
    readonly property alias session: ownSession
    readonly property bool streaming: ownSession.isStreamMode
    /// The bridge the home's own files view works with (a session's panels
    /// find their session's under the same name).
    readonly property var bridge: ownSession.bridge
    /// What is shown: a tab's session, or `session` (the home while it has
    /// no stream).
    readonly property var shown: tabs.currentView || ownSession
    // App window mode: the host's window draws its own frame and title bar.
    flags: ownSession.appWindow ? (Qt.Window | Qt.FramelessWindowHint) : Qt.Window
    title: shown.title
    // The home (sign-in, computers) needs room for its forms; a stream's
    // window is sized by the person or by the host's window.
    minimumWidth: (window.streaming || ownSession.appWindow) ? 0 : 360
    minimumHeight: (window.streaming || ownSession.appWindow) ? 0 : 420
    color: window.streaming ? (ownSession.roundHostWindow ? "transparent" : "#000000") : tabs.currentView ? "#000000" : Theme.bg

    property bool exitRequested: false

    // ---- The app's home: the sign-in, then the account's computers ----
    // Shown whenever no stream is, at the end of this file's views:
    // a menu (NavBar) and its pages: "connect" (IdHome: this computer's ID,
    // another's, and the computers), "sign-in" (SignInView, to a server),
    // "here" (ThisComputer: this computer's agent) and "settings"
    // (AppSettings). `homeBridge` holds their state.
    property bool homeSignedIn: false
    property string homePage: "connect"
    // The first start: nothing beside its question.
    property bool homeWelcome: false
    property bool homeSharing: false
    property bool homeOnline: false
    property int homeViewers: 0
    readonly property string navShape: width >= 860 ? "wide" : width >= 560 ? "icons" : "bottom"
    readonly property bool navShown: homeShown && !homeWelcome
    // The pages that say what went wrong with a link or a stream.
    function showNoticePage() { if (homePage !== "sign-in") homePage = "connect"; }
    function showPage(page) { homePage = page; focusHome(); }
    // The app's own settings (AppSettings.qml); what other versions kept in
    // the same file stays there.
    property var appSettings: ({})
    function useAppSettings(kept) {
        appSettings = kept;
        Theme.mode = kept.look === "light" || kept.look === "dark" ? kept.look : "system";
        I18n.lang = I18n.languageFor(kept.language || "system", Qt.locale().uiLanguages);
        homeBridge.setTabs(kept.openIn === "tab");
        idHome.look = kept.computers === "list" ? "list" : "grid";
        idHome.type = typeof kept.computerType === "string" ? kept.computerType : "";
        idHome.order = ["name", "status", "recent"].indexOf(kept.computerOrder) >= 0 ? kept.computerOrder : "";
    }
    // Set once the window is up without a stream to start at once.
    property bool homeReady: false
    readonly property bool homeShown: !window.streaming && tabs.currentView === null
    // The computers are kept up to date only while they are looked at.
    readonly property bool homeActive: homeReady && homeShown && window.visible && !homeFiles.visible
    onHomeActiveChanged: homeBridge.setActive(homeActive)
    onHomeSignedInChanged: focusHome()
    function readHome() {
        var state = {};
        try { state = JSON.parse(homeBridge.state()) || {}; } catch (e) { state = {}; }
        window.homeSignedIn = state.signedIn === true;
        // Signed in: its computers are with the others.
        if (window.homeSignedIn && window.homePage === "sign-in") window.showPage("connect");
        var here = (state.id || {}).here || {};
        window.homeWelcome = (state.id || {}).welcome === true;
        window.homeSharing = here.agent === "here" && here.enabled === true;
        window.homeOnline = here.online === true;
        window.homeViewers = ((state.machine || {}).people || []).length;
    }
    function focusHome() {
        if (!window.homeShown || homeFiles.visible) return;
        if (window.homePage === "connect") idHome.focusFirst();
        else if (window.homePage === "sign-in") signInView.focusFirst();
        else navBar.forceActiveFocus();
    }
    // Ends the app (a property so that an off screen test can see it asked
    // for without ending the test run).
    property var quitApp: function() { Qt.quit(); }
    /// The stream of this window is over. Opened for that one computer, the
    /// window goes with it; otherwise the home is shown again.
    function streamEnded(message) {
        if (!homeBridge.staysOpen()) {
            // A computer's own window: the home says why it closed.
            homeBridge.sessionEnded(message);
            window.exitRequested = true;
            window.quitApp();
            return;
        }
        ownSession.rest();
        if (window.visibility === Window.FullScreen) window.visibility = Window.Windowed;
        homeBridge.showError(message);
        if (message) window.showNoticePage();
        window.homeReady = true;
        window.focusHome();
    }
    // The app's home (home_bridge.rs): the sign-in to a server and the
    // account's computers. It says `changed()` from `poll()`.
    HomeBridge {
        id: homeBridge
        objectName: "home"
        onChanged: window.readHome()
    }
    Timer {
        interval: 100
        running: true
        repeat: true
        onTriggered: { homeBridge.poll(); tabs.take(homeBridge.takeTabs()); }
    }

    SessionView {
        id: ownSession
        objectName: "ownSession"
        anchors.fill: parent
        focus: true
        win: window
        front: tabs.currentView === null
        onEnded: (message) => window.streamEnded(message)
        onLinkArrived: (url) => window.linkArrived(url)
        onLinkFailed: (message) => window.linkCouldNot(message)
    }
    function beginStream() {
        ownSession.begin();
        // A session's window is called by its computer: several can be open.
        const name = homeBridge.sessionName();
        if (name !== "" && !ownSession.appWindow) ownSession.title = name;
    }
    function linkArrived(url) {
        console.log("Deep link activation received. URL: " + url)
        window.show();
        window.raise();
        window.requestActivate();

        // The tray's "Manage…" asks for a page.
        var page = homeBridge.takePage();
        if (page !== "") { tabs.home(); window.showPage(page); }

        // A link to a server the user is not signed in to asks first.
        if (linkDialog.openIfPending()) return;

        if (url !== "") {
            homeBridge.dismiss();
            // The files of a computer opened from the home give way.
            if (homeFiles.visible) homeFiles.close();
            window.beginStream();
        }
    }
    // A link's one-time ticket was refused (or the server not reached).
    function linkCouldNot(message) {
        console.log("Link could not be used: " + message);
        // Of the session in another window: the computer's name first.
        const parts = message.split("\u001f");
        if (parts.length > 1) message = parts[0] + ": " + I18n.t(parts[1]);
        window.show();
        window.raise();
        if (window.streaming) ownSession.showToast(I18n.t(message));
        else { homeBridge.showError(message); tabs.home(); window.showNoticePage(); }
    }

    // The computers opened as tabs of this window (Settings).
    SessionTabs {
        id: tabs
        objectName: "tabs"
        anchors.fill: parent
        z: 1
        win: window
        full: window.visibility === Window.FullScreen
        onHomeShown: {
            if (window.visibility === Window.FullScreen) window.visibility = Window.Windowed;
            window.focusHome();
        }
        // Asked for from a list: the window may be behind others.
        onAsked: { window.show(); window.raise(); window.requestActivate(); }
        onTabEnded: (session, message) => homeBridge.tabEnded(session, message)
    }

    // Without a stream: the app's home, its menu beside (or under) the page
    // chosen. What went wrong with a link or a stream is said on the page
    // (HomeBridge.showError).
    NavBar {
        id: navBar
        objectName: "navBar"
        visible: window.navShown
        shape: window.navShape
        home: homeBridge
        x: 0
        y: low ? parent.height - height : tabs.stripHeight
        width: low ? parent.width : implicitWidth
        height: low ? implicitHeight : parent.height - tabs.stripHeight
        page: window.homePage === "sign-in" ? "connect" : window.homePage
        sharing: window.homeSharing
        online: window.homeOnline
        viewers: window.homeViewers
        onPicked: (page) => window.showPage(page)
    }
    Item {
        id: homePages
        visible: window.homeShown
        x: window.navShown && !navBar.low ? navBar.width : 0
        y: tabs.stripHeight
        width: parent.width - x
        height: parent.height - y - (window.navShown && navBar.low ? navBar.height : 0)
        IdHome {
            id: idHome
            objectName: "idHome"
            anchors.fill: parent
            visible: window.homeShown && (window.homePage === "connect" || window.homeWelcome)
            home: homeBridge
            panelBeside: navBar.visible && navBar.panelHere
            onServerRequested: window.showPage("sign-in")
            onLooked: {
                var kept = Object.assign({}, window.appSettings, { computers: look, computerType: type, computerOrder: order });
                window.appSettings = kept;
                ownSession.bridge.saveStore("app_settings", JSON.stringify(kept));
            }
            onSettingsRequested: window.showPage("here")
            // The bridge made that computer the one whose files are opened.
            onFilesOpened: homeFiles.openCurrent()
        }
        SignInView {
            id: signInView
            objectName: "signInView"
            anchors.fill: parent
            visible: window.homeShown && !window.homeWelcome && window.homePage === "sign-in"
            home: homeBridge
            onBackRequested: window.showPage("connect")
        }
        ThisComputer {
            id: thisComputer
            objectName: "thisComputer"
            anchors.fill: parent
            visible: window.homeShown && !window.homeWelcome && window.homePage === "here"
            home: homeBridge
        }
        AppSettings {
            objectName: "appSettings"
            anchors.fill: parent
            visible: window.homeShown && !window.homeWelcome && window.homePage === "settings"
            kept: window.appSettings
            onChangedTo: (kept) => { window.useAppSettings(kept); ownSession.bridge.saveStore("app_settings", JSON.stringify(kept)); }
        }
    }
    // The files of a computer opened from its card, without a stream (the
    // stream's own file manager lives in the stream view, hidden here).
    // Closing it shows the computers again.
    Item {
        anchors.fill: parent
        z: 960
        visible: window.homeShown
        FileManager {
            id: homeFiles
            objectName: "homeFiles"
            anchors.fill: parent
            anchors.topMargin: tabs.stripHeight
            z: 960
            onVisibleChanged: if (!visible) window.focusHome()
        }
    }

    // Closing the window ends what its tabs show: asked first.
    onClosing: (close) => {
        if (window.exitRequested || tabs.count === 0) return;
        close.accepted = false;
        closeTabsDialog.open();
    }
    DialogFrame {
        id: closeTabsDialog
        objectName: "closeTabsDialog"
        width: 400
        onOpened: closeTabsNo.forceActiveFocus()
        contentItem: ColumnLayout {
            spacing: 12
            Text { Layout.fillWidth: true; text: I18n.t("Close Lunaris?"); color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
            Text { Layout.fillWidth: true; text: I18n.t("The computers open in its tabs are disconnected."); color: Theme.text; font.pixelSize: 13; wrapMode: Text.WordWrap }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }
                SecondaryButton { id: closeTabsNo; text: I18n.t("Cancel"); focus: true; onClicked: closeTabsDialog.close() }
                SecondaryButton { objectName: "closeTabsYes"; text: I18n.t("Close"); danger: true; onClicked: { window.exitRequested = true; window.quitApp(); } }
            }
        }
    }

    // Chosen in a session's window meanwhile: the home window shows it.
    onActiveChanged: if (active && homeReady && !streaming) ViewPrefs.fromJson(ownSession.bridge.loadStore("view_prefs"))

    // This device's settings (ViewPrefs) are saved when they change; each
    // session applies them itself (SessionView).
    Connections {
        target: ViewPrefs
        function save() {
            if (!ViewPrefs.reading)
                ownSession.bridge.saveStore("view_prefs", ViewPrefs.mergedOver(ownSession.bridge.loadStore("view_prefs")));
        }
        function onDisplayModeChanged() { save(); }
        function onAudioEnabledChanged() { save(); }
        function onVolumeChanged() { save(); }
        function onRecordMicrophoneChanged() { save(); }
        function onHostMuteChanged() { save(); }
        function onHostPrivacyChanged() { save(); }
        function onClipboardSyncChanged() { save(); }
        function onFileTransferChanged() { save(); }
        function onGamepadChanged() { save(); }
        function onMouseSpeedChanged() { save(); }
        function onSystemKeysChanged() { save(); }
        function onVsyncChanged() { save(); }
        function onShowStatsChanged() { save(); }
        function onAdvancedStreamChanged() { save(); }
        function onBarStyleChanged() { save(); }
        function onBarPlaceChanged() { save(); }
        function onBarSpotXChanged() { save(); }
        function onBarSpotYChanged() { save(); }
        function onBarPinnedChanged() { save(); }
        function onAppWindowStatsChanged() { save(); }
        function onGameMouseHostsChanged() { save(); }
    }

    Component.onCompleted: {
        ViewPrefs.fromJson(ownSession.bridge.loadStore("view_prefs"));
        var kept = {};
        try { kept = JSON.parse(ownSession.bridge.loadStore("app_settings")) || {}; } catch (e) { kept = {}; }
        window.useAppSettings(kept);
        ownSession.applyPrefs();

        // Center window procedurally on startup to avoid permanent bindings
        window.x = (Screen.width - window.width) / 2;
        window.y = (Screen.height - window.height) / 2;

        window.visible = true;

        if (ownSession.bridge.hasConnectionArgs()) {
            window.beginStream();
        } else {
            window.readHome();
            window.homeReady = true;
            var page = homeBridge.takePage();
            if (page !== "") window.homePage = page;
            window.focusHome();
            linkDialog.openIfPending();
        }
    }


    // A lunaris:// link to a server that is not trusted: nothing connects
    // until the user says so.
    DialogFrame {
        id: linkDialog
        objectName: "linkDialog"
        property string server: ""
        property string computer: ""
        // http/ws: the session's sign-in and picture travel unencrypted.
        property bool encrypted: true
        // A trusted server's link for another account than the one trusted.
        property string account: ""
        property string knownAccount: ""
        readonly property bool otherAccount: account !== "" && knownAccount !== ""
        property bool answered: false
        width: 460
        function openIfPending() {
            trustBox.checked = false;
            var raw = ownSession.bridge.pendingLinkInfo();
            if (raw === "") return false;
            var info = {};
            try { info = JSON.parse(raw); } catch (e) { ownSession.bridge.answerPendingLink(false); return false; }
            server = info.server || "";
            computer = info.computer || "";
            // Older bridges do not say: shown as encrypted, as before.
            encrypted = info.encrypted !== false;
            account = info.account || "";
            knownAccount = info.knownAccount || "";
            answered = false;
            open();
            return true;
        }
        function answer(accept) {
            if (answered) return;
            answered = true;
            // Yes: the stream starts with deeplinkReceived once the app has
            // traded the link's one-time ticket with the server.
            ownSession.bridge.answerPendingLink(accept, accept && trustBox.checked);
            close();
        }
        onOpened: linkCancelButton.forceActiveFocus()
        onClosed: answer(false)
        contentItem: ColumnLayout {
            spacing: 12
            Text {
                Layout.fillWidth: true
                text: linkDialog.otherAccount ? I18n.t("Connect with another account?") : I18n.t("Connect to another server?")
                color: Theme.textStrong
                font.pixelSize: 16
                font.weight: Font.DemiBold
                wrapMode: Text.WordWrap
            }
            Text {
                Layout.fillWidth: true
                textFormat: Text.PlainText
                text: linkDialog.otherAccount
                    ? I18n.t("A link wants to connect this app to %1 as the account %2, but you trust this server for the account %3. Only continue if you opened this link yourself.").arg(linkDialog.server).arg(linkDialog.account).arg(linkDialog.knownAccount)
                    : I18n.t("A link wants to connect this app to %1. Only continue if you opened this link yourself.").arg(linkDialog.server)
                color: Theme.text
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
            Text {
                objectName: "linkNotEncrypted"
                Layout.fillWidth: true
                visible: !linkDialog.encrypted
                text: I18n.t("Not encrypted: this server is reached over http, so others on the network can see and change the session.")
                color: Theme.danger
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
            Text {
                Layout.fillWidth: true
                textFormat: Text.PlainText
                text: I18n.t("Computer: %1").arg(linkDialog.computer)
                color: Theme.textMuted
                font.pixelSize: 12
                elide: Text.ElideRight
            }
            CheckRow {
                id: trustBox
                objectName: "linkTrustBox"
                Layout.fillWidth: true
                text: linkDialog.otherAccount ? I18n.t("Always trust this server for the account %1").arg(linkDialog.account) : I18n.t("Always trust this server")
            }
            Text {
                Layout.fillWidth: true
                text: trustBox.checked
                    ? I18n.t("Links to this server will connect without asking, with clipboard and file transfer.")
                    : I18n.t("Clipboard and file transfer stay off in this session.")
                color: Theme.textMuted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
            Text {
                objectName: "linkTrustNotEncrypted"
                Layout.fillWidth: true
                visible: trustBox.checked && !linkDialog.encrypted
                text: I18n.t("This server is not encrypted: someone on the network could pose as it, and its links would then connect without asking, with clipboard and file transfer.")
                color: Theme.danger
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }
                SecondaryButton {
                    id: linkCancelButton
                    text: I18n.t("Cancel")
                    focus: true
                    onClicked: linkDialog.answer(false)
                }
                SecondaryButton { text: I18n.t("Connect"); danger: true; onClicked: linkDialog.answer(true) }
            }
        }
    }
}
