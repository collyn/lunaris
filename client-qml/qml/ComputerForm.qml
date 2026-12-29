import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Adds a computer to the server: a Lunaris computer by its address, or one of
// another type (RustDesk, Sunshine, VNC, RDP…) that a Lunaris computer
// reaches. Changes one of another type too. Which types there are and their
// fields are said by the Lunaris computers, as on the web page (App.tsx,
// computerCards.ts `layoutFields`); computer_form.rs asks the server.
DialogFrame {
    id: dialog
    objectName: "computerForm"
    property var home: null
    /// `state().form`
    property var st: ({})

    /// The one being changed (as the home lists it), null for a new one.
    property var was: null
    readonly property bool edits: was !== null
    readonly property var setup: st.setup || null
    readonly property bool busy: st.busy === true
    readonly property bool done: st.done === true
    readonly property bool loading: st.loading === true
    /// Why it was not sent.
    property string wrong: ""
    /// "" Lunaris, else a connector's id.
    property string type: ""
    property string through: ""
    /// What was typed, by the field's key.
    property var values: ({})
    /// The Lunaris computers that reach others, and the one being changed.
    /// Taken over only when they say something else: the boxes stay.
    property var reach: []
    property var source: null
    property var rows: []

    readonly property var types: {
        var out = [];
        reach.forEach(function (h) { (h.connectors || []).forEach(function (c) { if (!out.some(function (x) { return x.id === c.id; })) out.push(c); }); });
        return out;
    }
    readonly property var hostsOfType: reach.filter(function (h) { return connectorOf(h, type) !== null; })
    readonly property var connector: {
        for (var i = 0; i < reach.length; i++) if (reach[i].host_id === through) { var own = connectorOf(reach[i], type); if (own) return own; }
        for (var k = 0; edits && k < types.length; k++) if (types[k].id === type) return types[k];
        return null;
    }
    onConnectorChanged: arrange()
    function connectorOf(host, id) {
        var list = host.connectors || [];
        for (var i = 0; i < list.length; i++) if (list[i].id === id) return list[i];
        return null;
    }
    function shortName(id, name) {
        var own = { lunaris: "Lunaris", rustdesk: "RustDesk", sunshine: "Sunshine", rdp: "RDP", vnc: "VNC", ard: "Apple Remote" }[id];
        return own || String(name || id).replace(/\s*\(.*$/, "");
    }

    width: Math.min(700, (parent ? parent.width : 700) - 24)
    height: Math.min(implicitHeight, (parent ? parent.height : 800) - 24)
    // What was typed is not lost by a press beside it.
    closePolicy: busy ? Popup.NoAutoClose : Popup.CloseOnEscape

    function ask(host) {
        was = host || null; wrong = ""; addressed = false; copied = false; linkHost = ""; placed = "";
        reach = []; source = null; values = ({}); rows = [];
        type = host ? String(host.connector || "") : ""; through = "";
        nameField.text = host ? host.name : "";
        addressField.text = ""; passwordField.text = "";
        home.formOpen(host ? host.id : "");
        open();
        if (host) nameField.input.forceActiveFocus(); else copyButton.forceActiveFocus();
    }
    onClosed: { values = ({}); rows = []; reach = []; source = null; passwordField.text = ""; home.formClose(); }
    onDoneChanged: if (done && opened) Qt.callLater(close)
    onStChanged: {
        if (!visible) return;
        if (st.source && !source) {
            source = st.source;
            type = String(source.connector || type);
            through = String(source.host_id || "");
            nameField.text = String(source.name || "");
            var stored = {};
            for (var key in source.values || {}) if (typeof source.values[key] === "string") stored[key] = source.values[key];
            values = stored;
        }
        // (After the values: its boxes are filled in as they are made.)
        var next = Array.isArray(st.through) ? st.through : [];
        if (JSON.stringify(next) !== JSON.stringify(reach)) reach = next;
    }
    function choose(id) {
        type = id; wrong = ""; addressed = false;
        through = hostsOfType.length > 0 ? hostsOfType[0].host_id : "";
        values = ({});
        arrange();
    }
    function goThrough(id) { through = id; arrange(); }

    /// The fields in rows of six columns (computerCards.ts `layoutFields`):
    /// the port beside what is before it, short ones together.
    function arrange() {
        var fields = connector ? (connector.fields || []) : [];
        // Another computer may describe the type with other fields: what was
        // typed in those both have stays.
        if (!edits) { var kept = {}; fields.forEach(function (f) { kept[f.key] = values[f.key] || f.default || ""; }); values = kept; }
        var placed = placeFields(fields);
        if (JSON.stringify(placed) !== JSON.stringify(rows)) rows = placed;
    }
    function placeFields(fields) {
        var out = [];
        function short_(f) { return f.kind === "port" || (f.kind === "text" && !!f.default && f.default.length <= 12); }
        function withPort(i) { return i + 1 < fields.length && fields[i].kind !== "port" && fields[i].kind !== "choice" && fields[i + 1].kind === "port"; }
        var i = 0;
        while (i < fields.length) {
            if (withPort(i)) { out.push({ field: fields[i], span: 4 }, { field: fields[i + 1], span: 2 }); i += 2; continue; }
            var end = i;
            while (end < fields.length && short_(fields[end]) && !withPort(end)) end++;
            var left = end - i;
            if (left < 2) { out.push({ field: fields[i++], span: 6 }); continue; }
            while (left > 0) {
                var row = left === 4 || left === 2 ? 2 : 3;
                for (var k = 0; k < row; k++) out.push({ field: fields[i++], span: row === 3 ? 2 : 3 });
                left -= row;
            }
        }
        for (var n = 0; n + 1 < out.length; n++) if (out[n].span === 6 && out[n + 1].span === 6) { out[n].span = 3; out[n + 1].span = 3; n++; }
        return out;
    }

    /// A Lunaris computer is added by a link opened there. Rarely wanted:
    /// by its address, when it has Lunaris and takes direct access.
    property bool addressed: false
    readonly property bool byLink: !edits && type === "" && !addressed
    readonly property bool byAddress: !edits && type === "" && addressed
    readonly property var link: st.link || ({})
    /// Where the computer to add is: "private" on the server's network,
    /// "public" anywhere else, "" not picked (the public link when there is one).
    property string placed: ""
    readonly property var publicWays: (link.choices || []).filter(function (c) { return c.reach === "anywhere"; })
    readonly property bool isPublic: placed !== "" ? placed === "public" : publicWays.length > 0
    readonly property var choices: isPublic ? publicWays : (link.choices || []).filter(function (c) { return c.reach !== "anywhere"; })
    /// Which of the server's addresses the link is made with.
    property string linkHost: ""
    readonly property var way: { for (var i = 0; i < choices.length; i++) if (choices[i].host === linkHost) return choices[i]; return choices.length > 0 ? choices[0] : {}; }
    readonly property bool made: (link.choices || []).length > 0
    property var openLink: function (address) { if (/^https?:\/\//.test(address)) Qt.openUrlExternally(address); }
    readonly property var added: link.added || []
    property bool copied: false
    function copyLink() { clip.text = String(way.url || ""); clip.selectAll(); clip.copy(); copied = true; copiedNote.restart(); }
    TextEdit { id: clip; parent: dialog.contentItem; visible: false }
    Timer { id: copiedNote; interval: 2500; onTriggered: dialog.copied = false }

    function save() {
        if (busy || done || loading || setup || byLink || st.loadError) return;
        var name = nameField.text.trim();
        wrong = "";
        if (byAddress) {
            if (addressField.text.trim() === "") { wrong = I18n.t("%1 is required").arg(I18n.t("Address")); return; }
            home.formSave(JSON.stringify({ type: "", name: name, address: addressField.text, password: passwordField.text }));
            return;
        }
        if (name === "") { wrong = I18n.t("Enter a name for the computer"); return; }
        if (!edits && through === "") { wrong = I18n.t("Choose the Lunaris computer to go through"); return; }
        var said = {}, fields = connector ? (connector.fields || []) : [];
        var stored = source && source.values ? source.values : null;
        for (var i = 0; i < fields.length; i++) {
            var f = fields[i], label = I18n.t(f.label || f.key);
            var value = String(values[f.key] || "");
            if (f.kind !== "secret") value = value.trim();
            if (value === "") {
                if (f.required && !edits) { wrong = I18n.t("%1 is required").arg(label); return; }
                // One that was shown and is emptied is cleared; any other
                // empty one keeps what is stored.
                if (stored && f.kind !== "secret" && !f.required && String(stored[f.key] || "") !== "") said[f.key] = "";
                continue;
            }
            if (f.kind === "port" && (!/^\d+$/.test(value) || Number(value) < 1 || Number(value) > 65535)) { wrong = I18n.t("%1 must be a number from 1 to 65535").arg(label); return; }
            said[f.key] = value;
        }
        home.formSave(JSON.stringify(edits ? { name: name, values: said } : { type: type, through: through, name: name, values: said }));
    }

    readonly property bool railed: !edits && width >= 600
    readonly property string note: {
        if (edits) {
            var kind = I18n.t(source ? source.connector_name || source.connector : was.kind), via = source ? source.host_name : was.via;
            var where = source && source.address ? I18n.t("%1 at %2, reached through %3.").arg(kind).arg(source.address).arg(via) : I18n.t("%1, reached through %2.").arg(kind).arg(via);
            if (loading || !source) return where;
            return where + "\n" + (!connector ? I18n.t("Only the name can be changed while %1 is offline.").arg(via)
                : source.values ? I18n.t("Passwords are not shown: leave one empty to keep it.") : I18n.t("Leave a field empty to keep it."));
        }
        if (byLink) return "";
        if (type === "") return I18n.t("The server connects to lunaris-agent on that computer (direct access on). `lunaris-agent status --show-password` there shows its addresses and password.");
        return connector && connector.note ? I18n.t(connector.note) : "";
    }

    component Titled: Column {
        id: titled
        property string label: ""
        default property alias inner: holder.data
        spacing: 4
        Text { width: parent.width; text: titled.label; textFormat: Text.PlainText; color: Theme.text; font.pixelSize: 13; elide: Text.ElideRight }
        Item { id: holder; width: parent.width; height: 40 }
    }
    component Kind: AbstractButton {
        id: kind
        property string value: ""
        property string full: text
        readonly property bool on: dialog.type === value
        readonly property string logo: ["", "rustdesk", "sunshine", "rdp", "vnc", "ard"].indexOf(value) < 0 ? "" : "logos/" + (value || "lunaris") + (Theme.dark ? "-light.png" : "-dark.png")
        objectName: "formType-" + (value || "lunaris")
        enabled: !dialog.busy
        hoverEnabled: true
        implicitHeight: 40
        width: dialog.railed ? 156 : implicitWidth
        leftPadding: 12; rightPadding: 14
        Accessible.role: Accessible.RadioButton
        Accessible.name: full
        Accessible.checked: on
        ToolTip.visible: hovered && full !== text
        ToolTip.text: full
        ToolTip.delay: 400
        onClicked: if (!on) dialog.choose(value)
        background: Rectangle { radius: Theme.radiusSm; color: kind.on ? Theme.accentA(0.16) : kind.hovered ? Theme.surface2 : "transparent"; border.color: kind.on || kind.visualFocus ? Theme.accent : Theme.borderStrong }
        contentItem: Row {
            spacing: 8
            Image { anchors.verticalCenter: parent.verticalCenter; visible: kind.logo !== ""; source: kind.logo; width: 24; height: 20; fillMode: Image.PreserveAspectFit; smooth: true; mipmap: true }
            Text { anchors.verticalCenter: parent.verticalCenter; text: kind.text; textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 14 }
        }
    }

    /// Private or Public: what it means is on the tab itself.
    component Place: AbstractButton {
        id: place
        property string value: ""
        property string says: ""
        readonly property bool on: dialog.isPublic === (value === "public")
        hoverEnabled: true
        implicitHeight: 52
        Accessible.role: Accessible.RadioButton
        Accessible.name: text + ": " + says
        Accessible.checked: on
        onClicked: if (!on) { dialog.placed = value; dialog.copied = false; }
        background: Rectangle { radius: Theme.radiusSm; color: place.on ? Theme.accentA(0.16) : place.hovered ? Theme.surface2 : "transparent"; border.color: place.on || place.visualFocus ? Theme.accent : Theme.borderStrong }
        contentItem: Column {
            topPadding: 8; spacing: 1
            Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: place.text; color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
            Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: place.says; color: Theme.textMuted; font.pixelSize: 12; elide: Text.ElideRight }
        }
    }

    contentItem: ColumnLayout {
        spacing: 14
        Text {
            objectName: "formTitle"
            Layout.fillWidth: true
            text: dialog.setup ? I18n.t("Setting up %1").arg(nameField.text.trim()) : dialog.edits ? I18n.t("Edit computer") : I18n.t("Add computer")
            textFormat: Text.PlainText
            color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold
            elide: Text.ElideRight
        }

        // ---- A set-up that waits for the person: a PIN for the other computer ----
        ColumnLayout {
            visible: dialog.setup !== null
            Layout.fillWidth: true
            spacing: 14
            Text { objectName: "formSetupWords"; visible: text !== ""; Layout.fillWidth: true; text: dialog.setup ? I18n.t(String(dialog.setup.message || "")) : ""; textFormat: Text.PlainText; color: Theme.text; font.pixelSize: 14; lineHeight: 1.25; wrapMode: Text.WordWrap }
            TextEdit {
                objectName: "formSetupCode"
                visible: text !== ""
                Layout.alignment: Qt.AlignHCenter
                text: dialog.setup ? String(dialog.setup.code || "") : ""
                readOnly: true
                selectByMouse: true
                color: Theme.textStrong
                font.pixelSize: 38
                font.letterSpacing: 6
                Accessible.name: I18n.t("Code")
            }
            RowLayout {
                visible: dialog.setup !== null && !dialog.setup.failed
                Layout.alignment: Qt.AlignHCenter
                spacing: 8
                BusyIndicator { running: parent.visible; implicitWidth: 24; implicitHeight: 24 }
                Text { text: I18n.t("Waiting for the other computer…"); color: Theme.textMuted; font.pixelSize: 13 }
            }
        }

        // ---- The form ----
        GridLayout {
            visible: !dialog.setup
            Layout.fillWidth: true
            Layout.fillHeight: true
            columns: dialog.railed ? 2 : 1
            columnSpacing: 20; rowSpacing: 14
        // The types: beside the form, above it in a small window.
        Flow {
            visible: !dialog.edits
            Layout.fillWidth: !dialog.railed
            Layout.preferredWidth: dialog.railed ? 156 : -1
            Layout.alignment: Qt.AlignTop
            spacing: 8
            Accessible.role: Accessible.Grouping
            Accessible.name: I18n.t("Type")
            Kind { value: ""; text: "Lunaris" }
            Repeater {
                model: dialog.types
                Kind { required property var modelData; value: modelData.id; text: dialog.shortName(modelData.id, I18n.t(modelData.name)); full: I18n.t(modelData.name) }
            }
        }
        Flickable {
            id: scroll
            objectName: "formScroll"
            Layout.fillWidth: true
            Layout.fillHeight: true
            implicitHeight: form.implicitHeight
            contentHeight: form.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: scroll.contentHeight > scroll.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            // A box reached with Tab is brought into sight.
            function show(item) {
                var y = item.mapToItem(form, 0, 0).y;
                if (y - 26 < contentY) contentY = Math.max(0, y - 26);
                else if (y + item.height + 8 > contentY + height) contentY = Math.min(contentHeight - height, y + item.height + 8 - height);
            }
            Column {
                id: form
                width: scroll.width - (scroll.contentHeight > scroll.height + 1 ? 14 : 0)
                spacing: 14
                Text { objectName: "formNote"; visible: text !== ""; width: parent.width; text: dialog.note; textFormat: Text.PlainText; color: Theme.textMuted; font.pixelSize: 13; lineHeight: 1.2; wrapMode: Text.WordWrap }
                // ---- A Lunaris computer: a link, and it comes by itself ----
                Column {
                    visible: dialog.byLink
                    width: parent.width
                    spacing: 14
                    Text { width: parent.width; text: I18n.t("Where is the computer to add?"); color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
                    RowLayout {
                        width: parent.width
                        spacing: 8
                        enabled: dialog.added.length === 0
                        Accessible.role: Accessible.Grouping
                        Accessible.name: I18n.t("Where is the computer to add?")
                        Place { objectName: "formPrivate"; Layout.fillWidth: true; Layout.preferredWidth: 1; value: "private"; text: I18n.t("Private"); says: I18n.t("Same network or VPN") }
                        Place { objectName: "formPublic"; Layout.fillWidth: true; Layout.preferredWidth: 1; value: "public"; text: I18n.t("Public"); says: I18n.t("Over the Internet") }
                    }
                    Text { objectName: "formGuide"; width: parent.width; text: dialog.isPublic ? I18n.t("Choose this when the computer to add is somewhere else. The link opens anywhere: send it only to the person there.") : I18n.t("Choose this when the computer to add is on the same network as the server: the same Wi-Fi, office or VPN."); color: Theme.textMuted; font.pixelSize: 13; lineHeight: 1.25; wrapMode: Text.WordWrap }
                    // Remote access is off: no public link to give.
                    Column {
                        objectName: "formNoPublic"
                        visible: dialog.made && dialog.choices.length === 0
                        width: parent.width
                        spacing: 10
                        Text { width: parent.width; text: dialog.isPublic ? I18n.t("There is no public link yet: remote access is off on this server. Turn it on once, and the link shows up here.") : I18n.t("This server gave no address on its own network. Use the public link."); color: Theme.text; font.pixelSize: 14; lineHeight: 1.25; wrapMode: Text.WordWrap }
                        Row {
                            visible: dialog.isPublic
                            spacing: 12
                            PrimaryButton { objectName: "formTurnOn"; text: I18n.t("Turn on remote access"); onClicked: dialog.openLink(String(dialog.link.page || "")) }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: I18n.t("This opens the server's web page."); color: Theme.textSubtle; font.pixelSize: 13 }
                        }
                    }
                    Text { visible: dialog.choices.length > 0; width: parent.width; text: I18n.t("Open this link on the computer to add, or send it to the person there. Run the installer it gives, and the computer shows up here by itself."); color: Theme.text; font.pixelSize: 14; lineHeight: 1.25; wrapMode: Text.WordWrap }
                    Rectangle {
                        visible: !dialog.made || dialog.choices.length > 0
                        width: parent.width; height: 52
                        radius: Theme.radiusSm
                        color: Theme.bg
                        border.color: Theme.borderStrong
                        RowLayout {
                            anchors { fill: parent; leftMargin: 14; rightMargin: 8 }
                            spacing: 10
                            Text { objectName: "formLink"; Layout.fillWidth: true; text: dialog.way.url ? String(dialog.way.url) : dialog.link.error ? "" : I18n.t("Making the link…"); textFormat: Text.PlainText; color: dialog.way.url ? Theme.textStrong : Theme.textSubtle; font.pixelSize: 15; elide: Text.ElideMiddle }
                            PrimaryButton { id: copyButton; objectName: "formCopy"; implicitHeight: 36; enabled: !!dialog.way.url && dialog.added.length === 0; text: dialog.copied ? I18n.t("Copied") : I18n.t("Copy"); onClicked: dialog.copyLink() }
                        }
                    }
                    // Which address the other computer reaches, only the person knows.
                    RowLayout {
                        visible: dialog.choices.length > 1 && dialog.added.length === 0
                        width: parent.width
                        spacing: 10
                        Text { Layout.fillWidth: true; text: dialog.isPublic ? I18n.t("Address of the server") : I18n.t("Address of the server on that computer's network"); color: Theme.text; font.pixelSize: 13; wrapMode: Text.WordWrap }
                        ThemedCombo { objectName: "formHost"; Layout.preferredWidth: 190; options: dialog.choices.map(function (c) { return { value: c.host, label: c.host }; }); value: String(dialog.way.host || ""); onPicked: (value) => { dialog.linkHost = value; dialog.copied = false; } }
                    }
                    RowLayout {
                        width: parent.width
                        visible: !dialog.link.error && (!dialog.made || dialog.choices.length > 0)
                        spacing: 10
                        Rectangle {
                            implicitWidth: 10; implicitHeight: 10; radius: 5
                            color: dialog.added.length > 0 ? Theme.success : Theme.warning
                            SequentialAnimation on opacity {
                                running: dialog.opened && dialog.byLink && dialog.added.length === 0
                                loops: Animation.Infinite
                                alwaysRunToEnd: true
                                NumberAnimation { to: 0.3; duration: 700 }
                                NumberAnimation { to: 1; duration: 700 }
                            }
                        }
                        Text { objectName: "formWaits"; Layout.fillWidth: true; text: dialog.added.length > 0 ? I18n.t("Added: %1").arg(dialog.added.join(", ")) : I18n.t("Waiting for the new computer…"); textFormat: Text.PlainText; color: dialog.added.length > 0 ? Theme.success : Theme.text; font.pixelSize: 14; font.weight: Font.Medium; elide: Text.ElideRight }
                        SecondaryButton { objectName: "formAnother"; visible: dialog.added.length > 0; text: I18n.t("Add another"); onClicked: dialog.home.formLink() }
                    }
                    Text {
                        objectName: "formReach"
                        visible: !!dialog.way.url && dialog.added.length === 0
                        width: parent.width
                        text: (dialog.way.reach === "none" ? I18n.t("It opens on the server itself only: sign in to the server by its network address for a link to send.") + " " : "")
                            + (dialog.link.until > 0 ? I18n.t("The link adds one computer, until %1.").arg(Qt.formatDateTime(new Date(dialog.link.until * 1000), "HH:mm dd/MM")) : "")
                        textFormat: Text.PlainText
                        color: dialog.way.reach === "none" ? Theme.warning : Theme.textSubtle; font.pixelSize: 13; lineHeight: 1.2; wrapMode: Text.WordWrap
                    }
                    Text { objectName: "formWarns"; visible: dialog.way.warns === true && dialog.added.length === 0; width: parent.width; text: I18n.t("The browser there may warn about the certificate: choose Advanced, then continue. The certificate is this server's own."); color: Theme.textSubtle; font.pixelSize: 13; lineHeight: 1.2; wrapMode: Text.WordWrap }
                }
                Flow {
                    id: boxes
                    visible: !dialog.byLink
                    width: parent.width
                    spacing: 12
                    function part(span) { return dialog.width < 480 ? width : Math.floor((width + spacing) * span / 6 - spacing); }
                    Titled {
                        width: boxes.part(dialog.byAddress || dialog.edits ? 6 : 3)
                        label: dialog.byAddress ? I18n.t("Name (optional)") : I18n.t("Name")
                        InputField { id: nameField; objectName: "formName"; anchors.fill: parent; input.maximumLength: 100; placeholder: dialog.byAddress ? I18n.t("The name the computer reports") : ""; input.onActiveFocusChanged: if (input.activeFocus) scroll.show(this); onAccepted: dialog.save() }
                    }
                    Titled {
                        visible: !dialog.edits && dialog.type !== ""
                        width: boxes.part(3)
                        label: I18n.t("Through which Lunaris computer")
                        ThemedCombo { objectName: "formThrough"; anchors.fill: parent; options: dialog.hostsOfType.map(function (h) { return { value: h.host_id, label: h.host_name }; }); value: dialog.through; onPicked: (value) => dialog.goThrough(value) }
                    }
                    Titled {
                        visible: dialog.byAddress
                        width: boxes.part(3)
                        label: I18n.t("Address")
                        InputField { id: addressField; objectName: "formAddress"; anchors.fill: parent; input.maximumLength: 256; placeholder: I18n.t("e.g. 192.168.1.20"); input.onActiveFocusChanged: if (input.activeFocus) scroll.show(this); onAccepted: dialog.save() }
                    }
                    Titled {
                        visible: dialog.byAddress
                        width: boxes.part(3)
                        label: I18n.t("Password (optional)")
                        InputField { id: passwordField; objectName: "formPassword"; anchors.fill: parent; password: true; input.maximumLength: 128; input.onActiveFocusChanged: if (input.activeFocus) scroll.show(this); onAccepted: dialog.save() }
                    }
                    Text {
                        visible: !dialog.edits
                        width: boxes.width
                        text: dialog.byAddress ? I18n.t("Without the password, the person at that computer is asked to accept each connection.") : I18n.t("That computer must be on the same network as the computer being added.")
                        color: Theme.textSubtle; font.pixelSize: 12; wrapMode: Text.WordWrap
                    }
                    Repeater {
                        model: dialog.rows
                        Titled {
                            id: placed
                            required property var modelData
                            readonly property var field: modelData.field
                            // (A list that came through the model is no JavaScript array.)
                            readonly property var options: Array.prototype.slice.call(field.options || [])
                            readonly property bool choice: field.kind === "choice" && options.length > 0
                            width: boxes.part(modelData.span)
                            label: I18n.t(field.label || field.key) + (!dialog.edits && !field.required && !field.default ? " " + I18n.t("(optional)") : "")
                            InputField {
                                objectName: "formField-" + placed.field.key
                                visible: !placed.choice
                                anchors.fill: parent
                                password: placed.field.kind === "secret"
                                input.maximumLength: 512
                                input.inputMethodHints: placed.field.kind === "port" ? Qt.ImhDigitsOnly : Qt.ImhNone
                                placeholder: dialog.edits && password ? I18n.t("Empty keeps the saved password") : ""
                                Component.onCompleted: text = String(dialog.values[placed.field.key] || "")
                                onTextChanged: if (!placed.choice) dialog.values[placed.field.key] = text
                                input.onActiveFocusChanged: if (input.activeFocus) scroll.show(this)
                                onAccepted: dialog.save()
                            }
                            ThemedCombo {
                                objectName: placed.choice ? "formChoice-" + placed.field.key : ""
                                visible: placed.choice
                                anchors.fill: parent
                                options: placed.options
                                Component.onCompleted: value = String(dialog.values[placed.field.key] || "")
                                onPicked: (chosen) => { value = chosen; dialog.values[placed.field.key] = chosen; }
                            }
                        }
                    }
                }
                Text {
                    objectName: "formOther"
                    visible: !dialog.edits && dialog.type === "" && dialog.added.length === 0
                    text: "<a href=\"other\">" + (dialog.addressed ? I18n.t("Back to the link") : I18n.t("It has Lunaris already? Add it by its address")) + "</a>"
                    textFormat: Text.StyledText
                    linkColor: Theme.accentFg
                    color: Theme.textMuted; font.pixelSize: 13
                    onLinkActivated: { dialog.addressed = !dialog.addressed; dialog.wrong = ""; if (dialog.addressed) nameField.input.forceActiveFocus(); }
                    HoverHandler { cursorShape: parent.hoveredLink !== "" ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
                Text {
                    objectName: "formNoTypes"
                    visible: !dialog.edits && dialog.added.length === 0 && !dialog.loading && !dialog.st.loadError && dialog.types.length === 0
                    width: parent.width
                    text: I18n.t("To add a RustDesk, Sunshine, RDP or VNC computer, a Lunaris computer must be online to reach it through: install lunaris-agent on a computer in that network (a VPS works too).")
                    color: Theme.textSubtle; font.pixelSize: 12; lineHeight: 1.2; wrapMode: Text.WordWrap
                }
            }
        }

        }

        Text {
            objectName: "formError"
            readonly property string why: dialog.setup ? String(dialog.setup.failed || "") : dialog.wrong || String(dialog.st.error || (dialog.byLink ? dialog.link.error : "") || dialog.st.loadError || "")
            visible: why !== ""
            Layout.fillWidth: true
            text: I18n.tError(why)
            textFormat: Text.PlainText
            color: Theme.danger; font.pixelSize: 14; wrapMode: Text.WordWrap
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            BusyIndicator { visible: dialog.busy || (dialog.loading && !dialog.byLink); running: visible; implicitWidth: 26; implicitHeight: 26 }
            Item { Layout.fillWidth: true }
            SecondaryButton { objectName: "formCancel"; text: dialog.byLink ? I18n.t("Close") : I18n.t("Cancel"); onClicked: dialog.close() }
            SecondaryButton { objectName: "formAgain"; visible: dialog.setup !== null && !!dialog.setup.failed; text: I18n.t("Back"); onClicked: dialog.home.formAgain() }
            SecondaryButton { objectName: "formRetry"; visible: dialog.byLink && !!dialog.link.error; text: I18n.t("Try again"); onClicked: dialog.home.formLink() }
            PrimaryButton { objectName: "formSave"; visible: !dialog.setup && !dialog.byLink; enabled: !dialog.busy && !dialog.loading && !dialog.done && !dialog.st.loadError; text: dialog.edits ? I18n.t("Save") : I18n.t("Add"); onClicked: dialog.save() }
        }
    }
}
