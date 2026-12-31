import QtQuick
import "../kit"

// "Server on this computer" of the page This computer: before and after.
Item {
    width: 200
    height: 100
    Shots {
        chapter: "server-setup"
        signedIn: false
        /// A part of the window only, cut out of a picture of the whole of it.
        function shotPart(name, item, pad) {
            wait(500);
            var root = item; while (root.parent) root = root.parent;
            var at = item.mapToItem(root, 0, 0), file = outDir + "/part-" + chapter + "-" + name + "-" + lang + ".png";
            grabImage(root).save(file);
            var cut = Qt.createQmlObject("import QtQuick; Image { asynchronous: false; cache: false }", root);
            cut.sourceClipRect = Qt.rect(at.x - pad, at.y - pad, item.width + 2 * pad, item.height + 2 * pad);
            cut.source = "file://" + file;
            tryCompare(cut, "status", Image.Ready);
            var saved = false;
            verify(cut.grabToImage(function (r) { saved = r.saveToFile(outDir + "/" + chapter + "-" + name + "-" + lang + ".png"); }));
            tryVerify(function () { return saved; });
            cut.destroy();
            console.log("picture", name, lang);
        }
        function test_set_up() {
            size(1300, 790);
            page("here");
            shotPart("app-set-up", part("hereOwnServer"), 14);
            home.putMachine({ ownServer: { installed: true, canSetUp: false, is: "on", page: "http://localhost:8090/", answers: true, setup: true } });
            shotPart("app-create-account", part("hereOwnServer"), 14);
            home.putMachine({ ownServer: { installed: true, canSetUp: false, is: "on", page: "http://localhost:8090/", answers: true, setup: false } });
            shotPart("app-running", part("hereOwnServer"), 14);
        }
    }
}
