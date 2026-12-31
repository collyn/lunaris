import QtQuick
import "../kit"

// Adding a computer in the app.
Item {
    width: 200
    height: 100
    Shots {
        id: kit
        chapter: "add-computers"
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
        function test_form() {
            size(1100, 700);
            mouseClick(part("homeAdd"));
            var dialog = part("computerForm");
            tryVerify(function () { return dialog.opened; });
            var kinds = [["rustdesk", "RustDesk"], ["sunshine", "Sunshine"], ["rdp", "Remote Desktop (RDP)"], ["vnc", "VNC"]].map(function (k) { return { id: k[0], name: k[1], fields: [] }; });
            home.putForm({ loading: false, through: [{ host_id: "a", host_name: "Office PC", connectors: kinds }], link: { page: "https://192.168.1.5:8443", until: new Date(2026, 5, 12, 15, 30).getTime() / 1000, added: [], error: "",
                choices: [{ host: "192.168.1.5", url: "https://192.168.1.5:8443/a/7KQ2M-4XNRD", reach: "network", warns: true }] } });
            wait(300);
            mark([part("formPrivate"), part("formPublic"), part("formCopy"), part("formOther")]);
            var root = dialog.contentItem; while (root.parent) root = root.parent;
            // (Over the dialog, which is over the kit's marks.)
            marks.forEach(function (m) { m.parent = root; m.z = 2000000; });
            shot("app-form");
            unmark();
            part("formOther").linkActivated("other");
            wait(100);
            part("formAddress").text = "192.168.1.52";
            shot("app-address");
        }
        function test_join() {
            size(1300, 790);
            signedIn = false;
            home.putMachine({ connected: false, joined: false, server: "" });
            page("here");
            mouseClick(part("hereJoin"));
            wait(100);
            mouseClick(part("hereOtherWay"));
            wait(100);
            part("hereJoinCode").text = "LJ1.sample-join-code";
            shotPart("app-join-code", part("hereServerForm").parent.parent, 18);
        }
    }
}
