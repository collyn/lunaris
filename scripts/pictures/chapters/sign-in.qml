import QtQuick
import "../kit"

// Signing in to a server in the app.
Item {
    width: 200
    height: 100
    Shots {
        id: shots
        chapter: "sign-in"
        signedIn: false
        function step(part_) {
            home.put({ server: "https://desk.example", signIn: Object.assign({ step: "idle", code: "", qr: "", link: "", expiresIn: 0, error: "", fingerprint: "" }, part_) });
            wait(200);
        }
        function open() {
            size(900, 640);
            app.showPage("sign-in");
            part("signInView").openLink = function () {};
            wait(200);
        }
        function test_form() {
            open();
            part("signInServer").text = "desk.example";
            part("signInUser").text = "alice";
            part("signInPassword").text = "sample-pass";
            mark([part("signInServer"), part("signInUser"), part("signInSubmit"), part("signInWithBrowser"), part("signInWithCode")]);
            crop("app-form", [part("signInCard")], 20);
        }
        function test_start() {
            size(1280, 560);
            wait(300);
            mark([part("homeSignIn")]);
            shot("app-start");
        }
        function test_two_step() {
            open();
            step({ step: "mfa" });
            crop("app-two-step", [part("signInCard")], 20);
        }
        function test_browser() {
            open();
            part("signInServer").text = "https://desk.example";
            mouseClick(part("signInWithBrowser"));
            step({ step: "device", code: "BCDF-GHJK", link: "https://desk.example/?login_code=BCDF-GHJK", expiresIn: 300 });
            crop("app-browser", [part("signInCard")], 20);
        }
        function test_certificate() {
            open();
            step({ step: "certificate", fingerprint: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" });
            crop("app-certificate", [part("signInCard")], 20);
        }
        function test_unencrypted() {
            open();
            step({ step: "unencrypted" });
            home.put({ server: "http://192.168.1.10:8090" });
            crop("app-not-encrypted", [part("signInCard")], 20);
        }
        /// A part of the window with its marks: what `items` cover, and `pad` around.
        function crop(name, items, pad) {
            wait(400);
            var over = app.contentItem.parent, x0 = 1e6, y0 = 1e6, x1 = 0, y1 = 0;
            items.forEach(function (it) {
                var p = it.mapToItem(over, 0, 0);
                x0 = Math.min(x0, p.x); y0 = Math.min(y0, p.y);
                x1 = Math.max(x1, p.x + it.width); y1 = Math.max(y1, p.y + it.height);
            });
            x0 = Math.max(0, Math.round(x0 - pad)); y0 = Math.max(0, Math.round(y0 - pad));
            var frame = frameComponent.createObject(over, { x: x0, y: y0, width: Math.min(over.width, x1 + pad) - x0, height: Math.min(over.height, y1 + pad) - y0 });
            shot(name, frame);
            frame.destroy();
        }
        property Component frameComponent: Component { Item {} }
    }
}
