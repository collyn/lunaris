import QtQuick
import "../kit"
import "../../../client-qml/qml"

// The pictures of the page "Files and clipboard" (the app).
Item {
    width: 200
    height: 100
    Shots {
        id: kit
        chapter: "files"

        readonly property var mine: ({ path: "/home/alice/Documents", parent: "/home/alice", entries: [
            { name: "Invoices", dir: true, hidden: false, size: 0, mtime: 1796300000 },
            { name: "Photos", dir: true, hidden: false, size: 0, mtime: 1796200000 },
            { name: "Budget 2026.xlsx", dir: false, hidden: false, size: 48200, mtime: 1796382000 },
            { name: "Meeting notes.docx", dir: false, hidden: false, size: 26100, mtime: 1796380000 },
            { name: "Poster.pdf", dir: false, hidden: false, size: 2734003, mtime: 1796381000 }] })
        readonly property var theirs: ({ path: "C:\\Users\\Alice\\Documents", parent: "C:\\Users\\Alice", entries: [
            { name: "Orders", dir: true, hidden: false, size: 0, mtime: 1796300000 },
            { name: "Reports", dir: true, hidden: false, size: 0, mtime: 1796200000 },
            { name: "Price list.pdf", dir: false, hidden: false, size: 734003, mtime: 1796382000 },
            { name: "Training video.mp4", dir: false, hidden: false, size: 214748364, mtime: 1796380000 }] })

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

        function openFiles() {
            size(1240, 620);
            var fm = part("homeFiles");
            var b = bridgeOf();
            b.filesOpen = true;
            b.filesLocal = { "/home/alice/Documents": mine };
            b.filesSetState({ host: "Office PC", connected: true, status: "", error: "", active: 2,
                hello: { sep: "\\", roots: [{ name: "Home", path: "C:\\Users\\Alice" }, { name: "C:", path: "C:\\" }] }, remote: theirs });
            fm.local = mine;
            mouseClick(part("files-a"));
            tryCompare(fm, "visible", true);
            tryVerify(function () { return fm.st.connected === true; });
            return fm;
        }
        function bridgeOf() { return findChild(app, "bridge"); }
        function textItem(item, text) {
            if (item.text === text && item.visible) return item;
            for (var i = 0; i < item.children.length; i++) {
                var found = textItem(item.children[i], text);
                if (found) return found;
            }
            return null;
        }
        function row(pane, name) { return Qt.point(150, pane.rows.findIndex(function (r) { return r.name === name; }) * 30 + 15); }

        function test_manager() {
            var fm = openFiles();
            var b = bridgeOf();
            b.filesSetJobs([
                { id: "1", up: true, name: "Budget 2026.xlsx", size: 48200, done: 0, speed: 0, state: "queued" },
                { id: "2", up: true, name: "Poster.pdf", size: 2734003, done: 1640000, speed: 1240000, state: "running" },
                { id: "3", up: false, name: "Price list.pdf", size: 734003, done: 734003, speed: 0, state: "done" }]);
            wait(300);
            var mineList = findChild(fm, "localList"), p = row(findChild(fm, "localPane"), "Meeting notes.docx");
            mouseClick(mineList, p.x, p.y);
            mouseMove(fm, 620, 80);
            wait(200);
            mark([findChild(fm, "localPane"), findChild(fm, "remotePane"), textItem(fm, I18n.t("Upload") + " →"), textItem(fm, I18n.t("New folder")), textItem(fm, I18n.t("Transfers"))]);
            marks[4].y -= 14;
            shot("manager");
        }
        function test_drag() {
            var fm = openFiles();
            var from = findChild(fm, "localList"), to = findChild(fm, "remoteList");
            var p = row(findChild(fm, "localPane"), "Poster.pdf"), q = row(findChild(fm, "remotePane"), "Reports");
            mousePress(from, p.x, p.y);
            mouseMove(from, p.x + 6, p.y + 3);
            mouseMove(from, p.x + 30, p.y + 8);
            mouseMove(to, q.x - 10, q.y);
            mouseMove(to, q.x, q.y);
            wait(50);
            shotOf("drag", findChild(fm, "localPane").parent, 0);
            mouseRelease(to, q.x, q.y);
        }
        function test_card() {
            size(1000, 560);
            wait(300);
            mark([part("files-a"), part("more-a")]);
            var root = app.contentItem.parent, at = part("files-a").mapToItem(root, 0, 0);
            frame.parent = root;
            frame.x = part("more-a").mapToItem(root, 0, 0).x + part("more-a").width + 24 - 361; frame.y = at.y - 98; frame.width = 361; frame.height = 150;
            shot("card", frame);
            frame.parent = kit;
        }
        function test_session_bar() {
            size(1100, 560);
            var view = session(1, "Office PC", "work");
            wait(800);
            mark([findChild(view, "simpleChatButton"), findChild(view, "simpleFilesButton")]);
            shot("session");
        }
        function test_switches() {
            size(1300, 790);
            page("here");
            shotOf("switches", part("hereId"));
        }
    }
}
