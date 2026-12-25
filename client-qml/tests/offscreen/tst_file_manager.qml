import QtQuick
import QtTest
import com.lunaris.client
import "../../qml"

// The file manager (FileManager.qml) off screen, with the stand-in bridge of
// stubs/: this computer on the left, the remote one on the right, and entries
// dragged with the mouse from one side to the other (as in FileZilla). The
// drags are real simulated ones (press, move, release); what is asked of the
// bridge is read from the stub. Pictures to out/.
Item {
    id: root
    width: 1200
    height: 720

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")

    StreamBridge { id: bridge }
    FileManager { id: fm; anchors.fill: parent }

    // Stands in for files held over the window from the system's file manager.
    Item {
        id: outside
        width: 10; height: 10
        Drag.keys: ["text/uri-list"]
        Drag.mimeData: ({ "text/uri-list": "file:///tmp/from-outside.txt\r\n" })
        Drag.dragType: Drag.Internal
        Drag.hotSpot.x: 5; Drag.hotSpot.y: 5
    }

    TestCase {
        id: tc
        name: "FileManager"
        when: windowShown

        property var localPane: null
        property var remotePane: null
        property var localList: null
        property var remoteList: null

        readonly property var home: ({ path: "/home/me", parent: "/home", entries: [
            { name: "report.pdf", dir: false, hidden: false, size: 734003, mtime: 1796382000 },
            { name: "Pictures", dir: true, hidden: false, size: 0, mtime: 1796300000 },
            { name: "notes.txt", dir: false, hidden: false, size: 512, mtime: 1796380000 },
            { name: "Documents", dir: true, hidden: false, size: 0, mtime: 1796200000 },
            { name: "photo.jpg", dir: false, hidden: false, size: 2400000, mtime: 1796381000 }] })
        readonly property var documents: ({ path: "/home/me/Documents", parent: "/home/me", entries: [
            { name: "plan.md", dir: false, hidden: false, size: 90, mtime: 1796382000 }] })
        readonly property var remoteHome: ({ path: "/home/an", parent: "/home", entries: [
            { name: "todo.txt", dir: false, hidden: false, size: 120, mtime: 1796382000 },
            { name: "Projects", dir: true, hidden: false, size: 0, mtime: 1796300000 },
            { name: "budget.xlsx", dir: false, hidden: false, size: 48000, mtime: 1796380000 },
            { name: "Desktop", dir: true, hidden: false, size: 0, mtime: 1796200000 }] })

        function remoteState(listing, more) {
            return Object.assign({ host: "maycongty", connected: true, status: "", error: "", active: 0,
                                   hello: { sep: "/", roots: [{ name: "Home", path: "/home/an" }] }, remote: listing }, more || {});
        }

        function init() {
            I18n.lang = "en";
            bridge.filesOpen = true;
            bridge.filesLocal = { "/home/me": home, "/home/me/Documents": documents };
            bridge.filesUploadCalls = [];
            bridge.filesDownloads = [];
            bridge.filesRemoteLists = [];
            bridge.filesSetJobs([]);
            bridge.filesSetState(remoteState(remoteHome));
            fm.local = ({ path: "", parent: null, entries: [] });
            verify(fm.openCurrent());
            localPane = findChild(fm, "localPane");
            remotePane = findChild(fm, "remotePane");
            localList = findChild(fm, "localList");
            remoteList = findChild(fm, "remoteList");
            // The page has read the state set above.
            tryVerify(function () { return fm.seenVersion === bridge.filesSeq && fm.st.connected === true; });
            compare(remoteList.count, 4);
            compare(localList.count, 5);
        }
        function cleanup() {
            mouseRelease(root, 5, 5);
            fm.close();
            wait(50);
        }

        function shot(name) { grabImage(root).save(root.outDir + "/files-" + name + ".png"); }
        // The middle of an entry's row, in its list.
        function row(pane, name) {
            var i = pane.rows.findIndex(function (r) { return r.name === name; });
            verify(i >= 0, name);
            return Qt.point(120, i * 30 + 15);
        }
        function clickRow(pane, list, name, mods) {
            var p = row(pane, name);
            mouseClick(list, p.x, p.y, Qt.LeftButton, mods || Qt.NoModifier);
        }
        // Takes hold of an entry and carries it over `toList` at (x, y); the
        // button stays down.
        function carry(fromPane, fromList, name, toList, x, y) {
            var p = row(fromPane, name);
            mousePress(fromList, p.x, p.y);
            mouseMove(fromList, p.x + 6, p.y + 3);
            mouseMove(fromList, p.x + 30, p.y + 8);
            mouseMove(toList, x - 10, y);
            mouseMove(toList, x, y);
            wait(20);
        }
        function drop(toList, x, y) { mouseRelease(toList, x, y); wait(20); }
        // Below the rows of a list: its own folder.
        function emptySpot(list) { return Qt.point(160, list.height - 30); }

        function test_both_sides_list_their_folder() {
            compare(localPane.title, "This computer");
            compare(remotePane.title, "maycongty");
            // Folders first, then by name.
            compare(localPane.rows.map(function (r) { return r.name; }), ["Documents", "Pictures", "notes.txt", "photo.jpg", "report.pdf"]);
            compare(remotePane.rows.map(function (r) { return r.name; }), ["Desktop", "Projects", "budget.xlsx", "todo.txt"]);
            compare(localPane.listing.path, "/home/me");
            compare(remotePane.listing.path, "/home/an");
            wait(100);
            shot("lists");
        }

        function test_click_ctrl_shift_select_and_double_click_opens() {
            clickRow(localPane, localList, "notes.txt");
            compare(fm.names(fm.localSel), ["notes.txt"]);
            clickRow(localPane, localList, "report.pdf", Qt.ControlModifier);
            compare(fm.names(fm.localSel).sort(), ["notes.txt", "report.pdf"]);
            clickRow(localPane, localList, "Pictures");
            clickRow(localPane, localList, "photo.jpg", Qt.ShiftModifier);
            compare(fm.names(fm.localSel).sort(), ["Pictures", "notes.txt", "photo.jpg"]);
            // Beside the entries: nothing stays selected.
            var e = emptySpot(localList);
            mouseClick(localList, e.x, e.y);
            compare(fm.names(fm.localSel), []);
            // The buttons still copy the selection.
            clickRow(localPane, localList, "notes.txt");
            fm.upload();
            compare(bridge.filesUploadCalls, [{ paths: "/home/me/notes.txt", dir: "/home/an" }]);
            // Double click opens a folder, on either side.
            var p = row(localPane, "Documents");
            mouseDoubleClickSequence(localList, p.x, p.y);
            compare(fm.local.path, "/home/me/Documents");
            compare(localList.count, 1);
            p = row(remotePane, "Projects");
            mouseDoubleClickSequence(remoteList, p.x, p.y);
            compare(bridge.filesRemoteLists, [{ path: "/home/an/Projects", hidden: false }]);
            // Nothing was dragged in all this.
            compare(bridge.filesUploadCalls.length, 1);
            compare(bridge.filesDownloads.length, 0);
        }

        function test_drag_local_to_remote_uploads_the_selection() {
            clickRow(localPane, localList, "notes.txt");
            var e = emptySpot(remoteList);
            carry(localPane, localList, "notes.txt", remoteList, e.x, e.y);
            verify(fm.carried !== null);
            compare(fm.carried.names, ["notes.txt"]);
            compare(fm.dropSide, "remote");
            compare(fm.dropName, "");
            verify(findChild(fm, "remoteDropFrame").visible);
            verify(!findChild(fm, "localDropFrame").visible);
            var badge = findChild(fm, "dragBadge");
            verify(badge.visible);
            compare(badge.label, "notes.txt");
            shot("drag-to-remote");
            compare(bridge.filesUploadCalls.length, 0);
            drop(remoteList, e.x, e.y);
            compare(bridge.filesUploadCalls, [{ paths: "/home/me/notes.txt", dir: "/home/an" }]);
            verify(fm.carried === null);
            compare(fm.dropSide, "");
            verify(!badge.visible);
            verify(!findChild(fm, "remoteDropFrame").visible);
            // The selection is as it was: the drag was no click.
            compare(fm.names(fm.localSel), ["notes.txt"]);
        }

        function test_drop_on_a_remote_folder_row_goes_into_it() {
            var p = row(remotePane, "Projects");
            carry(localPane, localList, "report.pdf", remoteList, p.x, p.y);
            compare(fm.dropSide, "remote");
            compare(fm.dropName, "Projects");
            shot("drag-onto-folder");
            // Over a file's row it is the folder shown again.
            var f = row(remotePane, "todo.txt");
            mouseMove(remoteList, f.x, f.y);
            compare(fm.dropName, "");
            mouseMove(remoteList, p.x, p.y);
            compare(fm.dropName, "Projects");
            drop(remoteList, p.x, p.y);
            compare(bridge.filesUploadCalls, [{ paths: "/home/me/report.pdf", dir: "/home/an/Projects" }]);
        }

        function test_an_entry_not_selected_is_selected_by_the_drag() {
            clickRow(localPane, localList, "notes.txt");
            clickRow(localPane, localList, "photo.jpg", Qt.ControlModifier);
            var e = emptySpot(remoteList);
            // Documents (a folder) is not one of the two: it alone goes.
            carry(localPane, localList, "Documents", remoteList, e.x, e.y);
            compare(fm.names(fm.localSel), ["Documents"]);
            compare(findChild(fm, "dragBadge").label, "Documents");
            drop(remoteList, e.x, e.y);
            compare(bridge.filesUploadCalls, [{ paths: "/home/me/Documents", dir: "/home/an" }]);
        }

        function test_several_selected_entries_go_together() {
            clickRow(localPane, localList, "Pictures");
            clickRow(localPane, localList, "notes.txt", Qt.ControlModifier);
            clickRow(localPane, localList, "report.pdf", Qt.ControlModifier);
            var e = emptySpot(remoteList);
            carry(localPane, localList, "notes.txt", remoteList, e.x, e.y);
            compare(findChild(fm, "dragBadge").label, "3 items");
            shot("drag-several");
            drop(remoteList, e.x, e.y);
            compare(bridge.filesUploadCalls, [{ paths: "/home/me/Pictures\n/home/me/notes.txt\n/home/me/report.pdf", dir: "/home/an" }]);
            compare(fm.names(fm.localSel).sort(), ["Pictures", "notes.txt", "report.pdf"]);
        }

        function test_drag_remote_to_local_downloads() {
            clickRow(remotePane, remoteList, "budget.xlsx");
            clickRow(remotePane, remoteList, "Desktop", Qt.ControlModifier);
            var e = emptySpot(localList);
            carry(remotePane, remoteList, "budget.xlsx", localList, e.x, e.y);
            compare(fm.dropSide, "local");
            compare(fm.dropName, "");
            verify(findChild(fm, "localDropFrame").visible);
            shot("drag-to-local");
            drop(localList, e.x, e.y);
            compare(bridge.filesDownloads, [{ names: "Desktop\nbudget.xlsx", remoteDir: "/home/an", localDir: "/home/me" }]);
            compare(bridge.filesUploadCalls.length, 0);
            // Onto a folder row of this computer: into that folder.
            var p = row(localPane, "Documents");
            carry(remotePane, remoteList, "todo.txt", localList, p.x, p.y);
            compare(fm.dropName, "Documents");
            drop(localList, p.x, p.y);
            compare(bridge.filesDownloads.length, 2);
            compare(bridge.filesDownloads[1], { names: "todo.txt", remoteDir: "/home/an", localDir: "/home/me/Documents" });
        }

        function test_drop_on_the_side_it_came_from_does_nothing() {
            // Onto a folder of the same side, and onto its empty part.
            var p = row(localPane, "Documents");
            carry(localPane, localList, "notes.txt", localList, p.x, p.y);
            verify(fm.carried !== null);
            compare(fm.dropSide, "");
            verify(!findChild(fm, "localDropFrame").visible);
            drop(localList, p.x, p.y);
            var e = emptySpot(remoteList);
            carry(remotePane, remoteList, "todo.txt", remoteList, e.x, e.y);
            compare(fm.dropSide, "");
            drop(remoteList, e.x, e.y);
            // Between the sides (the buttons' column) is no place either.
            carry(localPane, localList, "notes.txt", root, root.width / 2, 80);
            compare(fm.dropSide, "");
            drop(root, root.width / 2, 80);
            compare(bridge.filesUploadCalls.length, 0);
            compare(bridge.filesDownloads.length, 0);
            compare(fm.local.path, "/home/me");
            verify(fm.carried === null);
        }

        function test_escape_cancels_the_drag() {
            var e = emptySpot(remoteList);
            carry(localPane, localList, "notes.txt", remoteList, e.x, e.y);
            compare(fm.dropSide, "remote");
            keyClick(Qt.Key_Escape);
            verify(fm.carried === null);
            compare(fm.dropSide, "");
            // The page stays open, and moving on does not take it up again.
            verify(fm.visible);
            mouseMove(remoteList, e.x + 20, e.y);
            verify(fm.carried === null);
            drop(remoteList, e.x + 20, e.y);
            compare(bridge.filesUploadCalls.length, 0);
            // Escape with nothing held closes the page, as before.
            keyClick(Qt.Key_Escape);
            verify(!fm.visible);
        }

        function test_not_connected_takes_no_drop() {
            bridge.filesSetState(remoteState(remoteHome, { connected: false, status: "Connecting..." }));
            tryVerify(function () { return fm.st.connected === false; });
            var e = emptySpot(remoteList);
            carry(localPane, localList, "notes.txt", remoteList, e.x, e.y);
            compare(fm.dropSide, "");
            drop(remoteList, e.x, e.y);
            compare(bridge.filesUploadCalls.length, 0);
        }

        function test_a_listing_that_changes_under_a_drag() {
            var e = emptySpot(remoteList);
            carry(localPane, localList, "notes.txt", remoteList, e.x, e.y);
            // The remote folder is listed again meanwhile (a new entry).
            var more = { path: "/home/an", parent: "/home", entries: remoteHome.entries.concat([{ name: "new.txt", dir: false, hidden: false, size: 1, mtime: 0 }]) };
            bridge.filesSetState(remoteState(more));
            tryCompare(remoteList, "count", 5);
            verify(fm.carried !== null);
            drop(remoteList, e.x, e.y);
            compare(bridge.filesUploadCalls, [{ paths: "/home/me/notes.txt", dir: "/home/an" }]);
        }

        function test_files_from_outside_light_up_the_remote_side() {
            var p = row(remotePane, "Desktop");
            var at = remoteList.mapToItem(root, p.x, p.y);
            outside.x = 20; outside.y = 20;
            outside.Drag.active = true;
            outside.x = at.x - 5; outside.y = at.y - 5;
            wait(20);
            compare(fm.dropSide, "remote");
            compare(fm.dropName, "Desktop");
            verify(findChild(fm, "remoteDropFrame").visible);
            shot("outside-over-folder");
            var e = remoteList.mapToItem(root, emptySpot(remoteList).x, emptySpot(remoteList).y);
            outside.x = e.x; outside.y = e.y;
            wait(20);
            compare(fm.dropName, "");
            // Away from the remote side: no highlight.
            outside.x = 20; outside.y = 300;
            wait(20);
            compare(fm.dropSide, "");
            outside.x = at.x - 5; outside.y = at.y - 5;
            wait(20);
            compare(fm.dropName, "Desktop");
            outside.Drag.drop();
            outside.Drag.active = false;
            wait(20);
            compare(fm.dropSide, "");
            // A drag made inside the test carries no addresses (only one of
            // the window system does), so nothing was uploaded here: what a
            // drop does is in test_outside_drop_handler.
            compare(bridge.filesUploadCalls.length, 0);
        }

        function test_outside_drop_handler() {
            // What the DropArea calls with the dropped addresses.
            fm.outsideOver(remoteList.mapToItem(fm, 120, 15).x, remoteList.mapToItem(fm, 120, 15).y);
            compare(fm.dropName, "Desktop");
            verify(fm.outsideDrop([Qt.url("file:///tmp/a%20b.txt"), Qt.url("file:///tmp/folder")]));
            // (A space is shown as one in the address; the bridge reads both forms.)
            compare(bridge.filesUploadCalls, [{ paths: "file:///tmp/a b.txt\nfile:///tmp/folder", dir: "/home/an/Desktop" }]);
            compare(fm.dropSide, "");
        }

        function test_transfer_handler() {
            verify(!fm.transfer("local", "/home/me", ["a"], "local", ""));
            verify(!fm.transfer("remote", "/home/an", ["a"], "remote", "Desktop"));
            verify(!fm.transfer("local", "/home/me", [], "remote", ""));
            compare(bridge.filesUploadCalls.length, 0);
            compare(bridge.filesDownloads.length, 0);
            verify(fm.transfer("local", "/home/me", ["a", "b"], "remote", "Desktop"));
            compare(bridge.filesUploadCalls, [{ paths: "/home/me/a\n/home/me/b", dir: "/home/an/Desktop" }]);
            verify(fm.transfer("remote", "/home/an", ["a", "b"], "local", ""));
            compare(bridge.filesDownloads, [{ names: "a\nb", remoteDir: "/home/an", localDir: "/home/me" }]);
        }

        function test_path_field_follows_the_folder_after_typing() {
            var field = findChild(localPane, "pathField");
            field.text = "/home/me/Documents";
            field.accepted();
            compare(fm.local.path, "/home/me/Documents");
            fm.loadLocal("/home/me");
            compare(field.text, "/home/me");
        }

        function test_queue_shows_the_transfers() {
            bridge.filesSetJobs([{ id: "j1", up: true, name: "notes.txt", remote: "/home/an/notes.txt", size: 100, done: 40, state: "running", speed: 0 },
                                 { id: "j2", up: false, name: "budget.xlsx", remote: "/home/an/budget.xlsx", size: 48000, done: 48000, state: "done", speed: 0 }]);
            tryVerify(function () { return fm.st.jobs.length === 2; });
            var e = emptySpot(remoteList);
            clickRow(localPane, localList, "Documents");
            clickRow(localPane, localList, "photo.jpg", Qt.ControlModifier);
            carry(localPane, localList, "photo.jpg", remoteList, e.x, e.y);
            wait(100);
            shot("drag-with-queue");
            I18n.lang = "vi";
            wait(100);
            shot("drag-with-queue-vi");
            I18n.lang = "en";
            drop(remoteList, e.x, e.y);
            compare(bridge.filesUploadCalls.length, 1);
        }
    }
}
