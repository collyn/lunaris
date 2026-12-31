import QtQuick
import QtTest
import com.lunaris.client
import "../../qml"

// SignInView.qml off screen with the stub HomeBridge of stubs/: what typing
// and the buttons ask of the bridge, what each step of a sign-in shows, and
// that all of it fits a 360x480 window. Pictures to out/.
Item {
    id: root
    width: 900
    height: 720

    readonly property string outDir: String(Qt.resolvedUrl("out")).replace(/^file:\/\//, "")
    // A picture in place of the server's QR code.
    readonly property string qr: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABkAAAAZCAAAAADhgtq/AAAAlUlEQVR42l1SCxaAIAjb/S+9UvahrHwCawwQAN/nvLg7yfFck3OkQidKm2PMB4dKJLIBIt7r4w+uJZzhzlkaUS6FI0C8YHL6vDCM4o9ChCIlInngbFyZLARGms17SxOFWmbhZAt3JXIKt5M5Yav8/ZmeYo+CXkWg7XOH3Fur/wQb8cA6Lu5KWUG9J5KSsa9r1RGnO3gA0iYk6qvoyQQAAAAASUVORK5CYII="

    Component { id: homeComponent; HomeBridge {} }
    Component { id: viewComponent; SignInView {} }

    // The window the view is in: sized by each test.
    Item {
        id: frame
        width: 360
        height: 480
        clip: true
    }

    TestCase {
        name: "SignIn"
        when: windowShown

        property var home: null
        property var view: null

        function make(w, h, state) {
            frame.width = w;
            frame.height = h;
            home = homeComponent.createObject(root);
            if (state) home.put(state);
            view = viewComponent.createObject(frame, { home: home });
            verify(view !== null);
            view.anchors.fill = frame;
            wait(50);
        }

        function init() {
            I18n.lang = "en";
            Theme.mode = "dark";
        }

        function cleanup() {
            if (view) view.destroy();
            if (home) home.destroy();
            view = null;
            home = null;
            Theme.mode = "system";
        }

        function test_tab_goes_from_box_to_box() {
            make(900, 720);
            item("signInServer").text = "desk";
            item("signInUser").input.forceActiveFocus();
            keyClick("a");
            keyClick(Qt.Key_Tab);
            verify(item("signInPassword").input.activeFocus);
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier);
            verify(item("signInUser").input.activeFocus);
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier);
            verify(item("signInServer").input.activeFocus);
        }

        function item(name) {
            var found = findChild(view, name);
            verify(found !== null, name);
            return found;
        }
        function signIn(part) {
            var s = { step: "idle", code: "", qr: "", link: "", expiresIn: 0, error: "" };
            for (var k in part) s[k] = part[k];
            return s;
        }
        function device() {
            return signIn({ step: "device", code: "BCDF-GHJK", qr: root.qr,
                            link: "https://lunaris.example:8090/?login_code=BCDF-GHJK", expiresIn: 300 });
        }
        function type(name, text) {
            var field = item(name);
            mouseClick(field);
            verify(field.input.activeFocus, name + " has the cursor");
            for (var i = 0; i < text.length; i++) keyClick(text[i]);
            compare(field.text, text);
        }
        function shot(what) {
            wait(150);
            grabImage(frame).save(root.outDir + "/sign-in-" + what + ".png");
        }
        // Every item shown lies inside the view (and inside the card, for
        // what is in it).
        function checkInside(parent, limit) {
            for (var i = 0; i < parent.children.length; i++) {
                var c = parent.children[i];
                if (!c.visible || c.width <= 0 || c.height <= 0) continue;
                var p = c.mapToItem(view, 0, 0);
                var what = (c.objectName || String(c)) + " at " + p.x + "," + p.y + " " + c.width + "x" + c.height;
                verify(p.x >= limit.x - 0.5 && p.y >= limit.y - 0.5, "starts inside: " + what);
                verify(p.x + c.width <= limit.x + limit.width + 0.5, "ends inside (across): " + what);
                verify(p.y + c.height <= limit.y + limit.height + 0.5, "ends inside (down): " + what);
                if (c.clip !== true) checkInside(c, limit);
            }
        }
        function checkFits() {
            wait(50);   // the layout settles with the next frame
            var card = item("signInCard");
            var scroll = item("signInScroll");
            // Nothing to scroll: the whole card is in the window.
            verify(scroll.contentHeight <= view.height + 0.5, "card of " + card.height + " in " + view.height);
            var at = card.mapToItem(view, 0, 0);
            verify(at.x >= 0 && at.y >= 0 && at.x + card.width <= view.width && at.y + card.height <= view.height);
            checkInside(card, Qt.rect(at.x, at.y, card.width, card.height));
        }

        function test_password_sign_in() {
            make(360, 480);
            verify(item("signInPasswordForm").visible);
            compare(item("signInPassword").text, "");
            type("signInServer", "192.168.1.10:8090");
            type("signInUser", "alice");
            type("signInPassword", "s3cret pass");
            compare(item("signInPassword").input.echoMode, TextInput.Password);
            shot("typed-360x480");
            mouseClick(item("signInSubmit"));
            compare(home.calls, [["setServer", "192.168.1.10:8090"], ["signInPassword", "alice", "s3cret pass"]]);
            compare(item("signInPassword").text, "");
            compare(item("signInUser").text, "alice");
        }

        function test_enter_in_password_submits() {
            make(480, 640, { server: "https://lunaris.example:8090" });
            compare(item("signInServer").text, "https://lunaris.example:8090");
            type("signInUser", "bob");
            keyClick(Qt.Key_Return);
            verify(item("signInPassword").input.activeFocus);
            type("signInPassword", "pw");
            keyClick(Qt.Key_Return);
            compare(home.calls, [["setServer", "https://lunaris.example:8090"], ["signInPassword", "bob", "pw"]]);
            compare(item("signInPassword").text, "");
        }

        function test_nothing_is_sent_without_an_address_or_a_password() {
            make(360, 480);
            mouseClick(item("signInSubmit"));
            compare(home.calls, []);
            var error = item("signInError");
            verify(error.visible);
            compare(error.text, "Enter the server's address.");
            mouseClick(item("signInWithCode"));
            compare(home.calls, []);
            item("signInServer").text = "10.0.0.2:8090";
            mouseClick(item("signInSubmit"));
            compare(home.calls, []);
            compare(error.text, "Enter your user name and password.");
            // Typing takes the note away.
            type("signInUser", "a");
            verify(!error.visible);
        }

        function test_server_follows_the_state_until_typed() {
            make(360, 480, { server: "https://one.example" });
            compare(item("signInServer").text, "https://one.example");
            home.put({ server: "https://two.example" });
            compare(item("signInServer").text, "https://two.example");
            item("signInServer").text = "";
            type("signInServer", "mine:1");
            home.put({ server: "https://three.example" });
            compare(item("signInServer").text, "mine:1");
        }

        function test_mfa_step() {
            make(360, 480, { server: "https://lunaris.example:8090" });
            verify(!item("signInMfaForm").visible);
            home.put({ signIn: signIn({ step: "mfa" }) });
            verify(item("signInMfaForm").visible);
            verify(!item("signInPasswordForm").visible);
            var code = item("signInMfaCode");
            tryVerify(function() { return code.input.activeFocus; });
            for (var i = 0; i < 6; i++) keyClick("123456"[i]);
            compare(code.text, "123456");
            checkFits();
            shot("mfa-360x480");
            keyClick(Qt.Key_Return);
            compare(home.calls, [["signInMfa", "123456"]]);
            compare(code.text, "");
            // A recovery code through the button; Back gives the step up.
            code.text = " abcd-efgh-ijkl ";
            mouseClick(item("signInMfaSubmit"));
            compare(home.calls[1], ["signInMfa", "abcd-efgh-ijkl"]);
            mouseClick(item("signInMfaBack"));
            compare(home.calls[2], ["cancelSignIn"]);
        }

        function test_sign_in_with_a_code() {
            make(360, 480);
            type("signInServer", "192.168.1.10:8090");
            mouseClick(item("signInWithCode"));
            compare(home.calls, [["setServer", "192.168.1.10:8090"], ["signInDevice"]]);
            // The server is asked: no code yet.
            home.put({ server: "http://192.168.1.10:8090", busy: true, signIn: signIn({ step: "device" }) });
            verify(item("signInDeviceForm").visible);
            verify(!item("signInCode").visible);
            verify(!item("signInCountdown").visible);
            verify(item("signInBusy").visible);
            home.put({ busy: false, signIn: device() });
            var code = item("signInCode");
            verify(code.visible);
            compare(code.text, "BCDF-GHJK");
            verify(code.font.pixelSize >= 24);
            verify(item("signInQrFrame").visible);
            compare(item("signInQr").status, Image.Ready);
            compare(item("signInLink").text, "https://lunaris.example:8090/?login_code=BCDF-GHJK");
            var left = item("signInCountdown");
            verify(left.visible);
            compare(left.text, "Waiting for an approval… (5:00)");
            verify(item("signInDeviceHelp").text.indexOf("approve this code") > 0);
            checkFits();
            shot("device-360x480");
            // Counts down by itself, and follows the bridge when it counts.
            tryCompare(left, "text", "Waiting for an approval… (4:59)", 3000);
            var next = device();
            next.expiresIn = 65;
            home.put({ signIn: next });
            compare(left.text, "Waiting for an approval… (1:05)");
            mouseClick(item("signInCancel"));
            compare(home.calls[2], ["cancelSignIn"]);
            home.put({ signIn: signIn({}) });
            verify(item("signInPasswordForm").visible);
            verify(!item("signInDeviceForm").visible);
        }

        // The page that asks is opened in this computer's browser, once for
        // each code: a browser that is signed in needs one click.
        function test_sign_in_with_the_browser() {
            make(360, 480);
            var opened = [];
            view.openLink = function (link) { opened.push(link); };
            type("signInServer", "192.168.1.10:8090");
            mouseClick(item("signInWithBrowser"));
            compare(home.calls, [["setServer", "192.168.1.10:8090"], ["signInDevice"]]);
            // A question about the server first: nothing is opened for it.
            home.put({ server: "http://192.168.1.10:8090", signIn: signIn({ step: "unencrypted" }) });
            home.put({ busy: true, signIn: signIn({ step: "device" }) });
            compare(opened, []);
            home.put({ busy: false, signIn: device() });
            compare(opened, ["https://lunaris.example:8090/?login_code=BCDF-GHJK"]);
            compare(item("signInTitle").text, "Sign in with the browser");
            compare(item("signInCode").text, "BCDF-GHJK");
            verify(!item("signInQrFrame").visible);
            checkFits();
            shot("browser-360x480");
            // The bridge's own count is no new code.
            var next = device();
            next.expiresIn = 1;
            home.put({ signIn: next });
            compare(opened.length, 1);
            mouseClick(item("signInOpenBrowser"));
            compare(opened.length, 2);
            // A new code after this one ran out: its page.
            tryVerify(function () { return item("signInNewCode").visible; }, 3000);
            verify(!item("signInOpenBrowser").visible);
            mouseClick(item("signInNewCode"));
            var fresh = device();
            fresh.code = "JKLM-NPQR";
            fresh.link = "https://lunaris.example:8090/?login_code=JKLM-NPQR";
            home.put({ signIn: fresh });
            compare(opened[2], fresh.link);
            // Cancelled, then with a code for another device: no browser.
            mouseClick(item("signInCancel"));
            home.put({ signIn: signIn({}) });
            mouseClick(item("signInWithCode"));
            home.put({ signIn: device() });
            compare(opened.length, 3);
            verify(item("signInQrFrame").visible);
            verify(!item("signInOpenBrowser").visible);
            I18n.lang = "vi";
            view.browserWanted = true;
            home.put({ signIn: device() });
            checkFits();
            shot("browser-vi-360x480");
        }

        function test_expired_code_offers_a_new_one() {
            make(360, 480, { server: "https://lunaris.example:8090" });
            var d = device();
            d.expiresIn = 1;
            home.put({ signIn: d });
            verify(!item("signInNewCode").visible);
            tryCompare(item("signInCountdown"), "text", "The code has expired.", 3000);
            verify(!item("signInCode").visible);
            verify(!item("signInQrFrame").visible);
            shot("device-expired-360x480");
            mouseClick(item("signInNewCode"));
            compare(home.calls, [["signInDevice"]]);
        }

        function test_busy_disables_the_buttons() {
            make(360, 480, { server: "https://lunaris.example:8090" });
            verify(item("signInSubmit").enabled);
            verify(!item("signInBusy").visible);
            item("signInUser").text = "alice";
            item("signInPassword").text = "pw";
            home.put({ busy: true });
            verify(!item("signInSubmit").enabled);
            verify(!item("signInWithCode").enabled);
            verify(item("signInBusy").visible);
            mouseClick(item("signInSubmit"));
            mouseClick(item("signInPassword"));
            keyClick(Qt.Key_Return);
            compare(home.calls, []);
            checkFits();
            shot("busy-360x480");
            home.put({ busy: false });
            verify(item("signInSubmit").enabled);
        }

        function test_errors_are_shown() {
            make(360, 480, { server: "https://lunaris.example:8090" });
            var error = item("signInError");
            verify(!error.visible);
            home.put({ error: "Cannot reach the server" });
            verify(error.visible);
            compare(error.text, "Cannot reach the server");
            verify(Qt.colorEqual(error.color, Theme.danger));
            // The sign-in's own message comes first.
            home.put({ signIn: signIn({ error: "Invalid username or password" }) });
            compare(error.text, "Invalid username or password");
            checkFits();
            shot("error-360x480");
            home.put({ error: "", signIn: signIn({}) });
            verify(!error.visible);
        }

        function test_layout_fits_from_small_to_large() {
            // The longest form with a two-line error, at the smallest size.
            make(360, 480, { server: "https://lunaris.example:8090",
                             signIn: signIn({ error: "Too many sign-in attempts. Try again in a few minutes." }) });
            checkFits();
            compare(item("signInCard").width, 360 - 32);
            cleanup();

            Theme.mode = "light";
            make(360, 480, { server: "https://lunaris.example:8090" });
            checkFits();
            shot("light-360x480");
            cleanup();

            Theme.mode = "dark";
            make(900, 720, { server: "https://lunaris.example:8090" });
            checkFits();
            var card = item("signInCard");
            compare(card.width, 400);
            var at = card.mapToItem(view, 0, 0);
            fuzzyCompare(at.x + card.width / 2, 450, 1);
            fuzzyCompare(at.y + card.height / 2, 360, 1);
            shot("idle-900x720");
            home.put({ signIn: device() });
            checkFits();
            shot("device-900x720");
        }

        function certificate() {
            return signIn({ step: "certificate", fingerprint: "3fa9c2d17b6e4f0a9c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f60718293a4b5c6d7" });
        }

        function test_a_server_with_its_own_certificate_is_asked_about() {
            make(360, 480);
            type("signInServer", "lunaris.example");
            type("signInUser", "alice");
            type("signInPassword", "s3cret");
            mouseClick(item("signInSubmit"));
            // The server showed a certificate the system does not trust.
            home.put({ server: "https://lunaris.example:8443", signIn: certificate() });
            wait(50);
            verify(item("signInCertificateForm").visible);
            verify(!item("signInPasswordForm").visible);
            compare(item("signInTitle").text, "Is this your server?");
            compare(item("signInServerLine").text, "https://lunaris.example:8443");
            // Upper case, in groups of four, four groups to a line.
            compare(item("signInFingerprint").text,
                    "3FA9 C2D1 7B6E 4F0A\n9C1D 2E3F 4A5B 6C7D\n8E9F 0A1B 2C3D 4E5F\n6071 8293 A4B5 C6D7");
            // It says that this is expected, and what to compare with.
            verify(item("signInCertificateWhy").text.indexOf("That is expected") > 0);
            verify(item("signInCertificateHow").text.indexOf("Continue only if they are the same") > 0);
            // Enter does not agree by itself: Cancel has the focus.
            verify(item("signInCertificateCancel").activeFocus);
            checkFits();
            shot("certificate-360x480");

            home.calls = [];
            mouseClick(item("signInTrust"));
            compare(home.calls, [["trustCertificate"]]);
            mouseClick(item("signInCertificateCancel"));
            compare(home.calls, [["trustCertificate"], ["cancelSignIn"]]);
            // Back on the form, with what was typed (never the password).
            home.put({ signIn: signIn({}) });
            wait(50);
            verify(item("signInPasswordForm").visible);
            compare(item("signInUser").text, "alice");
            compare(item("signInPassword").text, "");
        }

        function test_the_certificate_question_waits_while_busy_and_fits_in_vietnamese() {
            make(360, 480, { server: "https://lunaris.example:8443", busy: true, signIn: certificate() });
            verify(!item("signInTrust").enabled);
            mouseClick(item("signInTrust"));
            compare(home.calls, []);
            cleanup();
            I18n.lang = "vi";
            make(360, 560, { server: "https://lunaris.example:8443", signIn: certificate() });
            checkFits();
            shot("certificate-vi-360x560");
            cleanup();
            Theme.mode = "light";
            make(900, 720, { server: "https://lunaris.example:8443", signIn: certificate() });
            checkFits();
            shot("certificate-light-900x720");
        }

        function test_a_server_without_encryption_is_asked_about_before_the_password_goes() {
            make(360, 480);
            type("signInServer", "192.168.1.10:8090");
            type("signInUser", "alice");
            type("signInPassword", "s3cret");
            mouseClick(item("signInSubmit"));
            // Only plain HTTP found the server: nothing was sent yet.
            home.put({ server: "http://192.168.1.10:8090", signIn: signIn({ step: "unencrypted" }) });
            wait(50);
            verify(item("signInUnencryptedForm").visible);
            verify(!item("signInPasswordForm").visible);
            verify(!item("signInCertificateForm").visible);
            compare(item("signInTitle").text, "This connection is not encrypted");
            // The address with its scheme, so "http" is seen.
            compare(item("signInServerLine").text, "http://192.168.1.10:8090");
            verify(item("signInServerLine").visible);
            verify(item("signInUnencryptedWhy").text.indexOf("plain HTTP") > 0);
            verify(item("signInUnencryptedHow").text.indexOf("https://") > 0);
            // Enter does not agree by itself: Cancel has the focus.
            verify(item("signInUnencryptedCancel").activeFocus);
            checkFits();
            shot("unencrypted-360x480");

            home.calls = [];
            keyClick(Qt.Key_Return);
            verify(home.calls.length === 0 || home.calls[0][0] === "cancelSignIn", "Enter never agrees");
            home.calls = [];
            mouseClick(item("signInUnencrypted"));
            compare(home.calls, [["acceptUnencrypted"]]);
            mouseClick(item("signInUnencryptedCancel"));
            compare(home.calls, [["acceptUnencrypted"], ["cancelSignIn"]]);
            // While the sign-in is on its way, no second yes.
            home.calls = [];
            home.put({ busy: true });
            verify(!item("signInUnencrypted").enabled);
            mouseClick(item("signInUnencrypted"));
            compare(home.calls, []);
            // Back on the form, with what was typed (never the password).
            home.put({ busy: false, signIn: signIn({}) });
            wait(50);
            verify(item("signInPasswordForm").visible);
            compare(item("signInUser").text, "alice");
            compare(item("signInPassword").text, "");

            cleanup();
            I18n.lang = "vi";
            make(360, 480, { server: "http://192.168.1.10:8090", signIn: signIn({ step: "unencrypted" }) });
            compare(item("signInTitle").text, "Kết nối này không được mã hoá");
            checkFits();
            shot("unencrypted-vi-360x480");
        }

        function test_vietnamese_fits() {
            I18n.lang = "vi";
            make(360, 480, { server: "https://lunaris.example:8090", signIn: device() });
            checkFits();
            shot("device-vi-360x480");
            home.put({ signIn: signIn({}) });
            checkFits();
            shot("idle-vi-360x480");
        }
    }
}
