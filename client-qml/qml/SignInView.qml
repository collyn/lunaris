import QtQuick
import QtQuick.Layouts

// The home window's sign-in screen: the server's address, then a user name
// and password (with the two-factor code when the account asks for one), or
// a code approved in this computer's browser (opened at the page that asks,
// with nothing to type when the browser is signed in) or on another device
// that is signed in. Same steps and
// wording as the web's sign-in page (web/src/App.tsx, DeviceLogin.tsx).
// A server with a certificate of its own (self-signed) is asked about first:
// its fingerprint is shown, and nothing is sent before the person agrees.
// So is a server found over plain HTTP only at an address typed without
// "http://": the password goes only after a yes to "not encrypted".
// All of it is driven by the state of `home` (HomeBridge): this view keeps
// only what is being typed.
Item {
    id: view

    // The HomeBridge object.
    property var home: null
    // Its state, read again on every `changed()`.
    property var st: ({})
    readonly property var signIn: st.signIn || ({})
    readonly property string step: signIn.step || "idle"
    readonly property bool busy: st.busy === true
    // The server's own message for this sign-in first, then the general one.
    readonly property string serverError: String(signIn.error || st.error || "")
    // Something missing in what was typed (never sent to the server).
    property string localError: ""
    readonly property string errorText: localError !== "" ? I18n.t(localError) : I18n.tError(serverError)

    // The server field follows the state until the user types in it.
    property bool serverEdited: false
    // Seconds left for the code shown, counted down here between two states.
    property int secondsLeft: 0
    property string countedCode: ""
    property int countedFrom: -1
    readonly property bool codeExpired: step === "device" && String(signIn.code || "") !== "" && secondsLeft <= 0

    readonly property bool compact: height < 600
    // The code is to be approved in this computer's browser: its page is
    // opened once for each code (openedLink), and again by the button.
    property bool browserWanted: false
    property string openedLink: ""
    property var openLink: function (link) { if (/^https?:\/\//.test(link)) Qt.openUrlExternally(link); }
    // A server that gives no link leaves the code for another device.
    readonly property bool inBrowser: browserWanted && (String(signIn.code || "") === "" || String(signIn.link || "") !== "")
    // A question that comes before anything is sent to the server.
    readonly property bool question: step === "certificate" || step === "unencrypted"

    function reload() {
        var next = {};
        try { next = JSON.parse(home ? home.state() : "{}") || {}; } catch (e) { next = {}; }
        st = next;
        localError = "";
        if (!serverEdited && serverField.text !== String(next.server || "")) {
            serverField.text = String(next.server || "");
            serverEdited = false;
        }
        var s = next.signIn || {};
        if (s.step === "device") {
            var from = Math.max(0, Math.floor(Number(s.expiresIn) || 0));
            // A new code, or the bridge's own count: start from it again.
            if (String(s.code || "") !== countedCode || from !== countedFrom) {
                countedCode = String(s.code || "");
                countedFrom = from;
                secondsLeft = from;
            }
        } else {
            countedCode = "";
            countedFrom = -1;
            secondsLeft = 0;
        }
        if (s.step !== "mfa") mfaField.text = "";
        var link = s.step === "device" ? String(s.link || "") : "";
        if (browserWanted && link !== "" && link !== openedLink) {
            openedLink = link;
            openLink(link);
        }
    }

    /// The certificate's SHA-256 as people compare it: upper case, in groups
    /// of four, four groups to a line.
    function fingerprintText(hex) {
        var clean = String(hex || "").replace(/[^0-9a-fA-F]/g, "").toUpperCase();
        var lines = [];
        for (var i = 0; i < clean.length; i += 16) {
            var groups = [];
            for (var k = i; k < Math.min(i + 16, clean.length); k += 4) groups.push(clean.substr(k, 4));
            lines.push(groups.join(" "));
        }
        return lines.join("\n");
    }

    function trustCertificate() {
        if (busy || !home) return;
        home.trustCertificate();
    }

    function acceptUnencrypted() {
        if (busy || !home) return;
        home.acceptUnencrypted();
    }

    function countdown(secs) {
        var s = Math.max(0, Math.floor(secs));
        var rest = s % 60;
        return Math.floor(s / 60) + ":" + (rest < 10 ? "0" : "") + rest;
    }

    // The address typed, given to the bridge before a sign-in starts.
    function useServer() {
        var address = serverField.text.trim();
        if (address === "") {
            localError = "Enter the server's address.";
            serverField.input.forceActiveFocus();
            return false;
        }
        home.setServer(address);
        return true;
    }

    function submitPassword() {
        if (busy || !home) return;
        var username = userField.text.trim();
        var password = passwordField.text;
        if (serverField.text.trim() !== "" && (username === "" || password === "")) {
            localError = "Enter your user name and password.";
            (username === "" ? userField : passwordField).input.forceActiveFocus();
            return;
        }
        if (!useServer()) return;
        // The password leaves this view with the call.
        passwordField.text = "";
        home.signInPassword(username, password);
    }

    function submitMfa() {
        if (busy || !home) return;
        var code = mfaField.text.trim();
        if (code === "") {
            localError = "Enter the code.";
            mfaField.input.forceActiveFocus();
            return;
        }
        mfaField.text = "";
        home.signInMfa(code);
    }

    /// A code to approve: in this computer's browser, or on another device.
    function startDevice(browser) {
        if (busy || !home) return;
        if (!useServer()) return;
        browserWanted = browser === true;
        passwordField.text = "";
        home.signInDevice();
    }

    function cancel() {
        if (!home) return;
        passwordField.text = "";
        mfaField.text = "";
        browserWanted = false;
        home.cancelSignIn();
    }

    // Back to the computers and the IDs, which need no server (IdHome.qml).
    signal backRequested()

    // Puts the cursor where typing goes on (the app calls it when it shows
    // this view).
    function focusFirst() {
        if (step === "mfa") mfaField.input.forceActiveFocus();
        else if (step === "device") cancelDeviceButton.forceActiveFocus();
        // Enter must not agree to a certificate by itself.
        else if (step === "certificate") cancelCertificateButton.forceActiveFocus();
        // Nor to a connection that is not encrypted.
        else if (step === "unencrypted") cancelUnencryptedButton.forceActiveFocus();
        else if (serverField.text.trim() === "") serverField.input.forceActiveFocus();
        else if (userField.text === "") userField.input.forceActiveFocus();
        else passwordField.input.forceActiveFocus();
    }

    onHomeChanged: reload()
    Component.onCompleted: reload()
    onStepChanged: {
        if (step === "mfa") mfaField.input.forceActiveFocus();
        else if (step === "certificate") cancelCertificateButton.forceActiveFocus();
        else if (step === "unencrypted") cancelUnencryptedButton.forceActiveFocus();
    }
    // Nothing typed stays behind a hidden view.
    onVisibleChanged: if (!visible) { passwordField.text = ""; mfaField.text = ""; }

    Connections {
        target: view.home
        ignoreUnknownSignals: true
        function onChanged() { view.reload(); }
    }

    Timer {
        interval: 1000
        repeat: true
        running: view.visible && view.step === "device" && view.secondsLeft > 0
        onTriggered: view.secondsLeft = Math.max(0, view.secondsLeft - 1)
    }

    Rectangle { anchors.fill: parent; color: Theme.bg }

    Flickable {
        id: scroller
        objectName: "signInScroll"
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: Math.max(height, card.height + 32)
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height

        Rectangle {
            id: card
            objectName: "signInCard"
            width: Math.min(scroller.width - 32, 400)
            height: column.implicitHeight + 2 * pad
            readonly property int pad: view.width < 420 ? 18 : 24
            x: Math.round((scroller.width - width) / 2)
            y: Math.max(16, Math.round((scroller.contentHeight - height) / 2))
            radius: Theme.radiusLg
            color: Theme.surface
            border.color: Theme.borderStrong

            ColumnLayout {
                id: column
                x: card.pad
                y: card.pad
                width: card.width - 2 * card.pad
                spacing: 10

                // Heading.
                BrandMark {
                    size: 34
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredWidth: width
                    Layout.preferredHeight: size
                    visible: !view.compact && view.step !== "device" && !view.question
                }
                Text {
                    objectName: "signInTitle"
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    text: view.step === "mfa" ? I18n.t("Two-factor sign-in")
                        : view.step === "device" ? (view.inBrowser ? I18n.t("Sign in with the browser") : I18n.t("Sign in with a code"))
                        : view.step === "certificate" ? I18n.t("Is this your server?")
                        : view.step === "unencrypted" ? I18n.t("This connection is not encrypted")
                        : I18n.t("Sign in to Lunaris")
                    color: Theme.textStrong
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                    wrapMode: Text.WordWrap
                }
                // During a step: the server it is with.
                Text {
                    objectName: "signInServerLine"
                    Layout.fillWidth: true
                    Layout.topMargin: -6
                    visible: view.step === "mfa" || view.step === "device" || view.question
                    horizontalAlignment: Text.AlignHCenter
                    textFormat: Text.PlainText
                    text: String(view.st.server || serverField.text)
                    color: Theme.textMuted
                    font.pixelSize: 12
                    elide: Text.ElideMiddle
                }

                Text {
                    objectName: "signInError"
                    Layout.fillWidth: true
                    visible: text !== ""
                    textFormat: Text.PlainText
                    text: view.errorText
                    color: Theme.danger
                    font.pixelSize: 13
                    wrapMode: Text.Wrap
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: text
                }

                // Server, user name and password.
                ColumnLayout {
                    id: passwordForm
                    objectName: "signInPasswordForm"
                    Layout.fillWidth: true
                    visible: view.step !== "mfa" && view.step !== "device" && !view.question
                    spacing: 10

                    Text {
                        Layout.fillWidth: true
                        Layout.topMargin: 2
                        text: I18n.t("Server")
                        color: Theme.textMuted
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }
                    InputField {
                        id: serverField
                        objectName: "signInServer"
                        Layout.topMargin: -4
                        placeholder: "192.168.1.10:8090"
                        input.inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                        input.onTextEdited: { view.serverEdited = true; view.localError = ""; }
                        onAccepted: userField.input.forceActiveFocus()
                        Accessible.name: I18n.t("Server")
                    }
                    Text {
                        objectName: "signInServerHint"
                        Layout.fillWidth: true
                        Layout.topMargin: -4
                        text: I18n.t("The address of your Lunaris web page, for example 192.168.1.10:8090.")
                        color: Theme.textSubtle
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                    InputField {
                        id: userField
                        objectName: "signInUser"
                        Layout.topMargin: 4
                        placeholder: I18n.t("Username")
                        input.inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                        input.onTextEdited: view.localError = ""
                        onAccepted: passwordField.input.forceActiveFocus()
                    }
                    InputField {
                        id: passwordField
                        objectName: "signInPassword"
                        placeholder: I18n.t("Password")
                        password: true
                        input.onTextEdited: view.localError = ""
                        onAccepted: view.submitPassword()
                    }
                    PrimaryButton {
                        objectName: "signInSubmit"
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        text: I18n.t("Sign in")
                        enabled: !view.busy
                        onClicked: view.submitPassword()
                    }
                    // Without the password: in the browser, which may be
                    // signed in already, or with another device.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        SecondaryButton {
                            objectName: "signInWithBrowser"
                            Layout.fillWidth: true
                            text: I18n.t("Use the browser")
                            enabled: !view.busy
                            Accessible.name: I18n.t("Sign in with the browser")
                            onClicked: view.startDevice(true)
                        }
                        SecondaryButton {
                            objectName: "signInWithCode"
                            Layout.fillWidth: true
                            text: I18n.t("Use a code")
                            enabled: !view.busy
                            Accessible.name: I18n.t("Sign in with a code")
                            onClicked: view.startDevice(false)
                        }
                    }
                }

                // The account asks for a second step.
                ColumnLayout {
                    id: mfaForm
                    objectName: "signInMfaForm"
                    Layout.fillWidth: true
                    visible: view.step === "mfa"
                    spacing: 10

                    Text {
                        Layout.fillWidth: true
                        text: I18n.t("Enter the 6-digit code from your authenticator app, or one of your recovery codes.")
                        color: Theme.text
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                    InputField {
                        id: mfaField
                        objectName: "signInMfaCode"
                        placeholder: "123456"
                        fontSize: 16
                        input.inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
                        input.maximumLength: 64
                        input.onTextEdited: view.localError = ""
                        onAccepted: view.submitMfa()
                        Accessible.name: I18n.t("Code from the app")
                    }
                    PrimaryButton {
                        objectName: "signInMfaSubmit"
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        text: I18n.t("Verify")
                        enabled: !view.busy
                        onClicked: view.submitMfa()
                    }
                    SecondaryButton {
                        objectName: "signInMfaBack"
                        Layout.fillWidth: true
                        text: I18n.t("Back")
                        onClicked: view.cancel()
                    }
                }

                // A code to approve on a device that is signed in.
                ColumnLayout {
                    id: deviceForm
                    objectName: "signInDeviceForm"
                    Layout.fillWidth: true
                    visible: view.step === "device"
                    spacing: 8

                    // White behind the picture so a camera reads it in the
                    // dark theme too.
                    Rectangle {
                        objectName: "signInQrFrame"
                        Layout.alignment: Qt.AlignHCenter
                        readonly property int side: view.compact ? 132 : 188
                        Layout.preferredWidth: side
                        Layout.preferredHeight: side
                        visible: String(view.signIn.qr || "") !== "" && !view.codeExpired && !view.inBrowser
                        radius: Theme.radiusSm
                        color: "#ffffff"
                        Image {
                            objectName: "signInQr"
                            anchors.fill: parent
                            anchors.margins: 6
                            source: String(view.signIn.qr || "").indexOf("data:image/") === 0 ? view.signIn.qr : ""
                            fillMode: Image.PreserveAspectFit
                            smooth: false
                            Accessible.role: Accessible.Graphic
                            Accessible.name: I18n.t("QR code to sign in")
                        }
                    }
                    Text {
                        objectName: "signInCode"
                        Layout.fillWidth: true
                        visible: text !== "" && !view.codeExpired
                        horizontalAlignment: Text.AlignHCenter
                        textFormat: Text.PlainText
                        text: String(view.signIn.code || "")
                        color: Theme.textStrong
                        font.pixelSize: view.compact ? 26 : 30
                        font.weight: Font.Bold
                        font.letterSpacing: 3
                        font.family: "monospace"
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: 16
                        Accessible.name: I18n.t("Sign-in code") + ": " + text
                    }
                    Text {
                        objectName: "signInDeviceHelp"
                        Layout.fillWidth: true
                        visible: !view.codeExpired
                        horizontalAlignment: Text.AlignHCenter
                        text: view.inBrowser ? I18n.t("Your browser opens the server's page. Check that it shows this code, then choose Approve there.")
                            : I18n.t("Open Lunaris on a device where you are signed in, choose \"Sign in another device\" and approve this code, or scan the QR code with it.")
                        color: Theme.text
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                    TextEdit {
                        objectName: "signInLink"
                        Layout.fillWidth: true
                        visible: text !== "" && !view.codeExpired
                        horizontalAlignment: TextEdit.AlignHCenter
                        textFormat: TextEdit.PlainText
                        text: String(view.signIn.link || "")
                        readOnly: true
                        selectByMouse: true
                        color: Theme.accentFg
                        selectionColor: Theme.accentA(0.4)
                        selectedTextColor: Theme.textStrong
                        font.pixelSize: 12
                        wrapMode: TextEdit.WrapAnywhere
                        Accessible.name: I18n.t("Link to approve this code")
                    }
                    Text {
                        objectName: "signInCountdown"
                        Layout.fillWidth: true
                        visible: String(view.signIn.code || "") !== ""
                        horizontalAlignment: Text.AlignHCenter
                        text: view.codeExpired ? I18n.t("The code has expired.")
                            : I18n.t("Waiting for an approval… (%1)").arg(view.countdown(view.secondsLeft))
                        color: view.codeExpired ? Theme.text : Theme.textMuted
                        font.pixelSize: view.codeExpired ? 13 : 12
                        wrapMode: Text.WordWrap
                    }
                    SecondaryButton {
                        objectName: "signInOpenBrowser"
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        visible: view.inBrowser && String(view.signIn.link || "") !== "" && !view.codeExpired
                        text: I18n.t("Open the browser again")
                        onClicked: view.openLink(String(view.signIn.link || ""))
                    }
                    PrimaryButton {
                        objectName: "signInNewCode"
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        visible: view.codeExpired
                        text: I18n.t("Get a new code")
                        enabled: !view.busy
                        onClicked: if (view.home && !view.busy) view.home.signInDevice()
                    }
                    SecondaryButton {
                        id: cancelDeviceButton
                        objectName: "signInCancel"
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        text: I18n.t("Cancel")
                        onClicked: view.cancel()
                    }
                }

                // The server's certificate is its own: the person compares
                // its fingerprint before anything is sent.
                ColumnLayout {
                    id: certificateForm
                    objectName: "signInCertificateForm"
                    Layout.fillWidth: true
                    visible: view.step === "certificate"
                    spacing: view.compact ? 8 : 10

                    Text {
                        objectName: "signInCertificateWhy"
                        Layout.fillWidth: true
                        text: I18n.t("This server uses a certificate of its own (self-signed). That is expected for a Lunaris server without a domain name, but the app cannot tell that it is your server.")
                        color: Theme.text
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                    Text {
                        Layout.fillWidth: true
                        Layout.topMargin: 2
                        text: I18n.t("Certificate fingerprint (SHA-256)")
                        color: Theme.textMuted
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.topMargin: -4
                        implicitHeight: fingerprint.implicitHeight + (view.compact ? 12 : 20)
                        radius: Theme.radiusSm
                        color: Theme.surface2
                        border.color: Theme.border
                        TextEdit {
                            id: fingerprint
                            objectName: "signInFingerprint"
                            anchors.centerIn: parent
                            width: parent.width - 16
                            horizontalAlignment: TextEdit.AlignHCenter
                            textFormat: TextEdit.PlainText
                            text: view.fingerprintText(view.signIn.fingerprint)
                            readOnly: true
                            selectByMouse: true
                            color: Theme.textStrong
                            selectionColor: Theme.accentA(0.4)
                            selectedTextColor: Theme.textStrong
                            font.family: "monospace"
                            font.pixelSize: view.width < 420 ? 13 : 14
                            font.letterSpacing: 1
                            Accessible.name: I18n.t("Certificate fingerprint (SHA-256)")
                        }
                    }
                    Text {
                        objectName: "signInCertificateHow"
                        Layout.fillWidth: true
                        text: I18n.t("Compare it with the fingerprint your browser shows for the certificate of the server's web page, or ask the server's administrator. Continue only if they are the same.")
                        color: Theme.text
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                    PrimaryButton {
                        objectName: "signInTrust"
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        text: I18n.t("Trust this server")
                        enabled: !view.busy
                        onClicked: view.trustCertificate()
                    }
                    SecondaryButton {
                        id: cancelCertificateButton
                        objectName: "signInCertificateCancel"
                        Layout.fillWidth: true
                        text: I18n.t("Cancel")
                        onClicked: view.cancel()
                    }
                }

                // Only plain HTTP found the server: said before the password
                // (or anything else) is sent over it.
                ColumnLayout {
                    id: unencryptedForm
                    objectName: "signInUnencryptedForm"
                    Layout.fillWidth: true
                    visible: view.step === "unencrypted"
                    spacing: 10

                    Text {
                        objectName: "signInUnencryptedWhy"
                        Layout.fillWidth: true
                        text: I18n.t("Lunaris found this server over plain HTTP only. Your password and everything in the session would cross the network readable by anyone on it.")
                        color: Theme.text
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                    Text {
                        objectName: "signInUnencryptedHow"
                        Layout.fillWidth: true
                        text: I18n.t("Sign in this way only on a network you trust, such as your own. To use encryption, type the server's https:// address.")
                        color: Theme.text
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                    PrimaryButton {
                        objectName: "signInUnencrypted"
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        text: I18n.t("Sign in without encryption")
                        enabled: !view.busy
                        onClicked: view.acceptUnencrypted()
                    }
                    SecondaryButton {
                        id: cancelUnencryptedButton
                        objectName: "signInUnencryptedCancel"
                        Layout.fillWidth: true
                        text: I18n.t("Cancel")
                        onClicked: view.cancel()
                    }
                }

                // A request is on its way.
                Item {
                    objectName: "signInBusy"
                    Layout.fillWidth: true
                    Layout.preferredHeight: 18
                    visible: view.busy
                    Row {
                        anchors.centerIn: parent
                        spacing: 8
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: "refresh"
                            size: 14
                            color: Theme.textMuted
                            RotationAnimator on rotation {
                                from: 0; to: 360
                                duration: 900
                                loops: Animation.Infinite
                                running: view.busy && view.visible
                            }
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: view.step === "device" ? I18n.t("Getting a code…") : I18n.t("Signing in…")
                            color: Theme.textMuted
                            font.pixelSize: 12
                        }
                    }
                    Accessible.role: Accessible.Indicator
                    Accessible.name: I18n.t("Signing in…")
                }
            }
        }
    }

    // Over the page, at its corner.
    IconButton {
        objectName: "signInBack"
        x: 10; y: 10
        implicitWidth: 36; implicitHeight: 36
        rotation: 90
        iconName: "chevronDown"
        iconSize: 20
        Accessible.name: I18n.t("Back")
        onClicked: { view.cancel(); view.backRequested(); }
    }
}
