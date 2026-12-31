import QtQuick
import "../kit"
import "../../../client-qml/qml"

// The pictures of the page "RustDesk, Sunshine, RDP and VNC" (the app).
Item {
    width: 200
    height: 100
    Shots {
        id: kit
        chapter: "other-computers"
        /// What an agent offers (agent/src/connector/*, describe()).
        readonly property var kinds: ([
          {"id": "rustdesk", "name": "RustDesk (by IP address)", "note": "", "fields": [{"key": "host", "label": "IP address", "kind": "text", "default": "", "required": true}, {"key": "port", "label": "Port", "kind": "port", "default": "21118", "required": false}, {"key": "password", "label": "Password", "kind": "secret", "default": "", "required": true}], "capabilities": {"audio": true, "input": true, "clipboard": true, "cursor": true, "files": true, "setup": false}},
          {"id": "sunshine", "name": "Sunshine / GameStream", "note": "Sunshine must already be installed and running on that computer. After you press Add, a PIN is shown here: enter it in Sunshine's web page (PIN).", "fields": [{"key": "host", "label": "Address", "kind": "text", "default": "", "required": true}, {"key": "port", "label": "Port (HTTP)", "kind": "port", "default": "47989", "required": false}, {"key": "app", "label": "Application", "kind": "text", "default": "Desktop", "required": false}, {"key": "resolution", "label": "Resolution", "kind": "text", "default": "1920x1080", "required": false}, {"key": "bitrate", "label": "Bitrate (Mbit/s)", "kind": "text", "default": "20", "required": false}, {"key": "pointer", "label": "Pointer", "kind": "choice", "default": "picture", "required": false, "options": [{"value": "picture", "label": "In the picture (host's pointer)"}, {"value": "own", "label": "Drawn here (no lag; arrow only)"}]}], "capabilities": {"audio": true, "input": true, "clipboard": false, "cursor": true, "files": false, "setup": true}},
          {"id": "rdp", "name": "Remote Desktop (RDP)", "note": "Remote Desktop must be enabled on that computer (Windows: Settings, System, Remote Desktop). When you press Add, its certificate is checked and remembered; Lunaris refuses the connection if it changes later.", "fields": [{"key": "host", "label": "Address", "kind": "text", "default": "", "required": true}, {"key": "port", "label": "Port", "kind": "port", "default": "3389", "required": false}, {"key": "username", "label": "User name", "kind": "text", "default": "", "required": false}, {"key": "password", "label": "Password", "kind": "secret", "default": "", "required": false}, {"key": "domain", "label": "Domain", "kind": "text", "default": "", "required": false}, {"key": "security", "label": "Security", "kind": "choice", "default": "nla", "required": false, "options": [{"value": "nla", "label": "NLA (recommended)"}, {"value": "tls", "label": "TLS (sign in on the computer's screen)"}, {"value": "any", "label": "Either"}]}, {"key": "resolution", "label": "Resolution", "kind": "text", "default": "auto", "required": false}], "capabilities": {"audio": false, "input": true, "clipboard": true, "cursor": true, "files": false, "setup": true}},
          {"id": "vnc", "name": "VNC", "note": "A VNC server must be running on that computer (Linux, Windows), with \"None\" or \"VNC password\" security; for a Mac, use Apple Remote Desktop. VNC does not encrypt the picture or what you type: use it only on a network you trust, or through a VPN.", "fields": [{"key": "host", "label": "Address", "kind": "text", "default": "", "required": true}, {"key": "port", "label": "Port", "kind": "port", "default": "5900", "required": false}, {"key": "password", "label": "Password", "kind": "secret", "default": "", "required": false}, {"key": "view_only", "label": "Mode", "kind": "choice", "default": "off", "required": false, "options": [{"value": "off", "label": "Control"}, {"value": "on", "label": "View only"}]}], "capabilities": {"audio": false, "input": true, "clipboard": true, "cursor": true, "files": false, "setup": false}},
          {"id": "ard", "name": "Apple Remote Desktop (Mac)", "note": "For a Mac: turn on Screen Sharing (System Settings, General, Sharing) and enter the name and password of an account it allows. The account is sent encrypted; the picture and what you type are not: use it only on a network you trust, or through a VPN.", "fields": [{"key": "host", "label": "Address", "kind": "text", "default": "", "required": true}, {"key": "port", "label": "Port", "kind": "port", "default": "5900", "required": false}, {"key": "username", "label": "Mac account", "kind": "text", "default": "", "required": true}, {"key": "password", "label": "Password", "kind": "secret", "default": "", "required": true}, {"key": "view_only", "label": "Mode", "kind": "choice", "default": "off", "required": false, "options": [{"value": "off", "label": "Control"}, {"value": "on", "label": "View only"}]}], "capabilities": {"audio": false, "input": true, "clipboard": true, "cursor": true, "files": false, "setup": false}}])
        readonly property var through: [{ host_id: "c", host_name: "Web server", connectors: kinds }, { host_id: "a", host_name: "Office PC", connectors: kinds }]
        /// The picture of one part (a dialog too), with a little around it.
        /// (grabImage takes an item's own x and y as its place in the window.)
        Item { id: frame }
        function shotOf(name, item, pad) {
            var root = app.contentItem.parent, p = item.mapToItem(root, 0, 0), m = pad === undefined ? 12 : pad;
            frame.parent = root;
            frame.x = Math.max(0, p.x - m); frame.y = Math.max(0, p.y - m);
            frame.width = Math.min(root.width - frame.x, item.width + 2 * m); frame.height = Math.min(root.height - frame.y, item.height + 2 * m);
            shot(name, frame);
            frame.parent = kit;
        }
        /// Marks on a dialog or a menu: above it (the kit's are below).
        function markOver(items) {
            mark(items);
            var root = app.contentItem.parent, over = items[items.length - 1];
            while (over.parent && over.parent !== root) over = over.parent;
            marks.forEach(function (m) { m.parent = over; m.z = 2000000; });
        }
        function say(en, vi) { return lang === "vi" ? vi : en; }
        function inside(name) { return findChild(part("computerForm").contentItem, name); }
        function openForm(type) {
            size(1000, 690);
            mouseClick(part("homeAdd"));
            var dialog = part("computerForm");
            tryVerify(function () { return dialog.opened; });
            home.putForm({ loading: false, through: through });
            wait(150);
            mouseClick(inside("formType-" + type));
            wait(300);
            return dialog;
        }
        function test_form() {
            var dialog = openForm("rdp");
            inside("formName").text = say("Accounting", "Kế toán");
            inside("formField-host").text = "192.168.1.71";
            inside("formField-username").text = "alice";
            inside("formField-password").text = "sample-Pass-4821";
            dialog.contentItem.forceActiveFocus();
            markOver([inside("formType-rdp"), inside("formName"), inside("formThrough"), inside("formField-host"), inside("formSave")]);
            shotOf("form", dialog.background);
        }
        function test_pin() {
            var dialog = openForm("sunshine");
            inside("formName").text = say("Game PC", "Máy chơi game");
            inside("formField-host").text = "192.168.1.80";
            mouseClick(inside("formSave"));
            home.putForm({ busy: false, setup: { message: "Open Sunshine on the other computer (its web page, PIN) and enter this PIN.", code: "4711", failed: "" } });
            wait(300);
            shotOf("pin", dialog.background);
        }
    }
}
