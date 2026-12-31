import QtQuick
import "../kit"
import "../../../client-qml/qml"

// The pictures of the page "One application in its own window" (the app).
Item {
    width: 200
    height: 100
    Shots {
        id: kit
        chapter: "application-windows"
        /// Icons made for the pictures (PNG).
        readonly property var icons: ({"notes": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAMAAABg3Am1AAAAflBMVEX0nQkAAAD3ohD++/b//wDvlg73tkf/qgP/AAD1ngvznAv0nQr5oQq/fwDUfwD/fwDijRz2ngr4pAn6oQv/vw//sAz98t4AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAChAVMVAAAAIHRSTlP9AP7/ARH/AwFHj9nUBAYECX9PnhD//wAAAAAAAAAAAFsEEnUAAADjSURBVHja7ZbbEoMgDERDRMPFWq/9/08tONZSB5BM2zf3ec+ELDNJQLylZEIqMMHuJhJJEakj4N0011HNtBkC4C66cWohoXYaO2cJACl0i1m12pl2gOSACFkhDpJewE2YBU61GGdcARIaoUCofefg0idbBlhyPwLFBbYSHjClgPGAVL0tBWyvJEhRQykAtTgAiV9LAvioYmrSQMUFmqjST+I3Dbmef1LhivWK9S+xFgHfxXoOfMbaJIBgkGGVB9ZBFo5KjKZ5GJX8Ycwe9+yFwl9Z/KXIX7v8xc4/HfjHSfH58wScphCfENOudwAAAABJRU5ErkJggg==", "calc": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAMAAABg3Am1AAAAflBMVEVHVWkAAAD7+/xLWWpTYHN2gY89TGE6SV5VVVVHVmlHVWpzfo1GVWno6uwAAP8A//8/Pz8/P39PT29IVmpVVar///8AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAO07ucAAAAIHRSTlP9AP8Q/////wNJ1/+U/wEBBAQQfwMBAAAAAAAAAAAAAEah9soAAADwSURBVHja7ZbZEoMgDEWDuASktXX5/18tuCBKqKRvnfE+ZTTHEAMJIAI9BanDY/AWokgqeLcB7gnKXhLqJa4OAfASqIyGhLRRaF0OEVTSe2VUGAG7AS41dLgBb2EgQ8Y6zgAKBVlSLnMLTFLnAVpODsgOsIQAMQYZlLT2LEa3pH1Fj4JWW29rmnOQ/vsJ/6JaAbgBq7ai5QtxBuqEIAVcKgL8RogNEli2RtuUZ+P7X6qayPgfYC1cSRk00MwiDRrwBzI27jqw66CPB4g0gkY25jX7vVWymzG73fMHCntk8Ycif+z+Mti5Vwf+5ST7+vMBkkMRC5bfkaEAAAAASUVORK5CYII=", "sheet": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAMAAABg3Am1AAAAflBMVEUWo0r7/fsAAAAMpk0A/wC95cwkqFVQuncJnkAWpEsWpEoVoknF6NIAfz8Pn08WpEoAvz8fv08ZtVIA/1UA//8Inj+R1KoAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAB9u1kKAAAAIHRSTlP9/wANAf////9J15T/BBB/BBD/AwH//wAAAAAAAAAAAOZUwZsAAADfSURBVHja7ZbdDoIwDEZLW362KQii7/+ogpZRjAvrhYkmnKsNvpNtWdIOUMEJdAbiiAiTqH+LMH+hvqUPtD1JQAlnJBc8JPDB0RRRAqNLpsVxyKtA3MEuHdMiXDAM+8IQpuBTIHSQhZtPPgkj+TzB0zgL2Qu8lgC8YsgVwhQG5nVHlRAHyzzuiRkYKeYLAcpiQ91IgjAhnKxC+XvCt86wz/sKpQD3coP9DLfjHo57+M+bVoWsFuJAqHQh06WyEeJgmetSaS/G5nJvbyjmlmVviva2a2/s9qeD/XGS/fx5AAdsENTaKboyAAAAAElFTkSuQmCC", "photos": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAMAAABg3Am1AAAAflBMVEXo1fuvP/+jOf+qVaqhTezTrPe9gfKTM+oAAAD+/v7/AP+VLOGNKOiuZu+qVf+UM+uUM+wAAP+SM+ny5/x/P7+NOOKaQeunWe3ZuPe3d/HBifPLnPXhyPl/KtSUNOyqAP8AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA23lR5AAAAIHRSTlP/EP8D/////QD/ARH//wNJ1wGU/wQJ/////////wZ/A0KZo6YAAAFsSURBVHjalZaHjsIwEEQNF84lmw4pEOD//xI7iYvA6zJSpATNw+O2NmFWnUDUOSZi3HXNUNV19w38qZ9PpVen+jA4wJU9m76liNq+eUqLAwjWoO6DaaTJAG/xolG9xFsDV9af48C531JJoGYNTVIjrRIQ4tamAe1NCAkkN7A3oYAedQDQUT5avQJEhyeC8TJwMoHN1AkiWIn7B65UGaJkYWDe/HygiQDdG+DchIoA4+G3mWKR1sxIMO3APbXTFCoi/9/6UQDsy1TZLwyA5QHuXNMYIEezAn9GLwAPmXuEZGAfmjkdoORrKCOACuQuh1in9VxxTvbv/weEgVUDWzcUX4TmAe7caoGtQ2sAgIK7KvYNEVgaTiCl9RiAEVt8sHCvZgTQW/hXi38D6S38q8HbAhZI6QK+FgYc0Mt3A45ChgeyobZCZkplFdRoSqUpxhCUU4yzy332gZJ/ZOUfivnHbv7Bnn91yL+cJF9/PqLiT4gIbacoAAAAAElFTkSuQmCC", "acc": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAMAAABg3Am1AAAAflBMVEUlY+sAAAD7/P4AAP8YWOZbifAZW+okYuwlZO0lY+sAVaoA//8/P78qVdQvb/8mZOw/f79VVf9Vqv/k7P0gX+tgjfAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAADk3nOnAAAAIHRSTlP9AP8BDv//SdeUAwEEBhB/BAMD////AAAAAAAAAAAAAK7ExFUAAADZSURBVHja7ZbJDoMwDETt2JCkFCiU/v+vNixtwxJhS3BA6khRLvPkOIexAX+ipCITfN3MmBQzLYFbOE3Fm6qayRABdyytd5CQ87YMlgggtEn3xFikH8BUw65q4g/wQA8C+WAcAEYLItlgDQAV7GSA44ICIC4wlgBsZR2MXbQIRNIX9W8iAkIGsRgPBp6mV5aLAXN5oDuxwvSdcsBcHuhOrLD4zn3A/IHDgCjItoFXPguyOCqzQet7FpVxGOeD1vc8jNVxrx4o+pGlH4r6sasf7PrVQb+ciNefN3BwDOCyQUy7AAAAAElFTkSuQmCC"})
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
        readonly property var listed: [
            { id: 1, name: say("Accounting", "Kế toán"), path: "C:\\Program Files\\Accounting\\Accounting.exe", icon: "acc", args: [], process_names: ["AccountingMain.exe"] },
            { id: 2, name: say("Spreadsheet", "Bảng tính"), path: "C:\\Program Files\\Office\\Sheets.exe", icon: "sheet", args: [], process_names: [] },
            { id: 3, name: say("Photos", "Ảnh"), path: "C:\\Program Files\\Photos\\Photos.exe", icon: "photos", args: [], process_names: [] }]

        function inside(name) { return findChild(part("hostApps").contentItem, name); }

        function openApps(h) {
            size(1000, h || 500);
            mouseClick(part("ways-a"));
            tryVerify(function () { return part("wayApps") && part("wayApps").visible; });
            wait(200);
            mouseClick(part("wayApps"));
            var dialog = part("hostApps");
            tryVerify(function () { return dialog.opened; });
            home.putApps({ error: "", busy: false, loaded: true, supported: true,
                apps: listed.map(function (a) { return { id: a.id, name: a.name, icon: icons[a.icon] }; }),
                windows: [{ id: "window:12", title: say("Shopping list - Notes", "Danh sách mua hàng - Ghi chú"), name: "Notes", icon: icons.notes },
                          { id: "window:14", title: say("Calculator", "Máy tính bỏ túi"), name: "Calculator", icon: icons.calc }] });
            wait(400);
            return dialog;
        }
        function setup() {
            home.putApps({ setup: { apps: listed, suggestions: [
                { name: say("Notes", "Ghi chú"), path: "C:\\Program Files\\Notes\\Notes.exe", icon: icons.notes, running: true },
                { name: say("Calculator", "Máy tính bỏ túi"), path: "C:\\Windows\\System32\\calc.exe", icon: icons.calc, running: true },
                { name: say("Presentation", "Trình chiếu"), path: "C:\\Program Files\\Office\\Slides.exe", icon: "" },
                { name: say("Mail", "Thư"), path: "C:\\Program Files\\Office\\Mail.exe", icon: "" },
                { name: say("Scanner", "Máy quét"), path: "C:\\Program Files\\Scanner\\Scan.exe", icon: "" }] } });
            wait(300);
        }
        function test_menu() {
            size(1000, 560);
            mouseClick(part("ways-a"));
            tryVerify(function () { return part("wayApps") && part("wayApps").visible; });
            wait(300);
            markOver([part("ways-a"), part("wayApps")]);
            shot("menu");
        }
        function test_list() {
            var dialog = openApps();
            markOver([inside("app-1"), inside("window:12"), part("appsAdd"), part("appsManage")]);
            shotOf("list", dialog.background);
        }
        function test_add() {
            var dialog = openApps();
            mouseClick(part("appsAdd"));
            setup();
            shotOf("add", dialog.background);
        }
        function test_edit() {
            var dialog = openApps(600);
            mouseClick(part("appsManage"));
            setup();
            mouseClick(inside("appEdit-1"));
            wait(300);
            shotOf("edit", dialog.background);
        }
    }
}
