import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

// The window of the Lunaris agent (the tray's "Manage Lunaris Agent", the
// "Lunaris Agent" entry of the applications menu): whether the agent runs,
// its server (connect by signing in or with a join code, leave it), and its
// start with the computer. The look of the web page (Theme.qml: the same
// colours, radii and sizes as web/src/App.css). What it does is the agent's
// own commands, run by qt_app.cpp.
Window {
    id: win
    required property var agentBridge

    title: "Lunaris Agent"
    width: Math.min(900, Screen.desktopAvailableWidth - 40)
    height: Math.min(content.implicitHeight + 40, Screen.desktopAvailableHeight - 80)
    minimumWidth: 460
    // Two columns from this width on (ManageWindow's GridLayout).
    readonly property bool wide: width >= 760
    color: Theme.bg
    visible: false

    // ---- Texts (Vietnamese when the system is) ----
    readonly property bool vi: Qt.locale().name.indexOf("vi") === 0
    readonly property var viText: ({
        "Connected": "Đã kết nối",
        "Not connected": "Chưa kết nối",
        "No server": "Chưa có máy chủ",
        "Through Lunadesk, encrypted all the way to the server": "Qua Lunadesk, mã hoá tới tận máy chủ",
        "Not running": "Không chạy",
        "Server": "Máy chủ",
        "This computer is managed from": "Máy này được quản lý từ",
        "Open web page": "Mở trang web",
        "Leave server": "Rời máy chủ",
        "Remove this computer from the server.": "Gỡ máy này khỏi máy chủ.",
        "Use another server": "Dùng máy chủ khác",
        "Cancel": "Hủy",
        "Connect this computer to your Lunaris server.": "Kết nối máy này với máy chủ Lunaris của bạn.",
        "Sign in": "Đăng nhập",
        "Join code": "Mã tham gia",
        "Server address": "Địa chỉ máy chủ",
        "Username": "Tên đăng nhập",
        "Password": "Mật khẩu",
        "Two-step code": "Mã xác thực hai bước",
        "The 6 digits from your authenticator app": "6 chữ số trong ứng dụng xác thực",
        "Sign in with an administrator account of the server.": "Đăng nhập bằng tài khoản quản trị của máy chủ.",
        "Connect": "Kết nối",
        "Connecting…": "Đang kết nối…",
        "On the server's web page open \"Add computer\", copy the join code and paste it here.": "Trên trang web của máy chủ, mở \"Add computer\", sao chép mã tham gia rồi dán vào đây.",
        "Paste": "Dán",
        "Join": "Tham gia",
        "Joining…": "Đang tham gia…",
        "This is not a join code: they start with LJ1.": "Đây không phải mã tham gia: mã bắt đầu bằng LJ1.",
        "Enter the server address, your username and your password.": "Hãy nhập địa chỉ máy chủ, tên đăng nhập và mật khẩu.",
        "This account has two-step sign-in: enter its code.": "Tài khoản này bật xác thực hai bước: hãy nhập mã.",
        "Connected. This computer shows up on the server's web page in a moment.": "Đã kết nối. Máy này sẽ hiện trên trang web của máy chủ sau giây lát.",
        "Saved. The agent is connecting to the server…": "Đã lưu. Agent đang kết nối tới máy chủ…",
        "The agent has not connected to the server yet. It keeps trying.": "Agent chưa kết nối được tới máy chủ. Nó vẫn đang thử lại.",
        "This computer": "Máy này",
        "Start with the computer": "Khởi động cùng máy",
        "The agent starts by itself when you sign in to this computer.": "Agent tự chạy khi bạn đăng nhập vào máy này.",
        "The agent starts by itself when Windows starts.": "Agent tự chạy khi Windows khởi động.",
        "Agent": "Agent",
        "Version %1": "Phiên bản %1",
        "Restart": "Khởi động lại",
        "The agent is starting again.": "Agent đang khởi động lại.",
        "Leave this server?": "Rời máy chủ này?",
        "The server removes this computer from its list and nobody can connect to it through that server any more. To add it again you sign in or use a new join code. The agent's other settings stay.": "Máy chủ sẽ xóa máy này khỏi danh sách và không ai còn kết nối được vào nó qua máy chủ đó. Muốn thêm lại, bạn đăng nhập hoặc dùng mã tham gia mới. Các thiết lập khác của agent được giữ nguyên.",
        "Leave": "Rời",
        "Connected now": "Đang kết nối",
        "Nobody is connected to this computer.": "Không ai đang kết nối vào máy này.",
        "Someone (name not known)": "Một người (không rõ tên)",
        "just now": "vừa vào",
        "for %1 min": "đã %1 phút",
        "for %1 h %2 min": "đã %1 giờ %2 phút",
        "Disconnect": "Ngắt",
        "Disconnect now": "Ngắt ngay",
        "%1 was disconnected. They can connect again: to stop that, change their access on the server's web page.": "Đã ngắt %1. Người đó vẫn kết nối lại được: muốn chặn, hãy đổi quyền truy cập của họ trên trang web của máy chủ.",
        "Someone": "Một người",
        "This computer is leaving the server.": "Máy này đang rời máy chủ.",
        "Leaving the server…": "Đang rời máy chủ…",
        "Version %1 is available": "Đã có phiên bản %1",
        "This computer runs %1.": "Máy này đang chạy %1.",
        "Update now": "Cập nhật ngay",
        "Updating…": "Đang cập nhật…",
        "Downloading and checking the release, then installing it. You may be asked for an administrator's password.": "Đang tải và kiểm tra bản phát hành rồi cài đặt. Bạn có thể được hỏi mật khẩu quản trị.",
        "This agent cannot update itself the way it was installed. Get the new version from the releases page.": "Agent này không tự cập nhật được với cách nó đã được cài. Hãy tải phiên bản mới ở trang phát hành.",
        "Open the releases page": "Mở trang phát hành",
        "Version %1 is installed. The agent starts again with it within a minute.": "Đã cài phiên bản %1. Agent sẽ chạy lại với phiên bản đó trong vòng một phút.",
        "Up to date": "Mới nhất",
        "Check for updates": "Kiểm tra cập nhật",
        "Checking…": "Đang kiểm tra…",
        "Lunaris Agent %1 is available": "Đã có Lunaris Agent %1",
        "Open \"Manage Lunaris Agent\" from this icon to update.": "Mở \"Quản lý Lunaris Agent\" từ biểu tượng này để cập nhật.",
        "Remote by ID": "Remote bằng ID",
        "Let someone control this computer with its ID and password, from the Lunaris app or lunadesk.net.": "Cho người khác điều khiển máy này bằng ID và mật khẩu, từ app Lunaris hoặc lunadesk.net.",
        "Anyone with the password": "Bất kỳ ai có mật khẩu",
        "No Lunadesk account is needed: only the password protects this computer.": "Không cần tài khoản Lunadesk: chỉ có mật khẩu bảo vệ máy này.",
        "Anyone who has the ID and the password may connect now.": "Ai có ID và mật khẩu đều kết nối được.",
        "Only the Lunadesk accounts allowed here may connect now.": "Chỉ các tài khoản Lunadesk được cho phép mới kết nối được.",
        "Blocked": "Đã chặn",
        "Unblock": "Bỏ chặn",
        "The ID is not blocked any more.": "Đã bỏ chặn ID.",
        "It may not connect when either computer is behind a strict NAT (there is no relay).": "Có thể không kết nối được khi một trong hai máy nằm sau NAT chặt (không có máy chuyển tiếp).",
        "ID": "ID",
        "Copy": "Sao chép",
        "Copied": "Đã sao chép",
        "Show": "Hiện",
        "Hide": "Ẩn",
        "New password": "Mật khẩu mới",
        "Choose…": "Tự đặt…",
        "Generated": "Tự sinh",
        "Chosen by you": "Do bạn đặt",
        "At least 12 characters (spaces do not count) and hard to guess; not the ID, the computer's name or your name.": "Ít nhất 12 ký tự (không tính dấu cách) và khó đoán; không chứa ID, tên máy hay tên của bạn.",
        "the password needs at least 12 characters (spaces do not count)": "Mật khẩu cần ít nhất 12 ký tự (không tính dấu cách).",
        "the password may have at most 128 characters": "Mật khẩu dài tối đa 128 ký tự.",
        "the password must not contain this computer's ID": "Mật khẩu không được chứa ID của máy này.",
        "the password must not contain the computer's or the user's name": "Mật khẩu không được chứa tên máy hay tên người dùng.",
        "the ID password must differ from the direct-access password": "Mật khẩu ID phải khác mật khẩu truy cập trực tiếp.",
        "the password is too easy to guess: use a longer one, or `random`": "Mật khẩu quá dễ đoán: hãy dùng mật khẩu dài hơn, hoặc bấm \"Mật khẩu mới\".",
        "Save": "Lưu",
        "The old password stops working at once. Make a new one?": "Mật khẩu cũ hết hiệu lực ngay. Tạo mật khẩu mới?",
        "Make it": "Tạo",
        "Who may connect": "Ai được kết nối",
        "No account may connect yet. Allow your Lunadesk account: the link opens in your browser, where you are signed in to Lunadesk.": "Chưa tài khoản nào được kết nối. Hãy cho phép tài khoản Lunadesk của bạn: link sẽ mở trong trình duyệt, nơi bạn đã đăng nhập Lunadesk.",
        "Any signed-in Lunadesk account that knows the password may connect: only the password protects this computer.": "Mọi tài khoản Lunadesk đã đăng nhập mà biết mật khẩu đều kết nối được: chỉ có mật khẩu bảo vệ máy này.",
        "Allow my Lunadesk account": "Cho phép tài khoản Lunadesk của tôi",
        "Allow another account": "Cho phép thêm tài khoản",
        "Account %1": "Tài khoản %1",
        "Remove": "Gỡ",
        "Remove now": "Gỡ ngay",
        "The link opened in your browser. Confirm there within 10 minutes, signed in to the Lunadesk account that may connect.": "Link đã mở trong trình duyệt. Hãy xác nhận ở đó trong 10 phút, khi đang đăng nhập tài khoản Lunadesk được phép kết nối.",
        "Clipboard text": "Văn bản clipboard",
        "Copy and paste text between the two computers (from the next session).": "Sao chép và dán văn bản giữa hai máy (từ phiên sau).",
        "ID access is on.": "Đã bật remote bằng ID.",
        "ID access is off. Open sessions end within seconds.": "Đã tắt remote bằng ID. Các phiên đang mở sẽ kết thúc sau vài giây.",
        "The new password is in effect.": "Mật khẩu mới đã có hiệu lực.",
        "The account was removed. Its open session, if any, ends within seconds.": "Đã gỡ tài khoản. Phiên đang mở của tài khoản đó (nếu có) sẽ kết thúc sau vài giây.",
        "The agent does not say its ID here. Update the agent, or run `lunaris-agent id status` as administrator.": "Agent không cho biết ID ở đây. Hãy cập nhật agent, hoặc chạy `lunaris-agent id status` với quyền quản trị.",
        "Changes ask for an administrator.": "Mỗi thay đổi cần quyền quản trị."
    })
    function t(text) { return (vi && viText[text] !== undefined) ? viText[text] : text }

    // ---- State ----
    property var status: ({})
    readonly property bool running: status.running === true
    readonly property bool joined: status.joined === true
    readonly property bool leaving: status.leaving === true
    readonly property bool connected: status.connected === true
    readonly property string serverUrl: status.server ? status.server : ""
    // The server is reached through Lunadesk (lunadesk://): TLS inside the tunnel.
    readonly property bool throughLunadesk: status.through_lunadesk === true
    property bool formOpen: false          // "Use another server"
    property int way: 0                    // 0 sign in, 1 join code
    property bool codeNeeded: false
    property bool busy: false
    property string said: ""
    property bool saidBad: false
    property bool confirmLeave: false
    readonly property bool showForm: !joined || formOpen

    // ---- A newer release ----
    property var update: ({})              // what `update --check` said
    property string updateState: ""        // "", "running", "done", or why not
    property string notified: ""           // the version the tray told of
    property bool checking: false
    property string installed: ""          // the version just installed here
    readonly property bool newer: update.newer === true && update.latest !== installed
    readonly property bool canUpdate: newer && (update.how === "deb" || update.how === "windows" || update.how === "macos")
    function readUpdate() {
        var text = agentBridge.updateInfo();
        if (text !== "") { try { update = JSON.parse(text); checking = false } catch (e) {} }
        updateState = agentBridge.updateState();
        if (newer && notified !== update.latest) {
            notified = update.latest;
            // Told once at the tray; the window says it while it is open.
            if (!visible)
                agentBridge.notify(t("Lunaris Agent %1 is available").replace("%1", update.latest),
                                   t("Open \"Manage Lunaris Agent\" from this icon to update."), 8000);
        }
        if (updateState === "done") {
            // The new program is in place: this helper starts again as it.
            agentBridge.updateSeen();
            say(t("Version %1 is installed. The agent starts again with it within a minute.").replace("%1", update.latest), false);
            installed = update.latest;
            relaunch.restart();
        } else if (updateState !== "" && updateState !== "running") {
            agentBridge.updateSeen();
            say(updateState, true);
        }
    }
    // Asked a minute after the start, then looked at again and again (the
    // helper asks GitHub at most every six hours).
    Timer { interval: win.visible ? 1500 : 60000; repeat: true; running: true; triggeredOnStart: false; onTriggered: win.readUpdate() }
    Timer { id: relaunch; interval: 4000; onTriggered: agentBridge.relaunch() }

    // ---- ID access (agents that say it; none: null) ----
    property var idInfo: null
    property int idReads: 0                // looked at since the agent came
    property bool showPassword: false
    property string idPassword: ""         // only while shown
    property bool copyWanted: false        // copy the password once it comes
    property bool choosing: false
    property bool confirmNewPassword: false
    property string confirmForget: ""
    property string copiedWhat: ""
    readonly property bool idOn: idInfo !== null && idInfo.enabled === true
    function groupId(id) { return (id || "").replace(/(\d{3})(?=\d)/g, "$1 ") }
    function readId() {
        var text = agentBridge.idState();
        if (text !== "") {
            try {
                var st = JSON.parse(text);
                if (st.password !== undefined) {
                    if (copyWanted) { agentBridge.copyText(st.password); copyWanted = false; copied("password") }
                    if (showPassword) idPassword = st.password;
                    delete st.password;
                }
                idInfo = st;
            } catch (e) {}
        }
        if (!showPassword) idPassword = "";
        agentBridge.idAsk(showPassword || copyWanted);
        idReads++;
    }
    function copied(what) { copiedWhat = what; copiedEnd.restart() }
    Timer { id: copiedEnd; interval: 2000; onTriggered: win.copiedWhat = "" }
    // Quickly at first (the answer comes a moment after the question), then
    // every two seconds while the window is open.
    Timer { id: idTimer; interval: 2000; repeat: true; running: win.visible && win.running; triggeredOnStart: true
        onTriggered: win.readId() }
    function idSoon() { idQuick.count = 0; idQuick.restart() }
    Timer { id: idQuick; interval: 300; repeat: true; property int count: 0
        onTriggered: { win.readId(); if (++count >= 4) stop() } }
    onVisibleChanged: if (!visible) { idSaid = ""; showPassword = false; idPassword = ""; choosing = false; confirmNewPassword = false; confirmForget = "" }
    // What came of the last change, said in the card itself (the window's
    // message is at its top, out of sight from here).
    property string idSaid: ""
    property bool idSaidBad: false
    // The agent's own words come with "error: " in front, in English.
    function idSay(text, bad) { idSaid = t(text.replace(/^error: /, "")); idSaidBad = bad === true }
    function idChange(action, value, doneText) {
        idSay("");
        later(function () {
            var why = agentBridge.idChange(action, value || "");
            if (why !== "") idSay(why, true);
            else idSay(doneText || "", false);
            idSoon();
        });
    }

    // ---- Who is connected now (agents from 0.9.8 say it; none: null) ----
    property var people: null
    property string peopleText: ""
    property string confirmDisconnect: ""
    // Moves the "for 5 min" texts along.
    property int tick: 0
    function readPeople() {
        var text = agentBridge.people();
        if (text === peopleText) return;
        peopleText = text;
        if (text === "") { people = null; return }
        try { people = JSON.parse(text) } catch (e) { people = null }
        // Someone asked about is gone: the question goes with them.
        if (confirmDisconnect !== "" && !(people || []).some(function (p) { return p.id === confirmDisconnect }))
            confirmDisconnect = "";
    }
    Timer { interval: 1500; repeat: true; running: win.visible; triggeredOnStart: true; onTriggered: win.readPeople() }
    Timer { interval: 20000; repeat: true; running: win.visible; onTriggered: win.tick++ }
    function ago(since, tick) {
        var s = Math.max(0, Math.floor(Date.now() / 1000) - since);
        if (s < 60) return t("just now");
        var m = Math.floor(s / 60);
        if (m < 60) return t("for %1 min").replace("%1", m);
        return t("for %1 h %2 min").replace("%1", Math.floor(m / 60)).replace("%2", m % 60);
    }

    function refresh() {
        try { status = JSON.parse(agentBridge.agentStatus()) } catch (e) { status = ({}) }
        if (joining && connected) {
            joining = false; joinEnd.stop();
            say(t("Connected. This computer shows up on the server's web page in a moment."), false);
        }
    }
    // Between a server being saved and the agent, started again, reaching it
    // (it tries its encoders first): the window says "connecting", not
    // "connected" above "not connected" (2026-12-08).
    property bool joining: false
    Timer { id: joinEnd; interval: 90000
        onTriggered: { if (win.joining) { win.joining = false; win.say(win.t("The agent has not connected to the server yet. It keeps trying."), true) } } }
    function say(text, bad) { said = text; saidBad = bad === true }
    // The agent takes a moment to start again: looked at a few times more.
    function refreshSoon() { refresh(); soon.count = 0; soon.restart() }
    Timer { id: soon; interval: 2500; repeat: true; property int count: 0
        onTriggered: { win.refresh(); if (++count >= 6) stop() } }
    // While it is open, kept up to date.
    Timer { interval: 5000; repeat: true; running: win.visible && !win.busy; onTriggered: win.refresh() }

    Timer { id: checkEnd; interval: 20000; onTriggered: win.checking = false }

    function open() {
        refresh();
        idSoon();
        readUpdate();
        confirmLeave = false;
        if (!visible) place();
        show(); raise(); requestActivate();
    }
    // In the middle of the screen's free area, its title bar on the screen:
    // without a position Windows put the window's inside at the corner, the
    // title bar above the screen (2026-12-11).
    function place() {
        var left = Screen.virtualX, top = Screen.virtualY;
        // This screen (the free area is told only for all screens together).
        var w = Math.min(Screen.width, Screen.desktopAvailableWidth);
        var h = Math.min(Screen.height, Screen.desktopAvailableHeight);
        x = left + Math.max(0, Math.round((w - width) / 2));
        y = top + Math.max(40, Math.round((h - height) / 2));
    }
    // A helper started only for this window ends with it.
    onClosing: { if (!agentBridge.primary()) agentBridge.quit() }

    // Run `work` after the busy state is painted (the agent's command
    // takes a moment, and on Windows asks for an administrator).
    function later(work) { busy = true; laterTimer.work = work; laterTimer.restart() }
    Timer { id: laterTimer; interval: 60; property var work: null
        onTriggered: { var w = work; work = null; try { w() } finally { win.busy = false } } }

    function done(text) {
        formOpen = false; codeNeeded = false;
        password.text = ""; otp.text = ""; code.text = "";
        say(text, false);
        joining = true; joinEnd.restart();
        refreshSoon();
    }
    function doConnect() {
        if (address.text.trim() === "" || username.text.trim() === "" || password.text === "") {
            say(t("Enter the server address, your username and your password."), true); return;
        }
        say(t("Connecting…"), false);
        later(function () {
            var why = agentBridge.connectServer(address.text, username.text, password.text, otp.text);
            if (why === "code") {
                codeNeeded = true;
                say(t("This account has two-step sign-in: enter its code."), otp.text.trim() !== "");
                otp.forceActiveFocus();
            } else if (why !== "") say(why, true);
            else done(t("Saved. The agent is connecting to the server…"));
        });
    }
    function doJoin() {
        var text = code.text.replace(/\s+/g, "");
        if (text.indexOf("LJ1.") !== 0) { say(t("This is not a join code: they start with LJ1."), true); return }
        say(t("Joining…"), false);
        later(function () {
            var why = agentBridge.join(text);
            if (why !== "") say(why, true);
            else done(t("Saved. The agent is connecting to the server…"));
        });
    }
    function doLeave() {
        confirmLeave = false;
        say(t("Leaving the server…"), false);
        later(function () {
            var why = agentBridge.leave();
            if (why !== "") say(why, true);
            else { say(t("This computer is leaving the server."), false); refreshSoon() }
        });
    }

    // ---- Parts, as on the web page ----
    component Card: Rectangle {
        default property alias body: inner.data
        Layout.fillWidth: true
        implicitHeight: inner.implicitHeight + 32
        radius: Theme.radiusLg
        color: Theme.surface
        border.width: 1
        border.color: Theme.border
        ColumnLayout { id: inner; anchors.fill: parent; anchors.margins: 16; spacing: 12 }
    }
    component Heading: Text {
        color: Theme.textSubtle
        font.pixelSize: 11
        font.weight: Font.DemiBold
        font.capitalization: Font.AllUppercase
        font.letterSpacing: 0.6
    }
    // kind: "primary" | "secondary" | "danger"
    component Btn: Rectangle {
        id: btn
        property string label: ""
        property string kind: "secondary"
        property bool on: true
        signal clicked()
        implicitHeight: 36
        implicitWidth: btnLabel.implicitWidth + 28
        radius: Theme.radius
        opacity: on ? 1 : 0.5
        color: kind === "primary" ? (ma.containsMouse && on ? Theme.accentHover : Theme.accent)
             : kind === "danger" ? (ma.containsMouse && on ? Qt.rgba(239 / 255, 68 / 255, 68 / 255, 0.16) : "transparent")
             : (ma.containsMouse && on ? Theme.surface3 : Theme.surface2)
        border.width: kind === "primary" ? 0 : 1
        border.color: kind === "danger" ? Qt.rgba(239 / 255, 68 / 255, 68 / 255, 0.45) : Theme.borderStrong
        activeFocusOnTab: true
        Keys.onReturnPressed: if (on) clicked()
        Keys.onSpacePressed: if (on) clicked()
        Rectangle { anchors.fill: parent; anchors.margins: -3; radius: parent.radius + 3; color: "transparent"
            border.width: 2; border.color: Theme.accentA(0.6); visible: btn.activeFocus }
        Text { id: btnLabel; anchors.centerIn: parent; text: btn.label; font.pixelSize: 13; font.weight: Font.DemiBold
            color: btn.kind === "primary" ? Theme.textOnAccent : btn.kind === "danger" ? Theme.danger : Theme.textStrong }
        MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; enabled: btn.on
            cursorShape: Qt.PointingHandCursor; onClicked: btn.clicked() }
    }
    // A value to give (the ID, the password): large, in its own box, with
    // its buttons inside.
    component ValueBox: Rectangle {
        default property alias content: valueRow.data
        Layout.fillWidth: true
        implicitHeight: Math.max(52, valueRow.implicitHeight + 16)
        radius: Theme.radius
        color: Theme.surface2
        border.width: 1
        border.color: Theme.border
        RowLayout { id: valueRow; anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 8; spacing: 2 }
    }
    // A button that is only an icon (copy, eye, eye-off, check), its name
    // in a tooltip.
    component IconBtn: Rectangle {
        id: ib
        property string icon: "copy"
        property string tip: ""
        signal clicked()
        implicitWidth: 34
        implicitHeight: 34
        radius: Theme.radiusSm
        color: ibMa.containsMouse ? Theme.surface3 : "transparent"
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: tip
        Keys.onReturnPressed: clicked()
        Keys.onSpacePressed: clicked()
        readonly property color ink: icon === "check" ? Theme.textStrong : ibMa.containsMouse ? Theme.textStrong : Theme.textMuted
        onInkChanged: glyph.requestPaint()
        onIconChanged: glyph.requestPaint()
        Rectangle { anchors.fill: parent; anchors.margins: -2; radius: parent.radius + 2; color: "transparent"
            border.width: 2; border.color: Theme.accentA(0.6); visible: ib.activeFocus }
        Canvas {
            id: glyph
            anchors.centerIn: parent
            width: 18; height: 18
            onPaint: {
                var c = getContext("2d");
                c.reset();
                c.scale(width / 24, height / 24);
                c.strokeStyle = ib.ink;
                c.lineWidth = 2;
                c.lineCap = "round";
                c.lineJoin = "round";
                function rr(x, y, w, h, r) {
                    c.beginPath();
                    c.moveTo(x + r, y); c.lineTo(x + w - r, y); c.arcTo(x + w, y, x + w, y + r, r);
                    c.lineTo(x + w, y + h - r); c.arcTo(x + w, y + h, x + w - r, y + h, r);
                    c.lineTo(x + r, y + h); c.arcTo(x, y + h, x, y + h - r, r);
                    c.lineTo(x, y + r); c.arcTo(x, y, x + r, y, r);
                    c.closePath(); c.stroke();
                }
                if (ib.icon === "copy") {
                    rr(9, 9, 11, 11, 2);
                    c.beginPath(); c.moveTo(5, 15); c.lineTo(5, 6); c.arcTo(5, 4, 7, 4, 2); c.lineTo(15, 4); c.stroke();
                } else if (ib.icon === "check") {
                    c.beginPath(); c.moveTo(5, 12.5); c.lineTo(10, 17.5); c.lineTo(19.5, 7); c.stroke();
                } else {
                    c.beginPath(); c.moveTo(2, 12); c.quadraticCurveTo(12, 1, 22, 12); c.quadraticCurveTo(12, 23, 2, 12); c.stroke();
                    c.beginPath(); c.arc(12, 12, 3, 0, Math.PI * 2); c.stroke();
                    if (ib.icon === "eye-off") { c.beginPath(); c.moveTo(4, 20); c.lineTo(20, 4); c.stroke(); }
                }
            }
        }
        ToolTip.visible: ibMa.containsMouse && tip !== ""
        ToolTip.text: tip
        ToolTip.delay: 400
        MouseArea { id: ibMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ib.clicked() }
    }
    // The web page's switch.
    component Toggle: Rectangle {
        id: sw
        property bool checked: false
        property bool known: true
        signal flipped()
        implicitWidth: 40; implicitHeight: 22; radius: 11
        opacity: known && !win.busy ? 1 : 0.5
        color: checked ? Theme.accent : Theme.surface3
        border.width: 1
        border.color: checked ? Theme.accent : Theme.borderStrong
        activeFocusOnTab: true
        Keys.onSpacePressed: if (known && !win.busy) flipped()
        Rectangle { width: 16; height: 16; radius: 8; y: 3; x: sw.checked ? 21 : 3; color: "#ffffff"
            Behavior on x { NumberAnimation { duration: 120 } } }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: if (sw.known && !win.busy) sw.flipped() }
    }
    component Field: ColumnLayout {
        property alias text: input.text
        property alias placeholder: input.placeholderText
        property alias echoMode: input.echoMode
        property alias input: input
        property string label: ""
        signal accepted()
        function forceActiveFocus() { input.forceActiveFocus() }
        Layout.fillWidth: true
        spacing: 6
        Text { text: parent.label; color: Theme.text; font.pixelSize: 12; font.weight: Font.Medium }
        TextField {
            id: input
            Layout.fillWidth: true
            implicitHeight: 38
            leftPadding: 12; rightPadding: 12
            color: Theme.textStrong
            placeholderTextColor: Theme.textSubtle
            selectionColor: Theme.accent
            selectedTextColor: Theme.textOnAccent
            font.pixelSize: 13
            selectByMouse: true
            onAccepted: parent.accepted()
            background: Rectangle {
                radius: Theme.radius
                color: Theme.surface2
                border.width: input.activeFocus ? 2 : 1
                border.color: input.activeFocus ? Theme.accent : Theme.borderStrong
            }
        }
    }

    Flickable {
        anchors.fill: parent
        contentHeight: content.implicitHeight + 40
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ColumnLayout {
            id: content
            x: 20; y: 20
            width: win.width - 40
            spacing: 14

            // The agent and its state.
            RowLayout {
                Layout.fillWidth: true
                spacing: 12
                Rectangle {
                    Layout.preferredWidth: 40; Layout.preferredHeight: 40; radius: 10
                    color: Theme.surface2; border.width: 1; border.color: Theme.border
                    MonoMark { anchors.centerIn: parent }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { text: "Lunaris Agent"; color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.DemiBold }
                    Text { text: status.name ? status.name : ""; visible: text !== ""; color: Theme.textMuted; font.pixelSize: 12 }
                }
                Item { Layout.fillWidth: true }
                Rectangle {
                    readonly property color tone: !win.running ? Theme.textSubtle
                        : !win.joined ? Theme.warning : win.connected ? Theme.success : Theme.warning
                    implicitHeight: 26
                    implicitWidth: pillRow.implicitWidth + 20
                    radius: 13
                    color: Qt.rgba(tone.r, tone.g, tone.b, 0.12)
                    border.width: 1
                    border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.35)
                    Row { id: pillRow; anchors.centerIn: parent; spacing: 6
                        Rectangle { width: 7; height: 7; radius: 4; color: parent.parent.tone; anchors.verticalCenter: parent.verticalCenter }
                        Text { color: parent.parent.tone; font.pixelSize: 12; font.weight: Font.DemiBold
                            text: !win.running ? win.t("Not running") : !win.joined ? win.t("No server")
                                : win.connected ? win.t("Connected") : win.joining ? win.t("Connecting…") : win.t("Not connected") }
                    }
                }
            }

            // What came of the last thing asked.
            Rectangle {
                Layout.fillWidth: true
                visible: win.said !== ""
                implicitHeight: saidText.implicitHeight + 20
                radius: Theme.radius
                readonly property color tone: win.saidBad ? Theme.danger : Theme.success
                color: Qt.rgba(tone.r, tone.g, tone.b, 0.10)
                border.width: 1
                border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.35)
                Text { id: saidText; anchors.fill: parent; anchors.margins: 10; text: win.said; wrapMode: Text.WordWrap
                    color: win.saidBad ? "#fca5a5" : "#86efac"; font.pixelSize: 12 }
            }

            // A newer release.
            Rectangle {
                Layout.fillWidth: true
                visible: win.newer || win.updateState === "running"
                implicitHeight: updateCol.implicitHeight + 28
                radius: Theme.radiusLg
                color: Theme.accentA(0.10)
                border.width: 1
                border.color: Theme.accentA(0.40)
                ColumnLayout { id: updateCol; anchors.fill: parent; anchors.margins: 14; spacing: 10
                    RowLayout { Layout.fillWidth: true; spacing: 12
                        ColumnLayout { Layout.fillWidth: true; spacing: 2
                            Text { text: win.t("Version %1 is available").replace("%1", win.update.latest ? win.update.latest : "")
                                color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.DemiBold }
                            Text { text: win.t("This computer runs %1.").replace("%1", win.update.current ? win.update.current : "")
                                color: Theme.textMuted; font.pixelSize: 12 }
                        }
                        Item { Layout.fillWidth: true }
                        Btn { visible: win.canUpdate; kind: "primary"; on: win.updateState !== "running" && !win.busy
                            label: win.updateState === "running" ? win.t("Updating…") : win.t("Update now")
                            onClicked: { win.say(""); agentBridge.updateStart(); win.updateState = "running" } }
                        Btn { visible: !win.canUpdate; label: win.t("Open the releases page")
                            onClicked: agentBridge.openUrl(win.update.page ? win.update.page : "https://github.com/collyn/lunaris/releases/latest") }
                    }
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                        visible: win.updateState === "running" || !win.canUpdate
                        text: win.updateState === "running"
                            ? win.t("Downloading and checking the release, then installing it. You may be asked for an administrator's password.")
                            : win.t("This agent cannot update itself the way it was installed. Get the new version from the releases page.") }
                }
            }

            // Two columns when there is room: the ID to give on the left
            // (what the person here reads out), the server and this
            // computer on the right; one column in a narrow window.
            GridLayout {
                Layout.fillWidth: true
                // Both cards on the left need a running agent.
                columns: win.wide && win.running ? 2 : 1
                columnSpacing: 14
                rowSpacing: 14

                ColumnLayout {
                    visible: win.running
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    spacing: 14
                    // Remote by ID (Lunadesk): the ID and password to give, who may
                    // connect, and the switches.
                    Card {
                        // Not said by the agent after a few questions: an older one.
                        visible: win.running && (win.idInfo !== null || win.idReads >= 4)
                        RowLayout { Layout.fillWidth: true; spacing: 12
                            Heading { text: win.t("Remote by ID"); Layout.fillWidth: true }
                            Toggle { visible: win.idInfo !== null; checked: win.idOn
                                onFlipped: win.idChange(win.idOn ? "off" : "on", "",
                                    win.idOn ? win.t("ID access is off. Open sessions end within seconds.") : win.t("ID access is on.")) }
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            visible: win.idSaid !== ""
                            implicitHeight: idSaidText.implicitHeight + 16
                            radius: Theme.radius
                            readonly property color tone: win.idSaidBad ? Theme.danger : Theme.success
                            color: Qt.rgba(tone.r, tone.g, tone.b, 0.10)
                            border.width: 1
                            border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.35)
                            Text { id: idSaidText; anchors.fill: parent; anchors.margins: 8; text: win.idSaid; wrapMode: Text.WordWrap
                                color: win.idSaidBad ? "#fca5a5" : "#86efac"; font.pixelSize: 12 }
                        }
                        Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                            visible: win.idInfo === null
                            text: win.t("The agent does not say its ID here. Update the agent, or run `lunaris-agent id status` as administrator.") }
                        Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                            visible: win.idInfo !== null && !win.idOn
                            text: win.t("Let someone control this computer with its ID and password, from the Lunaris app or lunadesk.net.") }

                        // The ID and the password.
                        Text { visible: win.idOn && win.idInfo.id !== ""; text: win.t("ID"); color: Theme.textMuted; font.pixelSize: 12 }
                        ValueBox {
                            visible: win.idOn && win.idInfo.id !== ""
                            TextEdit { Layout.fillWidth: true; text: win.idOn ? win.groupId(win.idInfo.id) : ""; readOnly: true; selectByMouse: true
                                color: Theme.textStrong; font.pixelSize: 22; font.weight: Font.DemiBold; font.family: "monospace" }
                            IconBtn { icon: win.copiedWhat === "id" ? "check" : "copy"
                                tip: win.copiedWhat === "id" ? win.t("Copied") : win.t("Copy")
                                onClicked: { agentBridge.copyText(win.groupId(win.idInfo.id)); win.copied("id") } }
                        }
                        Text { visible: win.idOn && win.idInfo.id !== ""; color: Theme.textMuted; font.pixelSize: 12
                            text: win.t("Password") + (win.idOn ? " · " + (win.idInfo.chosen ? win.t("Chosen by you") : win.t("Generated")) : "") }
                        ValueBox {
                            visible: win.idOn && win.idInfo.id !== ""
                            TextEdit { Layout.fillWidth: true; readOnly: true; selectByMouse: true; wrapMode: TextEdit.WrapAnywhere
                                text: win.showPassword && win.idPassword !== "" ? win.idPassword : "••••••••••••"
                                color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; font.family: "monospace" }
                            IconBtn { icon: win.showPassword ? "eye-off" : "eye"
                                tip: win.showPassword ? win.t("Hide") : win.t("Show")
                                onClicked: { win.showPassword = !win.showPassword; if (!win.showPassword) win.idPassword = ""; win.idSoon() } }
                            IconBtn { icon: win.copiedWhat === "password" ? "check" : "copy"
                                tip: win.copiedWhat === "password" ? win.t("Copied") : win.t("Copy")
                                onClicked: { win.copyWanted = true; win.idSoon() } }
                        }
                        // A new password: made, or chosen here; asked once more.
                        RowLayout { Layout.fillWidth: true; spacing: 8
                            visible: win.idOn && !win.choosing && !win.confirmNewPassword
                            Btn { label: win.t("New password"); on: !win.busy; onClicked: win.confirmNewPassword = true }
                            Btn { label: win.t("Choose…"); on: !win.busy; onClicked: { win.choosing = true; chosenPassword.text = ""; chosenPassword.forceActiveFocus() } }
                            Item { Layout.fillWidth: true }
                        }
                        RowLayout { Layout.fillWidth: true; spacing: 8; visible: win.confirmNewPassword
                            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                                text: win.t("The old password stops working at once. Make a new one?") }
                            Btn { label: win.t("Cancel"); onClicked: win.confirmNewPassword = false }
                            Btn { label: win.t("Make it"); kind: "primary"; on: !win.busy
                                onClicked: { win.confirmNewPassword = false; win.idChange("password-random", "", win.t("The new password is in effect.")) } }
                        }
                        ColumnLayout { Layout.fillWidth: true; spacing: 8; visible: win.choosing
                            Field { id: chosenPassword; label: win.t("New password"); echoMode: TextInput.Password
                                onAccepted: saveChosen.clicked() }
                            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textSubtle; font.pixelSize: 11
                                text: win.t("At least 12 characters (spaces do not count) and hard to guess; not the ID, the computer's name or your name.") }
                            RowLayout { Layout.fillWidth: true; spacing: 8
                                Item { Layout.fillWidth: true }
                                Btn { label: win.t("Cancel"); onClicked: { win.choosing = false; chosenPassword.text = "" } }
                                Btn { id: saveChosen; label: win.t("Save"); kind: "primary"; on: !win.busy && chosenPassword.text !== ""
                                    onClicked: {
                                        var chosen = chosenPassword.text;
                                        win.later(function () {
                                            var why = agentBridge.idChange("password", chosen);
                                            if (why !== "") { win.idSay(why, true); return }
                                            chosenPassword.text = ""; win.choosing = false;
                                            win.idSay(win.t("The new password is in effect."), false); win.idSoon();
                                        });
                                    } }
                            }
                        }

                        // Who may connect.
                        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border; visible: win.idOn }
                        Text { visible: win.idOn; text: win.t("Who may connect"); color: Theme.textStrong; font.pixelSize: 13; font.weight: Font.Medium }
                        RowLayout { Layout.fillWidth: true; spacing: 12; visible: win.idOn && win.idInfo.guests !== undefined
                            ColumnLayout { Layout.fillWidth: true; spacing: 2
                                Text { text: win.t("Anyone with the password"); color: Theme.textStrong; font.pixelSize: 13 }
                                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                                    text: win.t("No Lunadesk account is needed: only the password protects this computer.") }
                            }
                            Toggle { checked: win.idOn && win.idInfo.guests === true
                                onFlipped: win.idChange(win.idInfo.guests ? "guests-off" : "guests-on", "",
                                    win.idInfo.guests ? win.t("Only the Lunadesk accounts allowed here may connect now.") : win.t("Anyone who has the ID and the password may connect now.")) }
                        }
                        Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; font.pixelSize: 12
                            visible: win.idOn && win.idInfo.guests !== true && (win.idInfo.any_account || win.idInfo.accounts.length === 0)
                            color: win.idInfo !== null && win.idInfo.any_account ? Theme.warning : Theme.textMuted
                            text: win.idInfo !== null && win.idInfo.any_account
                                ? win.t("Any signed-in Lunadesk account that knows the password may connect: only the password protects this computer.")
                                : win.t("No account may connect yet. Allow your Lunadesk account: the link opens in your browser, where you are signed in to Lunadesk.") }
                        Repeater {
                            model: win.idOn ? win.idInfo.accounts : []
                            delegate: RowLayout {
                                id: account
                                required property string modelData
                                readonly property bool asked: win.confirmForget === modelData
                                Layout.fillWidth: true
                                spacing: 10
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; font.family: "monospace"
                                    text: win.t("Account %1").replace("%1", account.modelData); color: Theme.textStrong; font.pixelSize: 13 }
                                Btn { visible: account.asked; label: win.t("Cancel"); onClicked: win.confirmForget = "" }
                                Btn { kind: "danger"; on: !win.busy; label: account.asked ? win.t("Remove now") : win.t("Remove")
                                    onClicked: {
                                        if (!account.asked) { win.confirmForget = account.modelData; return }
                                        win.confirmForget = "";
                                        win.idChange("forget", account.modelData, win.t("The account was removed. Its open session, if any, ends within seconds."));
                                    } }
                            }
                        }
                        RowLayout { Layout.fillWidth: true; spacing: 8; visible: win.idOn
                            Btn { label: win.idOn && win.idInfo.accounts.length === 0 ? win.t("Allow my Lunadesk account") : win.t("Allow another account")
                                kind: win.idOn && win.idInfo.accounts.length === 0 && !win.idInfo.any_account && win.idInfo.guests !== true ? "primary" : "secondary"; on: !win.busy
                                onClicked: win.idChange("claim", "", win.t("The link opened in your browser. Confirm there within 10 minutes, signed in to the Lunadesk account that may connect.")) }
                            Item { Layout.fillWidth: true }
                        }

                        // The IDs never let in.
                        Text { visible: win.idOn && (win.idInfo.blocked || []).length > 0; text: win.t("Blocked"); color: Theme.textStrong; font.pixelSize: 13; font.weight: Font.Medium }
                        Repeater {
                            model: win.idOn ? (win.idInfo.blocked || []) : []
                            delegate: RowLayout {
                                id: blockedRow
                                required property string modelData
                                Layout.fillWidth: true
                                spacing: 10
                                Text { Layout.fillWidth: true; font.family: "monospace"; text: win.groupId(blockedRow.modelData); color: Theme.textStrong; font.pixelSize: 13 }
                                Btn { on: !win.busy; label: win.t("Unblock"); onClicked: win.idChange("unblock", blockedRow.modelData, win.t("The ID is not blocked any more.")) }
                            }
                        }

                        // Clipboard text.
                        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border; visible: win.idOn }
                        RowLayout { Layout.fillWidth: true; spacing: 12; visible: win.idOn
                            ColumnLayout { Layout.fillWidth: true; spacing: 2
                                Text { text: win.t("Clipboard text"); color: Theme.textStrong; font.pixelSize: 13; font.weight: Font.Medium }
                                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                                    text: win.t("Copy and paste text between the two computers (from the next session).") }
                            }
                            Toggle { checked: win.idOn && win.idInfo.clipboard
                                onFlipped: win.idChange(win.idInfo.clipboard ? "clipboard-off" : "clipboard-on", "", "") }
                        }
                        Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textSubtle; font.pixelSize: 11
                            visible: win.idInfo !== null
                            text: win.t("It may not connect when either computer is behind a strict NAT (there is no relay).")
                                + (Qt.platform.os === "windows" ? " " + win.t("Changes ask for an administrator.") : "") }
                    }

                    // Who is connected now, each can be disconnected.
                    Card {
                        visible: win.running && win.people !== null
                        Heading { text: win.t("Connected now") }
                        Text { visible: (win.people || []).length === 0; text: win.t("Nobody is connected to this computer.")
                            color: Theme.textMuted; font.pixelSize: 12 }
                        Repeater {
                            model: win.people || []
                            delegate: RowLayout {
                                id: person
                                required property var modelData
                                readonly property string shownName: modelData.name !== "" ? modelData.name : win.t("Someone (name not known)")
                                readonly property bool asked: win.confirmDisconnect === modelData.id
                                Layout.fillWidth: true
                                spacing: 10
                                Rectangle { width: 8; height: 8; radius: 4; color: Theme.success; Layout.alignment: Qt.AlignVCenter }
                                ColumnLayout { Layout.fillWidth: true; spacing: 2
                                    Text { Layout.fillWidth: true; elide: Text.ElideRight; text: person.shownName
                                        color: Theme.textStrong; font.pixelSize: 13; font.weight: Font.Medium }
                                    Text { text: win.ago(person.modelData.since, win.tick); color: Theme.textMuted; font.pixelSize: 12 }
                                }
                                Btn { visible: person.asked; label: win.t("Cancel"); onClicked: win.confirmDisconnect = "" }
                                Btn { kind: "danger"; label: person.asked ? win.t("Disconnect now") : win.t("Disconnect")
                                    onClicked: {
                                        if (!person.asked) { win.confirmDisconnect = person.modelData.id; return }
                                        agentBridge.disconnectViewer(person.modelData.id);
                                        win.confirmDisconnect = "";
                                        var name = person.modelData.name !== "" ? person.modelData.name : win.t("Someone");
                                        win.say(win.t("%1 was disconnected. They can connect again: to stop that, change their access on the server's web page.").replace("%1", name), false);
                                    } }
                            }
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    spacing: 14
                    // The server.
                    Card {
                        Heading { text: win.t("Server") }

                        // The one it is on.
                        ColumnLayout {
                            Layout.fillWidth: true
                            visible: win.joined
                            spacing: 10
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2
                                Text { text: win.leaving ? win.t("Leaving the server…") : win.t("This computer is managed from"); color: Theme.textMuted; font.pixelSize: 12 }
                                Text { Layout.fillWidth: true; text: win.serverUrl; visible: text !== ""; elide: Text.ElideMiddle
                                    color: Theme.textStrong; font.pixelSize: 15; font.weight: Font.DemiBold }
                                Text { Layout.fillWidth: true; visible: win.throughLunadesk && win.serverUrl !== ""; wrapMode: Text.WordWrap
                                    text: win.t("Through Lunadesk, encrypted all the way to the server"); color: Theme.textMuted; font.pixelSize: 12 }
                            }
                            // Asked once more before it leaves.
                            Rectangle {
                                Layout.fillWidth: true
                                visible: win.confirmLeave
                                implicitHeight: confirmCol.implicitHeight + 24
                                radius: Theme.radius
                                color: Qt.rgba(239 / 255, 68 / 255, 68 / 255, 0.08)
                                border.width: 1
                                border.color: Qt.rgba(239 / 255, 68 / 255, 68 / 255, 0.35)
                                ColumnLayout { id: confirmCol; anchors.fill: parent; anchors.margins: 12; spacing: 10
                                    Text { text: win.t("Leave this server?"); color: Theme.textStrong; font.pixelSize: 13; font.weight: Font.DemiBold }
                                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                                        text: win.t("The server removes this computer from its list and nobody can connect to it through that server any more. To add it again you sign in or use a new join code. The agent's other settings stay.") }
                                    RowLayout { Layout.fillWidth: true; spacing: 8
                                        Item { Layout.fillWidth: true }
                                        Btn { label: win.t("Cancel"); onClicked: win.confirmLeave = false }
                                        Btn { label: win.t("Leave"); kind: "danger"; on: !win.busy; onClicked: win.doLeave() }
                                    }
                                }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                visible: !win.confirmLeave && !win.leaving
                                spacing: 8
                                Btn { label: win.t("Open web page"); visible: win.serverUrl !== ""; onClicked: agentBridge.openUrl(win.serverUrl) }
                                Btn { label: win.formOpen ? win.t("Cancel") : win.t("Use another server"); onClicked: { win.formOpen = !win.formOpen; win.say("") } }
                                Item { Layout.fillWidth: true }
                            }
                            // Apart from the others, and asked about once more.
                            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border; visible: !win.confirmLeave && !win.leaving && !win.formOpen }
                            RowLayout {
                                Layout.fillWidth: true
                                visible: !win.confirmLeave && !win.leaving && !win.formOpen
                                spacing: 12
                                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                                    text: win.t("Remove this computer from the server.") }
                                Btn { label: win.t("Leave server"); kind: "danger"; on: !win.busy; onClicked: win.confirmLeave = true }
                            }
                        }

                        Text { Layout.fillWidth: true; visible: !win.joined; wrapMode: Text.WordWrap
                            text: win.t("Connect this computer to your Lunaris server."); color: Theme.textMuted; font.pixelSize: 13 }

                        // Connecting to one: by signing in, or with a join code.
                        ColumnLayout {
                            Layout.fillWidth: true
                            visible: win.showForm && !win.leaving
                            spacing: 12

                            // The two ways (the web page's segmented control).
                            Rectangle {
                                Layout.fillWidth: true
                                implicitHeight: 36
                                radius: Theme.radius
                                color: Theme.surface2
                                border.width: 1
                                border.color: Theme.border
                                Row {
                                    anchors.fill: parent; anchors.margins: 3
                                    Repeater {
                                        model: [win.t("Sign in"), win.t("Join code")]
                                        Rectangle {
                                            required property int index
                                            required property string modelData
                                            width: parent.width / 2; height: parent.height
                                            radius: Theme.radiusSm + 1
                                            color: win.way === index ? Theme.surface3 : "transparent"
                                            border.width: win.way === index ? 1 : 0
                                            border.color: Theme.borderStrong
                                            Text { anchors.centerIn: parent; text: parent.modelData; font.pixelSize: 13; font.weight: Font.DemiBold
                                                color: win.way === parent.index ? Theme.textStrong : Theme.textMuted }
                                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                                onClicked: { win.way = parent.index; win.say("") } }
                                        }
                                    }
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                visible: win.way === 0
                                spacing: 12
                                Field { id: address; label: win.t("Server address"); placeholder: "192.168.1.5:8443 · lunaris.example.com · name.lunadesk.link"
                                    input.inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase; onAccepted: username.forceActiveFocus() }
                                Field { id: username; label: win.t("Username"); input.inputMethodHints: Qt.ImhNoAutoUppercase; onAccepted: password.forceActiveFocus() }
                                Field { id: password; label: win.t("Password"); echoMode: TextInput.Password; onAccepted: win.doConnect() }
                                Field { id: otp; label: win.t("Two-step code"); visible: win.codeNeeded
                                    placeholder: win.t("The 6 digits from your authenticator app"); onAccepted: win.doConnect() }
                                RowLayout { Layout.fillWidth: true; spacing: 10
                                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textSubtle; font.pixelSize: 11
                                        text: win.t("Sign in with an administrator account of the server.") }
                                    Btn { label: win.busy ? win.t("Connecting…") : win.t("Connect"); kind: "primary"; on: !win.busy; onClicked: win.doConnect() }
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                visible: win.way === 1
                                spacing: 10
                                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                                    text: win.t("On the server's web page open \"Add computer\", copy the join code and paste it here.") }
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: 84
                                    radius: Theme.radius
                                    color: Theme.surface2
                                    border.width: code.activeFocus ? 2 : 1
                                    border.color: code.activeFocus ? Theme.accent : Theme.borderStrong
                                    ScrollView { anchors.fill: parent; anchors.margins: 2
                                        TextArea { id: code; wrapMode: TextEdit.WrapAnywhere; color: Theme.textStrong; selectByMouse: true
                                            placeholderText: "LJ1.…"; placeholderTextColor: Theme.textSubtle
                                            font.family: "monospace"; font.pixelSize: 12; background: null
                                            selectionColor: Theme.accent; selectedTextColor: Theme.textOnAccent } }
                                }
                                RowLayout { Layout.fillWidth: true; spacing: 8
                                    Btn { label: win.t("Paste"); onClicked: code.text = agentBridge.clipboard() }
                                    Item { Layout.fillWidth: true }
                                    Btn { label: win.busy ? win.t("Joining…") : win.t("Join"); kind: "primary"
                                        on: !win.busy && code.text.trim() !== ""; onClicked: win.doJoin() }
                                }
                            }
                        }
                    }

                    // The agent on this computer.
                    Card {
                        Heading { text: win.t("This computer") }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12
                            ColumnLayout { Layout.fillWidth: true; spacing: 2
                                Text { text: win.t("Start with the computer"); color: Theme.textStrong; font.pixelSize: 13; font.weight: Font.Medium }
                                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.textMuted; font.pixelSize: 12
                                    text: Qt.platform.os === "windows" ? win.t("The agent starts by itself when Windows starts.")
                                                                       : win.t("The agent starts by itself when you sign in to this computer.") }
                            }
                            // The web page's switch.
                            Rectangle {
                                id: toggle
                                readonly property bool known: win.status.autostart === true || win.status.autostart === false
                                readonly property bool checked: win.status.autostart === true
                                implicitWidth: 40; implicitHeight: 22; radius: 11
                                opacity: known && !win.busy ? 1 : 0.5
                                color: checked ? Theme.accent : Theme.surface3
                                border.width: 1
                                border.color: checked ? Theme.accent : Theme.borderStrong
                                activeFocusOnTab: true
                                Keys.onSpacePressed: flip()
                                function flip() {
                                    if (!known || win.busy) return;
                                    var on = !checked;
                                    win.later(function () { var why = agentBridge.setAutostart(on); win.say(why, true); win.refresh() });
                                }
                                Rectangle { width: 16; height: 16; radius: 8; y: 3; x: toggle.checked ? 21 : 3; color: "#ffffff"
                                    Behavior on x { NumberAnimation { duration: 120 } } }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: toggle.flip() }
                            }
                        }
                        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.border }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            ColumnLayout { spacing: 2
                                Text { text: win.t("Agent"); color: Theme.textStrong; font.pixelSize: 13; font.weight: Font.Medium }
                                Row { spacing: 6
                                    Text { color: Theme.textMuted; font.pixelSize: 12
                                        text: win.t("Version %1").replace("%1", win.status.running_version ? win.status.running_version : (win.status.version ? win.status.version : "?")) }
                                    Text { visible: !win.newer && win.update.latest !== undefined && !win.checking; text: "· " + win.t("Up to date")
                                        color: Theme.success; font.pixelSize: 12; font.weight: Font.DemiBold }
                                }
                            }
                            Item { Layout.fillWidth: true }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            Btn { visible: !win.newer; on: !win.checking
                                label: win.checking ? win.t("Checking…") : win.t("Check for updates")
                                onClicked: { win.checking = true; agentBridge.updateCheck(); checkEnd.restart() } }
                            Item { Layout.fillWidth: true }
                            Btn { label: win.t("Restart"); on: win.running && !win.busy
                                onClicked: { agentBridge.restartAgent(); win.say(win.t("The agent is starting again."), false); win.refreshSoon() } }
                        }
                    }
                }
            }
        }
    }
}
