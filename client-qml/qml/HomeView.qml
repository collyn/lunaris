import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes

// The computers of the home window (in IdHome.qml): the ones used by their
// ID, then the signed-in account's, like the web page's Device Directory
// (web/src/App.tsx). `home` is the HomeBridge; its state is read again each
// time it says `changed()`.
//
// Search (name, address or id), All computers / Favourites / Recent, the
// types of computer (Lunaris, by ID, RustDesk…), and a card, or a line of a
// list, for each computer: Connect, Files, Wake, a star. Arrow keys move
// between the cards, Enter connects, typing goes to the search box.
FocusScope {
    id: view

    /// The HomeBridge (com.lunaris.client), or its stand-in in a test.
    property var home: null

    // ---- What the bridge said last ----
    property string server: ""
    property string username: ""
    /// Administrators change the computers' settings and names.
    property bool admin: false
    property bool signedIn: false
    property var hosts: []
    property bool hostsLoading: false
    property string hostsError: ""
    /// A sentence for the person: something failed (a computer that could
    /// not be opened, a stream that ended with an error)…
    property string error: ""
    /// …or was done (a wake-up sent).
    property string notice: ""
    /// The computers with a window of their own now.
    property var open: []
    /// The id of the computer being opened, "" for none.
    property string connecting: ""

    /// The bridge made the computer `id` the one whose files are opened:
    /// the window shows the file manager.
    signal filesOpened(string id)
    /// A computer used by its ID: to be opened, or its menu at `item`.
    signal idAsked(string id)
    /// By its ID, although its server could reach it too.
    signal idWanted(string id)
    signal idMenuAsked(string id, var item)
    signal signInAsked()
    /// The card `y`..`y + size` of this item was reached with the keys.
    signal reached(real y, real size)

    /// Part of a page that scrolls: as tall as all its cards.
    property bool flat: false
    /// The page around it says what went wrong.
    property bool quiet: false
    implicitHeight: column.implicitHeight

    /// The computer `id` in the server's web page (web/src/linkParams.ts).
    function webLink(id) {
        if (/^\d{12}$/.test(id)) return "https://app.lunadesk.net/remote#id=" + id;
        return /^https?:\/\//.test(server) ? server + "/#open=" + encodeURIComponent(id) : "";
    }
    property var openLink: function (link) { if (link !== "") Qt.openUrlExternally(link); }

    /// "all" | "favourites" | "recent"
    property string show: "all"
    property alias query: search.text
    /// "grid" (cards) | "list" (a line for each)
    property string look: "grid"
    readonly property bool lines: look === "list"
    /// The type chosen ("lunaris", "id", "rustdesk"…), "" for all of them.
    property string type: ""
    /// "" (favourites, then those that are on, by name) | "name" | "status" | "recent"
    property string order: ""
    /// "" | "on" | "off"
    property string state_: ""
    /// The person chose another look, type or order.
    signal looked()
    /// The types there are now, in the web page's order (web/src/computerCards.ts).
    readonly property var types: typesOf(hosts)
    /// The one filtered by: the chosen one while a computer has it.
    readonly property string activeType: types.some(function (t) { return t.id === type; }) ? type : ""
    function typeOf(h) { return h.byId ? "id" : h.kind ? String(h.connector || h.kind).toLowerCase() : "lunaris"; }
    function typesOf(all) {
        var found = {};
        for (var i = 0; i < all.length; i++) {
            var id = typeOf(all[i]);
            if (found[id]) found[id].count++;
            else found[id] = { id: id, name: id === "lunaris" ? "Lunaris" : id === "id" ? "By ID" : String(all[i].kind), count: 1 };
        }
        var order = ["lunaris", "id", "rustdesk", "sunshine"];
        function rank(t) { var r = order.indexOf(t.id); return r < 0 ? order.length : r; }
        return Object.keys(found).map(function (k) { return found[k]; })
            .sort(function (a, b) { return rank(a) - rank(b) || a.name.localeCompare(b.name); });
    }
    /// The types with a picture: the web page's logos (web/src/typeLogos.ts)
    /// in one colour, at one size. Another type is shown by its name.
    readonly property var pictured: ["lunaris", "id", "rustdesk", "sunshine", "rdp", "vnc", "ard"]
    function pictureOf(id) { return pictured.indexOf(id) < 0 ? "" : "logos/" + id + (Theme.dark ? "-light.png" : "-dark.png"); }
    readonly property int favouriteCount: countOf(function (h) { return !!h.favourite; })
    readonly property int recentCount: countOf(function (h) { return h.lastUsed > 0; })
    /// How many cards are listed now (after the tab and the search).
    readonly property alias shownCount: cards.count
    /// Little room: one column, shorter labels.
    readonly property bool compact: width < 520
    property int margin: compact ? 12 : 20

    function countOf(test) {
        var n = 0;
        for (var i = 0; i < hosts.length; i++) if (test(hosts[i])) n++;
        return n;
    }

    /// What the cards show of the computers besides their names:
    /// { id: { picture, screens } } (home_bridge.rs `looks`).
    property var looks: ({})
    function look_() {
        var l = null;
        try { l = home && home.looks ? JSON.parse(home.looks()) : null; } catch (e) { l = null; }
        if (JSON.stringify(l || {}) === JSON.stringify(looks)) return;
        looks = l || {};
        relist();
    }
    onVisibleChanged: if (visible) look_()
    // A session keeps a picture now and then.
    Timer { interval: 5000; repeat: true; running: view.visible && view.open.length > 0; onTriggered: view.look_() }

    /// Reads the bridge's state again.
    function reload() {
        var s = null;
        try { s = home ? JSON.parse(home.state()) : null; } catch (e) { s = null; }
        s = s || {};
        server = String(s.server || "");
        username = String(s.username || "");
        signedIn = s.signedIn === true;
        admin = signedIn && s.role === "admin";
        hostSettings.st = s.computer || {};
        hostCare.st = s.care || {};
        computerForm.st = s.form || {};
        hostApps.mark = String((s.apps || {}).version || 0);
        hostsLoading = !!s.hostsLoading;
        hostsError = String(s.hostsError || "");
        error = String(s.error || "");
        notice = String(s.notice || "");
        connecting = String(s.connecting || "");
        var before = open.length;
        open = Array.isArray(s.open) ? s.open : [];
        if (open.length !== before) look_();
        var known = ((s.id || {}).recent || []).map(function (c) {
            return { id: c.id, name: c.name || c.shown, addresses: c.name ? [c.shown] : [], lastUsed: c.lastUsed, byId: true };
        });
        var served = Array.isArray(s.hosts) ? s.hosts.filter(function (h) { return h && h.id !== undefined && h.id !== ""; }) : [];
        // One computer is one card: used by its ID before and on this
        // server too, it is the server's (which needs no password).
        for (var i = 0; i < served.length; i++) {
            var called = String(served[i].lunadeskId || "");
            for (var k = known.length - 1; called !== "" && k >= 0; k--) {
                if (known[k].id !== called) continue;
                served[i].callId = called;
                served[i].lastUsed = Math.max(served[i].lastUsed || 0, known[k].lastUsed || 0);
                known.splice(k, 1);
            }
        }
        hosts = known.concat(served);
        relist();
    }

    /// For the search: "may me" finds "Máy mẹ".
    function plain(text) { return String(text).toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/\u0111/g, "d"); }
    /// The computers the tab and the search leave, in the order shown.
    function listed() {
        var q = plain(query.trim());
        var out = [];
        for (var i = 0; i < hosts.length; i++) {
            var h = hosts[i];
            if (show === "favourites" && !h.favourite) continue;
            if (show === "recent" && !(h.lastUsed > 0)) continue;
            if (activeType !== "" && typeOf(h) !== activeType) continue;
            // (Whether one called by its ID is on is not known: in neither.)
            if (state_ !== "" && (h.byId || (h.status === "Offline") !== (state_ === "off"))) continue;
            if (q !== "") {
                // An ID is found with and without its spaces.
                if (/^[\d\s]+$/.test(q) && String(h.byId ? h.id : h.lunadeskId || "").indexOf(q.replace(/\s/g, "")) >= 0) { out.push(h); continue; }
                var hay = [String(h.name || ""), String(h.id), String(h.kind || ""), String(h.via || "")].concat(Array.isArray(h.addresses) ? h.addresses : []);
                var hit = false;
                for (var k = 0; k < hay.length && !hit; k++) hit = plain(hay[k]).indexOf(q) >= 0;
                if (!hit) continue;
            }
            out.push(h);
        }
        // Recent: the one used last comes first (the server's order otherwise).
        if (order === "recent" || (show === "recent" && order === "")) out = sorted(out, function (a, b) { return (b.lastUsed || 0) - (a.lastUsed || 0); });
        else if (order === "name") out = sorted(out, byName);
        else if (order === "status") out = sorted(out, function (a, b) { return standing(a) - standing(b) || byName(a, b); });
        return out;
    }
    function byName(a, b) { return String(a.name || a.id).localeCompare(String(b.name || b.id)); }
    function standing(h) { return h.byId ? 2 : h.status === "Online" ? 0 : h.status === "Busy" ? 1 : 3; }
    /// Equal ones stay in the order they had.
    function sorted(list, compare) {
        return list.map(function (h, i) { return { h: h, i: i }; }).sort(function (a, b) { return compare(a.h, b.h) || a.i - b.i; }).map(function (e) { return e.h; });
    }

    function row(h) {
        var addresses = Array.isArray(h.addresses) ? h.addresses : [];
        return {
            hostId: String(h.id),
            name: String(h.name || h.id),
            // Whether an ID answers is known when it is called.
            byId: h.byId === true,
            // The ID of one of the server's that was used by it before.
            callId: String(h.callId || ""),
            status: h.byId ? "" : String(h.status || "Offline"),
            os: String(h.os || ""),
            address: addresses.length > 0 ? String(addresses[0]) : "",
            moreAddresses: Math.max(0, addresses.length - 1),
            favourite: !!h.favourite,
            canWake: !!h.canWake,
            kind: h.byId ? "By ID" : String(h.kind || ""),
            typeId: typeOf(h),
            picture: String((looks[h.id] || {}).picture || ""),
            screens: (looks[h.id] || {}).screens || 0,
            via: String(h.via || ""),
            canFiles: h.canFiles !== false,
            opened: open.indexOf(String(h.id)) >= 0 || (!!h.callId && open.indexOf(String(h.callId)) >= 0),
            opening: connecting !== "" && (String(h.id) === connecting || h.callId === connecting)
        };
    }

    /// Brings the cards in line with `listed()`. The same computers in the
    /// same order are changed in place, so a refresh neither moves the list
    /// nor makes its cards again.
    function relist() {
        var list = listed();
        var same = list.length === cards.count;
        for (var i = 0; same && i < list.length; i++) same = cards.get(i).hostId === String(list[i].id);
        if (same) {
            for (var j = 0; j < list.length; j++) cards.set(j, row(list[j]));
            return;
        }
        // The first card is the chosen one by itself: a computer added
        // before it (used by its ID just now) is then the first.
        var chosen = grid.currentIndex > 0 || grid.activeFocus;
        var current = chosen && grid.currentIndex >= 0 && grid.currentIndex < cards.count ? cards.get(grid.currentIndex).hostId : "";
        cards.clear();
        var at = 0;
        for (var n = 0; n < list.length; n++) {
            cards.append(row(list[n]));
            if (String(list[n].id) === current) at = n;
        }
        grid.currentIndex = cards.count > 0 ? at : -1;
        if (current === "" || at === 0) grid.positionViewAtBeginning();
    }

    function connectTo(id) {
        if (!home || connecting !== "") return;
        if (/^\d{12}$/.test(id)) { idAsked(id); return; }
        for (var i = 0; i < hosts.length; i++) {
            var h = hosts[i];
            if (String(h.id) !== id || !h.callId) continue;
            // Its window by the ID is open, or the server does not reach it:
            // by the ID it was used by before.
            if (open.indexOf(h.callId) >= 0 || (h.status === "Offline" && open.indexOf(id) < 0)) { idWanted(h.callId); return; }
        }
        home.connectTo(id);
    }
    /// The server's computer that has this ID and can be reached there, "" for none.
    function servedAs(digits) {
        for (var i = 0; i < hosts.length; i++) if (!hosts[i].byId && digits !== "" && hosts[i].lunadeskId === digits && hosts[i].status !== "Offline") return String(hosts[i].id);
        return "";
    }
    function osName(os) { return os === "windows" ? "Windows" : os === "linux" ? "Linux" : os === "macos" ? "macOS" : ""; }
    function statusColor(status) { return status === "Online" ? Theme.success : status === "Busy" ? Theme.warning : Theme.textSubtle; }
    /// The server without its scheme: "https://host:8443/" reads "host:8443".
    function serverName(address) { return address.replace(/^[a-z]+:\/\//i, "").replace(/\/+$/, ""); }

    onHomeChanged: { look_(); reload(); }
    onShowChanged: relist()
    onActiveTypeChanged: relist()
    onOrderChanged: relist()
    onState_Changed: relist()
    onQueryChanged: relist()
    Component.onCompleted: { look_(); reload(); }
    Connections {
        target: view.home
        ignoreUnknownSignals: true
        function onChanged() { view.reload(); }
    }

    // A key no card or box took: what is typed goes to the search box.
    Keys.onPressed: function (event) {
        if (search.input.activeFocus) return;
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return;
        if (event.key === Qt.Key_Escape && search.text !== "") {
            search.text = "";
            event.accepted = true;
        } else if (event.text.length === 1 && event.text.trim() !== "" && event.text.charCodeAt(0) > 32
                   && event.text.charCodeAt(0) !== 127) {
            search.input.forceActiveFocus();
            search.text += event.text;
            search.input.cursorPosition = search.text.length;
            event.accepted = true;
        }
    }

    ListModel { id: cards }

    // The picture of a card, larger, while the pointer rests on it.
    Popup {
        id: peek
        objectName: "homePeek"
        property Item of: null
        property string picture: ""
        property string name: ""
        function ask(item, source, title) { of = item; picture = source; name = title; peekSoon.restart(); }
        function leave(item) { if (of === item) { peekSoon.stop(); close(); } }
        parent: of || view
        y: of ? of.height + 8 : 0
        margins: 8
        padding: 8
        width: Math.min(416, view.width - 32)
        height: Math.round((width - 16) * (large.implicitWidth > 0 ? large.implicitHeight / large.implicitWidth : 9 / 16)) + 16
        closePolicy: Popup.NoAutoClose
        background: Rectangle { radius: Theme.radius; color: Theme.surface; border.color: Theme.borderStrong }
        contentItem: Image {
            id: large
            source: peek.picture
            cache: false
            fillMode: Image.PreserveAspectFit
            mipmap: true
            Accessible.role: Accessible.Graphic
            Accessible.name: I18n.t("The last picture of %1").arg(peek.name)
        }
    }
    Timer { id: peekSoon; interval: 350; onTriggered: if (peek.of) peek.open() }

    // ---- Which are listed, and in what order ----
    ThemedMenu {
        id: orderMenu
        component Heading: MenuItem {
            enabled: false
            contentItem: Text { text: parent.text; color: Theme.textSubtle; font.pixelSize: 12; font.weight: Font.DemiBold; verticalAlignment: Text.AlignVCenter }
        }
        component Pick: MenuItem {
            property bool on: false
            Accessible.checkable: true
            Accessible.checked: on
            contentItem: Item {
                implicitWidth: pickText.implicitWidth + 28; implicitHeight: pickText.implicitHeight
                Icon { anchors.verticalCenter: parent.verticalCenter; visible: parent.parent.on; name: "check"; size: 15; color: Theme.accentFg }
                Text { id: pickText; x: 24; anchors.verticalCenter: parent.verticalCenter; text: parent.parent.text; color: Theme.text; font.pixelSize: 14 }
            }
        }
        component State: Pick { property string value: ""; objectName: "homeState-" + (value || "all"); on: view.state_ === value; onTriggered: view.state_ = value }
        component Order: Pick { property string value: ""; objectName: "homeOrder-" + (value || "usual"); on: view.order === value; onTriggered: { view.order = value; view.looked(); } }
        Heading { text: I18n.t("Show") }
        State { value: ""; text: I18n.t("Online and offline") }
        State { value: "on"; text: I18n.t("Online only") }
        State { value: "off"; text: I18n.t("Offline only") }
        MenuSeparator {}
        Heading { text: I18n.t("Sort by") }
        Order { value: ""; text: I18n.t("Favourites first") }
        Order { value: "name"; text: I18n.t("Name") }
        Order { value: "status"; text: I18n.t("Status") }
        Order { value: "recent"; text: I18n.t("Last connected") }
    }

    // ---- What else can be done with a computer (as on the web page) ----
    function streamSettings(id, name) { hostStream.ask(id, name); }
    ThemedMenu {
        id: hostMenu
        property var of: ({})
        readonly property bool online: of.status === "Online" || of.status === "Busy"
        // The server only asks a Lunaris computer itself.
        /// Added by address, not connected yet.
        readonly property bool waits: String(of.id || "").indexOf("address:") === 0
        readonly property bool own: !of.kind && String(of.id || "").indexOf("/") < 0
        readonly property bool other: String(of.id || "").indexOf("/") > 0
        component Entry: MenuItem { height: visible ? implicitHeight : 0 }
        Entry { objectName: "hostMenuFiles"; visible: hostMenu.of.canFiles !== false; text: I18n.t("Send and receive files"); enabled: hostMenu.online && view.connecting === ""; onTriggered: if (view.home.openFiles(hostMenu.of.id)) view.filesOpened(hostMenu.of.id) }
        Entry { objectName: "hostMenuStar"; visible: view.lines && view.compact; text: hostMenu.of.favourite ? I18n.t("Remove from favourites") : I18n.t("Add to favourites"); onTriggered: view.home.setFavourite(hostMenu.of.id, !hostMenu.of.favourite) }
        Entry { objectName: "hostMenuStream"; text: I18n.t("Stream settings…"); onTriggered: view.streamSettings(hostMenu.of.id, hostMenu.of.name) }
        Entry { objectName: "hostMenuSettings"; visible: view.admin && hostMenu.own; text: I18n.t("Computer settings…"); onTriggered: hostSettings.ask(hostMenu.of.id, hostMenu.of.name) }
        Entry { objectName: "hostMenuRename"; visible: view.admin && hostMenu.own; text: I18n.t("Rename…"); onTriggered: { renamed.text = hostMenu.of.name; renamer.of = hostMenu.of.id; renamer.open(); renamed.input.forceActiveFocus(); renamed.input.selectAll(); } }
        component Care: Entry { property string what: ""; property bool offered: true; objectName: "hostMenuCare-" + what; visible: view.admin && hostMenu.own && offered; onTriggered: hostCare.ask(hostMenu.of, what) }
        Care { what: "address"; offered: String(hostMenu.of.address || "") !== ""; text: I18n.t("Edit address and password…") }
        Care { what: "update"; offered: !hostMenu.waits; text: (hostCare.st.older || []).indexOf(hostMenu.of.id) >= 0 ? I18n.t("Update the agent…") : I18n.t("Agent and updates…") }
        Care { what: "mouse"; offered: hostMenu.of.canGameMouse === true; enabled: hostMenu.online; text: I18n.t("Install the game mouse…") }
        Care { what: "restart"; offered: hostMenu.of.canRestart === true; enabled: hostMenu.online; text: I18n.t("Restart…") }
        Care { what: "key"; offered: !hostMenu.waits && !hostMenu.of.address; text: I18n.t("Reset its key…") }
        Care { what: "remove"; text: I18n.t("Remove from the server…") }
        // One of another type, reached through a Lunaris computer.
        Entry { objectName: "hostMenuEdit"; visible: view.admin && hostMenu.other; text: I18n.t("Edit computer…"); onTriggered: computerForm.ask(hostMenu.of) }
        Entry { objectName: "hostMenuDelete"; visible: view.admin && hostMenu.other; text: I18n.t("Delete from the list…"); onTriggered: hostCare.ask(hostMenu.of, "remove") }
    }
    // ---- The other ways to connect, at the arrow beside "Connect" (as on
    // the web page) ----
    ThemedMenu {
        id: waysMenu
        objectName: "waysMenu"
        property string of: ""
        property string name: ""
        property bool own: false
        property string callId: ""
        property bool offline: false
        // A press on the arrow that closed it does not open it again.
        property double closedAt: 0
        onClosed: closedAt = Date.now()
        width: 290
        component Way: MenuItem {
            id: way
            property string iconName: ""
            property string note: ""
            height: visible ? implicitHeight : 0
            topPadding: 9; bottomPadding: 9
            contentItem: RowLayout {
                spacing: 12
                Icon { Layout.leftMargin: 4; name: way.iconName; size: 18; color: Theme.text }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { Layout.fillWidth: true; text: way.text; color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
                    Text { visible: way.note !== ""; Layout.fillWidth: true; text: way.note; color: Theme.textMuted; font.pixelSize: 12; wrapMode: Text.WordWrap }
                }
            }
        }
        Way { objectName: "wayWeb"; visible: !waysMenu.offline; iconName: "globe"; text: I18n.t("Open in the browser"); onTriggered: view.openLink(view.webLink(waysMenu.of)) }
        Way { objectName: "wayApps"; visible: waysMenu.own && !waysMenu.offline; iconName: "grid"; text: I18n.t("Open an application…"); note: I18n.t("One program, its windows on their own"); onTriggered: hostApps.ask(waysMenu.of, waysMenu.name) }
        Way { objectName: "wayId"; visible: waysMenu.callId !== ""; iconName: "link"; text: I18n.t("Connect by ID"); note: I18n.t("Through Lunadesk, with its password"); onTriggered: view.idWanted(waysMenu.callId) }
    }
    function openWays(id, name, own, item) {
        waysMenu.callId = ""; waysMenu.offline = false;
        for (var i = 0; i < hosts.length; i++) if (String(hosts[i].id) === id && hosts[i].callId) { waysMenu.callId = hosts[i].callId; waysMenu.offline = hosts[i].status === "Offline"; }
        if (Date.now() - waysMenu.closedAt < 200) return;
        waysMenu.of = id; waysMenu.name = name; waysMenu.own = own;
        waysMenu.popup(item, 0, item.height + 4);
    }
    function openMenu(id, item) {
        if (admin) home.careLook();
        for (var i = 0; i < hosts.length; i++) if (String(hosts[i].id) === id) { hostMenu.of = hosts[i]; hostMenu.popup(item, 0, item.height); }
    }
    HostStream { id: hostStream; home: view.home; hosts: view.hosts; parent: Overlay.overlay }
    HostApps { id: hostApps; home: view.home; admin: view.admin; parent: Overlay.overlay }
    ComputerForm { id: computerForm; home: view.home; parent: Overlay.overlay }
    HostCare { id: hostCare; home: view.home; hosts: view.hosts; parent: Overlay.overlay }
    HostSettings { id: hostSettings; home: view.home; parent: Overlay.overlay }
    DialogFrame {
        id: renamer
        objectName: "hostRenamer"
        property string of: ""
        function keep() { view.home.hostRename(of, renamed.text); close(); }
        parent: Overlay.overlay
        width: Math.min(400, (parent ? parent.width : 400) - 32)
        contentItem: ColumnLayout {
            spacing: 14
            Text { Layout.fillWidth: true; text: I18n.t("Rename"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold }
            InputField { id: renamed; objectName: "hostRenameField"; Layout.fillWidth: true; input.maximumLength: 64; onAccepted: renamer.keep() }
            Text { Layout.fillWidth: true; text: I18n.t("Everyone who uses this server sees it. Empty: the name the computer has itself."); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                SecondaryButton { text: I18n.t("Cancel"); onClicked: renamer.close() }
                PrimaryButton { objectName: "hostRenameKeep"; text: I18n.t("Save"); onClicked: renamer.keep() }
            }
        }
    }

    component Chip: AbstractButton {
        id: chip
        property bool on: false
        property string label: ""
        property int count: 0
        /// A picture instead of the words, which are then its tip.
        property string picture: ""
        hoverEnabled: true
        ToolTip.visible: hovered && picture !== ""
        ToolTip.text: label
        ToolTip.delay: 400
        implicitHeight: 32
        leftPadding: 12; rightPadding: 10
        Accessible.name: label
        Accessible.checkable: true
        Accessible.checked: on
        background: Rectangle {
            radius: 16
            color: chip.on ? Theme.accentA(0.16) : (chip.hovered ? Theme.surface2 : "transparent")
            border.width: chip.visualFocus ? 2 : 1
            border.color: chip.visualFocus ? Theme.accent : chip.on ? Theme.accentA(0.5) : Theme.borderStrong
        }
        contentItem: Row {
            spacing: 6
            Image {
                anchors.verticalCenter: parent.verticalCenter
                visible: chip.picture !== ""
                source: chip.picture
                width: 28; height: 22
                opacity: chip.on || chip.hovered ? 1 : 0.75
                fillMode: Image.PreserveAspectFit
                smooth: true
                mipmap: true
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                visible: chip.picture === ""
                text: chip.label
                textFormat: Text.PlainText
                color: chip.on ? Theme.accentFg : Theme.text
                font.pixelSize: 13
                font.weight: chip.on ? Font.DemiBold : Font.Medium
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: chip.count
                color: chip.on ? Theme.accentFg : Theme.textSubtle
                font.pixelSize: 12
            }
        }
    }

    Rectangle { anchors.fill: parent; color: Theme.bg }

    ColumnLayout {
        id: column
        anchors.fill: parent
        spacing: 0

        // ---- The server and the account ----
        Item {
            Layout.fillWidth: true
            implicitHeight: 44
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: view.margin
                anchors.rightMargin: view.margin
                spacing: 8
                // A small window says whose computers they are instead.
                Text { visible: !view.compact || !view.signedIn; text: I18n.t("Computers"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold }
                Text {
                    objectName: "homeServer"
                    visible: view.signedIn
                    Layout.fillWidth: true
                    Layout.maximumWidth: view.compact ? Number.POSITIVE_INFINITY : Math.ceil(implicitWidth)
                    Layout.leftMargin: view.compact ? 0 : 4
                    text: view.serverName(view.server)
                    color: view.compact ? Theme.textStrong : Theme.textMuted
                    font.pixelSize: view.compact ? 15 : 13
                    elide: Text.ElideMiddle
                }
                Text {
                    objectName: "homeAccount"
                    visible: view.signedIn && text !== "" && !view.compact
                    Layout.maximumWidth: 140
                    text: view.username
                    color: Theme.text
                    font.pixelSize: 13
                    elide: Text.ElideRight
                }
                Item { visible: !view.signedIn || !view.compact; Layout.fillWidth: true }
                IconButton {
                    objectName: "homeOrder"
                    visible: view.hosts.length > 0
                    iconName: "sort"
                    iconColor: view.order !== "" || view.state_ !== "" ? Theme.accentFg : Theme.textMuted
                    tip: I18n.t("Filter and sort")
                    onClicked: orderMenu.popup(this, 0, height)
                }
                // Cards or a list.
                Rectangle {
                    visible: view.hosts.length > 0
                    implicitWidth: lookRow.implicitWidth + 4; implicitHeight: 32
                    radius: Theme.radiusSm
                    color: "transparent"
                    border.color: Theme.borderStrong
                    Accessible.role: Accessible.Grouping
                    Accessible.name: I18n.t("View")
                    Row {
                        id: lookRow
                        x: 2; y: 2
                        Repeater {
                            model: [{ id: "grid", label: "Grid" }, { id: "list", label: "List" }]
                            IconButton {
                                id: lookButton
                                required property var modelData
                                readonly property bool on: view.look === modelData.id
                                // A small window has room for the other one only.
                                visible: !view.compact || !on
                                objectName: "homeLook-" + modelData.id
                                implicitWidth: 30; implicitHeight: 28
                                iconName: modelData.id
                                iconSize: 15
                                iconColor: on ? Theme.textStrong : Theme.textMuted
                                tip: I18n.t(modelData.label)
                                Accessible.checkable: true
                                Accessible.checked: on
                                onClicked: if (!on) { view.look = modelData.id; view.looked(); }
                                background: Rectangle { radius: Theme.radiusSm; color: lookButton.on ? Theme.surface3 : lookButton.hovered ? Theme.surface2 : "transparent" }
                            }
                        }
                    }
                }
                IconButton {
                    objectName: "homeAdd"
                    visible: view.admin
                    iconName: "plus"
                    tip: I18n.t("Add computer")
                    onClicked: computerForm.ask(null)
                }
                IconButton {
                    objectName: "homeRefresh"
                    visible: view.signedIn
                    iconName: "refresh"
                    tip: I18n.t("Refresh")
                    onClicked: if (view.home) view.home.refreshHosts()
                }
                IconButton {
                    objectName: "homeSignOut"
                    visible: view.signedIn
                    iconName: "logout"
                    tip: I18n.t("Sign out")
                    onClicked: if (view.home) view.home.signOut()
                }
                SecondaryButton {
                    objectName: "homeSignIn"
                    visible: !view.signedIn
                    implicitHeight: 34
                    text: I18n.t("Sign in to a server")
                    onClicked: view.signInAsked()
                }
            }

            // Loading: a quiet line under the header; the list stays as it is.
            Item {
                objectName: "homeLoading"
                anchors.bottom: parent.bottom
                width: parent.width
                height: 2
                visible: view.hostsLoading
                clip: true
                Accessible.name: I18n.t("Loading computers…")
                Rectangle {
                    id: runner
                    width: Math.max(80, parent.width * 0.3)
                    height: parent.height
                    color: Theme.accent
                    NumberAnimation on x {
                        running: view.hostsLoading && view.visible
                        loops: Animation.Infinite
                        from: -runner.width
                        to: view.width
                        duration: 1400
                    }
                }
            }
        }

        // ---- Search, and which computers ----
        GridLayout {
            Layout.fillWidth: true
            Layout.leftMargin: view.margin
            Layout.rightMargin: view.margin
            Layout.topMargin: 2
            columns: view.width >= 640 ? 2 : 1
            columnSpacing: 12
            rowSpacing: 10
            visible: view.hosts.length > 0

            InputField {
                id: search
                objectName: "homeSearch"
                Layout.fillWidth: true
                Layout.maximumWidth: view.width >= 640 ? 380 : -1
                implicitHeight: 36
                placeholder: I18n.t("Search by name, address or ID")
                input.anchors.leftMargin: 34
                input.anchors.rightMargin: 32
                // Down from the box: into the cards.
                input.Keys.onDownPressed: grid.forceActiveFocus()
                input.Keys.onEscapePressed: function (event) {
                    if (search.text !== "") search.text = ""; else grid.forceActiveFocus();
                }
                // Enter with one computer left: that one.
                onAccepted: {
                    if (cards.count === 1 && (cards.get(0).status !== "Offline" || cards.get(0).callId !== "")) view.connectTo(cards.get(0).hostId);
                    else if (cards.count > 0) grid.forceActiveFocus();
                }
                Icon {
                    x: 10
                    anchors.verticalCenter: parent.verticalCenter
                    name: "search"; size: 15; color: Theme.textSubtle
                }
                IconButton {
                    objectName: "homeSearchClear"
                    anchors.right: parent.right
                    anchors.rightMargin: 3
                    anchors.verticalCenter: parent.verticalCenter
                    visible: search.text !== ""
                    iconName: "close"; iconSize: 14
                    tip: I18n.t("Clear search")
                    onClicked: { search.text = ""; search.input.forceActiveFocus(); }
                }
            }

            Row {
                Layout.alignment: view.width >= 640 ? Qt.AlignRight : Qt.AlignLeft
                spacing: 6
                Repeater {
                    // (The labels and counts are read in the tab, so a new
                    // count does not make the tabs again.)
                    model: [
                        { id: "all", name: "homeTabAll" },
                        { id: "favourites", name: "homeTabFavourites" },
                        { id: "recent", name: "homeTabRecent" }
                    ]
                    Chip {
                        required property var modelData
                        objectName: modelData.name
                        on: view.show === modelData.id
                        count: modelData.id === "all" ? view.hosts.length
                            : modelData.id === "favourites" ? view.favouriteCount : view.recentCount
                        label: modelData.id === "all" ? (view.compact ? I18n.t("All") : I18n.t("All computers"))
                            : modelData.id === "favourites" ? I18n.t("Favourites") : I18n.t("Recent")
                        onClicked: view.show = modelData.id
                    }
                }
            }
        }

        // ---- The types of computer, once there is more than one ----
        Flow {
            objectName: "homeTypes"
            Layout.fillWidth: true
            Layout.leftMargin: view.margin
            Layout.rightMargin: view.margin
            Layout.topMargin: 10
            spacing: 6
            visible: view.types.length > 1 || view.state_ !== ""
            Accessible.role: Accessible.Grouping
            Accessible.name: I18n.t("Type of computer")
            Repeater {
                model: view.types.length > 1 ? [{ id: "", name: "All types", count: view.hosts.length }].concat(view.types) : []
                Chip {
                    required property var modelData
                    objectName: "homeType-" + (modelData.id || "all")
                    on: view.activeType === modelData.id
                    label: I18n.t(modelData.name)
                    picture: view.pictureOf(modelData.id)
                    count: modelData.count
                    onClicked: { view.type = modelData.id; view.looked(); }
                }
            }
            // Some are left out: said here, and undone.
            Chip {
                objectName: "homeStateChip"
                visible: view.state_ !== ""
                on: true
                label: (view.state_ === "on" ? I18n.t("Online only") : I18n.t("Offline only")) + "  ✕"
                count: view.shownCount
                onClicked: view.state_ = ""
            }
        }

        // ---- A sentence about what was just asked for ----
        Rectangle {
            id: sentence
            objectName: "homeNotice"
            readonly property bool failed: view.error !== "" && !view.quiet
            readonly property color tone: failed ? Theme.danger : Theme.accentFg
            Layout.fillWidth: true
            Layout.leftMargin: view.margin
            Layout.rightMargin: view.margin
            Layout.topMargin: 12
            visible: failed || view.notice !== ""
            implicitHeight: Math.max(sentenceText.implicitHeight + 18, 40)
            radius: Theme.radius
            color: Qt.rgba(tone.r, tone.g, tone.b, 0.08)
            border.width: 1
            border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.4)
            Accessible.role: Accessible.AlertMessage
            Accessible.name: sentenceText.text
            Text {
                id: sentenceText
                objectName: "homeNoticeText"
                anchors.left: parent.left
                anchors.leftMargin: 14
                anchors.right: sentenceClose.left
                anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: I18n.tError(sentence.failed ? view.error : view.notice)
                color: sentence.failed ? Theme.danger : Theme.text
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
            IconButton {
                id: sentenceClose
                objectName: "homeNoticeClose"
                anchors.right: parent.right
                anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                implicitWidth: 30; implicitHeight: 30
                iconName: "close"; iconSize: 14
                tip: I18n.t("Dismiss")
                onClicked: if (view.home) view.home.dismiss()
            }
        }

        // ---- The list could not be loaded ----
        Rectangle {
            objectName: "homeError"
            Layout.fillWidth: true
            Layout.leftMargin: view.margin
            Layout.rightMargin: view.margin
            Layout.topMargin: 12
            visible: view.hostsError !== ""
            implicitHeight: errorRow.implicitHeight + 20
            radius: Theme.radius
            color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.08)
            border.width: 1
            border.color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.4)
            RowLayout {
                id: errorRow
                anchors.fill: parent
                anchors.margins: 10
                anchors.leftMargin: 14
                spacing: 12
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    Text {
                        Layout.fillWidth: true
                        text: I18n.t("Could not load the computers")
                        color: Theme.danger
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                    }
                    Text {
                        objectName: "homeErrorText"
                        Layout.fillWidth: true
                        text: I18n.t(view.hostsError)
                        color: Theme.danger
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                    }
                }
                SecondaryButton {
                    objectName: "homeRetry"
                    text: I18n.t("Retry")
                    enabled: !view.hostsLoading
                    onClicked: if (view.home) view.home.refreshHosts()
                }
            }
        }

        // ---- The computers ----
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: 6
            implicitHeight: !view.flat ? 0 : cards.count > 0
                ? Math.ceil(cards.count / grid.columns) * grid.cellHeight + grid.topMargin + grid.bottomMargin : empty.implicitHeight + 72

            GridView {
                id: grid
                objectName: "homeGrid"
                anchors.fill: parent
                // The cards keep half a gap around them, so the edges line
                // up with the header.
                anchors.leftMargin: view.margin - 6
                anchors.rightMargin: view.margin - 6
                readonly property int columns: view.lines ? 1 : Math.max(1, Math.floor(width / 288))
                cellWidth: Math.floor(width / columns)
                cellHeight: view.lines ? 62 : 144
                topMargin: 4
                bottomMargin: view.margin - 6
                clip: !view.flat
                interactive: !view.flat
                focus: true
                onCurrentIndexChanged: if (view.flat && activeFocus && currentItem) view.reached(currentItem.mapToItem(view, 0, 0).y, cellHeight)
                keyNavigationEnabled: true
                boundsBehavior: Flickable.StopAtBounds
                // Only the cards in view (and a row or two around) exist.
                cacheBuffer: cellHeight * 2
                model: cards
                visible: cards.count > 0
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                Accessible.role: Accessible.List
                Accessible.name: I18n.t("Computers")

                Keys.onReturnPressed: activate()
                Keys.onEnterPressed: activate()
                // Up from the first row: back to the search box.
                Keys.onUpPressed: function (event) {
                    if (currentIndex < columns) search.input.forceActiveFocus(); else event.accepted = false;
                }
                function activate() {
                    if (currentIndex < 0 || currentIndex >= cards.count) return;
                    var c = cards.get(currentIndex);
                    if (c.status !== "Offline" || c.callId !== "") view.connectTo(c.hostId);
                }

                delegate: Item {
                    id: cell
                    required property int index
                    required property string hostId
                    required property string name
                    required property string status
                    required property string os
                    required property string address
                    required property int moreAddresses
                    required property bool favourite
                    required property bool canWake
                    required property bool opening
                    required property string kind
                    required property string typeId
                    required property string picture
                    required property int screens
                    required property string via
                    required property bool canFiles
                    required property bool opened
                    required property bool byId
                    required property string callId
                    /// Its server reaches it, or its ID may.
                    readonly property bool reach: !offline || callId !== ""
                    readonly property bool offline: status === "Offline"
                    readonly property string where: address === "" ? (via !== "" ? I18n.t("Through %1").arg(via) : "")
                        : moreAddresses > 0 ? address + "  " + I18n.t("+%1 more").arg(moreAddresses) : address
                    readonly property bool current: GridView.isCurrentItem
                    width: grid.cellWidth
                    height: grid.cellHeight

                    Rectangle {
                        id: card
                        objectName: "host-" + cell.hostId
                        readonly property bool current: cell.current
                        anchors.fill: parent
                        anchors.margins: 6
                        anchors.topMargin: view.lines ? 3 : 6
                        anchors.bottomMargin: anchors.topMargin
                        radius: Theme.radius
                        color: cardMouse.containsMouse ? Theme.surface2 : Theme.surface
                        border.width: cell.current && grid.activeFocus ? 2 : 1
                        border.color: cell.current && grid.activeFocus ? Theme.accent
                                      : (cardMouse.containsMouse ? Theme.borderStrong : Theme.border)
                        Accessible.role: Accessible.ListItem
                        Accessible.name: cell.byId ? cell.name : cell.name + ", " + I18n.t(cell.status)

                        MouseArea {
                            id: cardMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onPressed: { grid.currentIndex = cell.index; grid.forceActiveFocus(); }
                            onDoubleClicked: if (cell.opened || cell.reach) view.connectTo(cell.hostId)
                        }

                        // A card: one under the other; a line: side by side.
                        GridLayout {
                            anchors.fill: parent
                            anchors.margins: view.lines ? 12 : 14
                            anchors.topMargin: view.lines ? 6 : 14
                            anchors.bottomMargin: view.lines ? 6 : 12
                            columns: view.lines ? 2 : 1
                            rowSpacing: 0
                            columnSpacing: 10

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                // The last picture seen of it, or its system's logo.
                                Rectangle {
                                    id: tile
                                    objectName: "tile-" + cell.hostId
                                    Layout.alignment: view.lines ? Qt.AlignVCenter : Qt.AlignTop
                                    implicitWidth: view.lines ? 34 : 96; implicitHeight: view.lines ? 34 : 54
                                    radius: Theme.radiusSm
                                    color: Theme.surface3
                                    OsLogo {
                                        id: system
                                        anchors.centerIn: parent
                                        visible: known && !shown.visible
                                        os: cell.os; size: view.lines ? 18 : 26
                                        color: Theme.text
                                        opacity: cell.offline ? 0.45 : 1
                                    }
                                    Icon {
                                        anchors.centerIn: parent
                                        visible: !system.known && !shown.visible
                                        name: "monitor"; size: view.lines ? 18 : 26
                                        color: Theme.text
                                        opacity: cell.offline ? 0.45 : 1
                                    }
                                    Image {
                                        id: shown
                                        objectName: "picture-" + cell.hostId
                                        anchors.fill: parent
                                        visible: status === Image.Ready
                                        source: view.lines ? "" : cell.picture
                                        // (Read at once: another one takes its place without a gap.)
                                        asynchronous: false
                                        cache: false
                                        fillMode: Image.PreserveAspectFit
                                        mipmap: true
                                        opacity: cell.offline ? 0.4 : 1
                                        Accessible.role: Accessible.Graphic
                                        Accessible.name: I18n.t("The last picture of %1").arg(cell.name)
                                    }
                                    // Its corners, round as the card's.
                                    Shape {
                                        id: corners
                                        anchors.fill: parent
                                        visible: shown.visible
                                        readonly property real r: Theme.radiusSm
                                        readonly property real w: width
                                        readonly property real h: height
                                        ShapePath {
                                            strokeColor: "transparent"
                                            strokeWidth: 0
                                            fillColor: card.color
                                            fillRule: ShapePath.OddEvenFill
                                            PathSvg {
                                                path: "M0 0H" + corners.w + "V" + corners.h + "H0Z M" + corners.r + " 0H" + (corners.w - corners.r)
                                                    + "Q" + corners.w + " 0 " + corners.w + " " + corners.r + "V" + (corners.h - corners.r)
                                                    + "Q" + corners.w + " " + corners.h + " " + (corners.w - corners.r) + " " + corners.h + "H" + corners.r
                                                    + "Q0 " + corners.h + " 0 " + (corners.h - corners.r) + "V" + corners.r + "Q0 0 " + corners.r + " 0Z"
                                            }
                                        }
                                    }
                                    HoverHandler {
                                        enabled: shown.visible
                                        onHoveredChanged: if (hovered) peek.ask(tile, cell.picture, cell.name); else peek.leave(tile)
                                    }
                                    Component.onDestruction: peek.leave(tile)
                                }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2
                                    Text {
                                        objectName: "name-" + cell.hostId
                                        Layout.fillWidth: true
                                        text: cell.name
                                        color: Theme.textStrong
                                        font.pixelSize: 15
                                        font.weight: Font.DemiBold
                                        elide: Text.ElideRight
                                    }
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 6
                                        Rectangle {
                                            visible: !cell.byId
                                            implicitWidth: 8; implicitHeight: 8; radius: 4
                                            color: view.statusColor(cell.status)
                                        }
                                        Text {
                                            objectName: "status-" + cell.hostId
                                            visible: !cell.byId
                                            text: cell.byId ? "" : I18n.t(cell.status)
                                            color: cell.offline ? Theme.textSubtle : Theme.textMuted
                                            font.pixelSize: 12
                                        }
                                        // The type, as the filter shows it; its name is the tip.
                                        Image {
                                            objectName: "type-" + cell.hostId
                                            visible: cell.kind !== "" && String(source) !== ""
                                            source: cell.kind === "" ? "" : view.pictureOf(cell.typeId)
                                            Layout.preferredWidth: 20
                                            Layout.preferredHeight: 15
                                            fillMode: Image.PreserveAspectFit
                                            smooth: true
                                            mipmap: true
                                            opacity: 0.75
                                            Accessible.role: Accessible.Graphic
                                            Accessible.name: I18n.t(cell.kind)
                                            HoverHandler { id: typeHover }
                                            ToolTip.visible: typeHover.hovered
                                            ToolTip.text: I18n.t(cell.kind)
                                            ToolTip.delay: 400
                                        }
                                        Text {
                                            // A line of a small window has no room for the system.
                                            visible: text !== "" && !(view.lines && view.compact && cell.kind === "") && view.pictureOf(cell.kind === "" ? "" : cell.typeId) === ""
                                            objectName: "kind-" + cell.hostId
                                            readonly property string what: cell.kind !== "" ? I18n.t(cell.kind) : [view.osName(cell.os),
                                                cell.screens > 1 ? I18n.t("%1 screens").arg(cell.screens) : ""].filter(function (t) { return t !== ""; }).join("  ·  ")
                                            // Shortened before the buttons beside it are pushed out.
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: Math.ceil(implicitWidth)
                                            text: cell.byId ? what : what !== "" ? "·  " + what : ""
                                            color: Theme.textSubtle
                                            font.pixelSize: 12
                                            elide: Text.ElideRight
                                        }
                                        Text {
                                            objectName: "place-" + cell.hostId
                                            visible: view.lines && text !== ""
                                            Layout.fillWidth: true
                                            text: cell.where === "" ? "" : "·  " + cell.where
                                            color: Theme.textSubtle
                                            font.pixelSize: 12
                                            elide: Text.ElideRight
                                        }
                                        Item { visible: !view.lines; Layout.fillWidth: true }
                                    }
                                    Text {
                                        objectName: "address-" + cell.hostId
                                        visible: !view.lines
                                        Layout.fillWidth: true
                                        text: cell.where || " "
                                        color: Theme.textMuted
                                        font.pixelSize: 12
                                        elide: Text.ElideRight
                                    }
                                }
                                // A name has more room with one under the other.
                                GridLayout {
                                    Layout.alignment: view.lines ? Qt.AlignVCenter : Qt.AlignTop
                                    Layout.topMargin: view.lines ? 0 : -4
                                    Layout.rightMargin: view.lines ? 0 : -6
                                    columns: view.lines ? 2 : 1
                                    columnSpacing: 10
                                    rowSpacing: 0
                                    AbstractButton {
                                        id: star
                                        // A line of a small window has it in its menu.
                                        visible: !cell.byId && !(view.lines && view.compact)
                                        objectName: "star-" + cell.hostId
                                        readonly property bool on: cell.favourite
                                        readonly property string tip: on ? I18n.t("Remove from favourites") : I18n.t("Add to favourites")
                                        Layout.alignment: Qt.AlignVCenter
                                        implicitWidth: 30; implicitHeight: 30
                                        hoverEnabled: true
                                        Accessible.name: tip
                                        ToolTip.visible: hovered
                                        ToolTip.text: tip
                                        ToolTip.delay: 400
                                        onClicked: if (view.home) view.home.setFavourite(cell.hostId, !cell.favourite)
                                        background: Rectangle {
                                            radius: Theme.radiusSm
                                            color: star.down ? Theme.surface3 : (star.hovered ? Theme.surface3 : "transparent")
                                        }
                                        contentItem: Item {
                                            // A favourite's star is filled.
                                            Shape {
                                                anchors.centerIn: parent
                                                width: 24; height: 24
                                                scale: 17 / 24
                                                layer.enabled: true
                                                layer.samples: 4
                                                ShapePath {
                                                    strokeColor: star.on ? Theme.warning : (star.hovered ? Theme.textStrong : Theme.textSubtle)
                                                    strokeWidth: 1.8
                                                    fillColor: star.on ? Theme.warning : "transparent"
                                                    capStyle: ShapePath.RoundCap
                                                    joinStyle: ShapePath.RoundJoin
                                                    PathSvg { path: "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z" }
                                                }
                                            }
                                        }
                                    }
                                    IconButton {
                                        objectName: "more-" + cell.hostId
                                        Layout.alignment: Qt.AlignVCenter
                                        Layout.leftMargin: view.lines ? -6 : 0
                                        implicitWidth: 30; implicitHeight: 30
                                        iconName: "more"
                                        tip: I18n.t("More")
                                        onClicked: if (cell.byId) view.idMenuAsked(cell.hostId, this); else view.openMenu(cell.hostId, this)
                                    }
                                }
                            }

                            Item { visible: !view.lines; Layout.fillHeight: true }

                            RowLayout {
                                Layout.fillWidth: !view.lines
                                // The buttons of the lines start at one place.
                                Layout.minimumWidth: view.lines && !view.compact ? 210 : 0
                                spacing: 8
                                RowLayout {
                                    id: connectPair
                                    // A line of one that is off has "Wake" here.
                                    visible: !(view.lines && cell.offline && cell.canWake && !cell.opened)
                                    spacing: 0
                                    PrimaryButton {
                                        objectName: "connect-" + cell.hostId
                                        implicitHeight: 32
                                        leftPadding: 16; rightPadding: ways.visible ? 13 : 16
                                        joined: ways.visible ? "right" : ""
                                        text: cell.opened ? I18n.t("Show window") : cell.opening ? I18n.t("Connecting…") : I18n.t("Connect")
                                        enabled: cell.opened || (cell.reach && view.connecting === "")
                                        onClicked: view.connectTo(cell.hostId)
                                    }
                                    PrimaryButton {
                                        id: ways
                                        objectName: "ways-" + cell.hostId
                                        readonly property bool open: waysMenu.visible && waysMenu.of === cell.hostId
                                        visible: cell.reach
                                        implicitWidth: 31; implicitHeight: 32
                                        leftPadding: 0; rightPadding: 0
                                        joined: "left"
                                        Accessible.name: I18n.t("Other ways to connect")
                                        ToolTip.visible: hovered && !open
                                        ToolTip.text: I18n.t("Other ways to connect")
                                        ToolTip.delay: 400
                                        contentItem: Item {
                                            Rectangle { width: 1; height: parent.height; color: Theme.textOnAccent; opacity: 0.35 }
                                            Icon { anchors.centerIn: parent; name: "chevronDown"; size: 15; rotation: ways.open ? 180 : 0; color: Theme.textOnAccent }
                                        }
                                        onClicked: view.openWays(cell.hostId, cell.name, !cell.byId && cell.kind === "" && cell.hostId.indexOf("/") < 0, connectPair)
                                    }
                                }
                                SecondaryButton {
                                    objectName: "files-" + cell.hostId
                                    implicitHeight: 32
                                    visible: cell.canFiles && !cell.byId && !(view.lines && (view.compact || cell.offline))
                                    text: I18n.t("Files")
                                    enabled: !cell.offline && view.connecting === ""
                                    onClicked: if (view.home && view.home.openFiles(cell.hostId)) view.filesOpened(cell.hostId)
                                }
                                Item { visible: !view.lines; Layout.fillWidth: true }
                                SecondaryButton {
                                    objectName: "wake-" + cell.hostId
                                    implicitHeight: 32
                                    visible: cell.offline && cell.canWake
                                    text: I18n.t("Wake")
                                    ToolTip.visible: hovered
                                    ToolTip.text: I18n.t("Turn this computer on (Wake-on-LAN)")
                                    ToolTip.delay: 400
                                    onClicked: if (view.home) view.home.wake(cell.hostId)
                                }
                                Item { visible: view.lines && !view.compact; Layout.fillWidth: true }
                            }
                        }
                    }
                }
            }

            // ---- Nothing to list: why, in a sentence ----
            ColumnLayout {
                id: empty
                objectName: "homeEmpty"
                // "none" | "loading" | "search" | "favourites" | "recent" | "" (cards are shown)
                readonly property string kind: cards.count > 0 ? ""
                    : view.hosts.length === 0 ? (view.hostsLoading ? "loading" : view.hostsError !== "" ? "error" : "none")
                    : view.query.trim() !== "" ? "search"
                    : view.state_ !== "" ? "state"
                    : view.activeType !== "" ? "type"
                    : view.show === "favourites" ? "favourites"
                    : view.show === "recent" ? "recent" : "none"
                readonly property string title: kind === "loading" ? I18n.t("Loading computers…")
                    : kind === "search" || kind === "type" || kind === "state" ? I18n.t("No computer matches")
                    : kind === "favourites" ? I18n.t("No favourites yet")
                    : kind === "recent" ? I18n.t("No computer used yet")
                    : kind === "none" ? I18n.t("No computers yet") : ""
                readonly property string hint: kind === "search" ? I18n.t("No computer has that in its name, address or ID.")
                    : kind === "type" ? I18n.t("No computer of this type is listed here.")
                    : kind === "state" ? (view.state_ === "on" ? I18n.t("No computer here is online.") : I18n.t("No computer here is offline."))
                    : kind === "favourites" ? I18n.t("Press the star on a computer to keep it here.")
                    : kind === "recent" ? I18n.t("The computers you connect to are listed here.")
                    : kind === "none" && !view.signedIn ? I18n.t("The computers you connect to are listed here. Does your company have its own server? Sign in to see its computers.")
                    : kind === "none" && view.admin ? I18n.t("Press + above to add one.")
                    : kind === "none" ? I18n.t("Computers are added on this server's web page; they then appear here.") : ""
                // The error has its own box above: nothing more to say here.
                visible: kind !== "" && kind !== "error"
                anchors.centerIn: parent
                anchors.verticalCenterOffset: -20
                width: Math.min(parent.width - 2 * view.margin, 380)
                spacing: 8
                Rectangle {
                    Layout.alignment: Qt.AlignHCenter
                    implicitWidth: 52; implicitHeight: 52; radius: 26
                    color: Theme.surface2
                    Icon {
                        anchors.centerIn: parent
                        size: 24
                        color: Theme.textSubtle
                        name: empty.kind === "search" ? "search" : empty.kind === "favourites" ? "star"
                              : empty.kind === "recent" ? "clock" : "monitor"
                    }
                }
                Text {
                    objectName: "homeEmptyTitle"
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    text: empty.title
                    color: Theme.textStrong
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                }
                Text {
                    objectName: "homeEmptyHint"
                    Layout.fillWidth: true
                    visible: text !== ""
                    text: empty.hint
                    color: Theme.textMuted
                    font.pixelSize: 13
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                }
                SecondaryButton {
                    objectName: "homeEmptyClear"
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: 6
                    visible: empty.kind === "search" || empty.kind === "type" || empty.kind === "state"
                    text: empty.kind === "state" ? I18n.t("Show all") : empty.kind === "type" ? I18n.t("All types") : I18n.t("Clear search")
                    onClicked: if (empty.kind === "state") view.state_ = ""; else if (empty.kind === "type") { view.type = ""; view.looked(); } else search.text = ""
                }
            }
        }
    }
}
