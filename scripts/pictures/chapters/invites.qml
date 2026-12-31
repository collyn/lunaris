import QtQuick
import QtQuick.Controls
import QtTest
import "../../../approval-helper/qml"

// The question at the computer when a guest opens a link (the tray's own
// window: approval-helper/qml/ApprovalDialog.qml, with a made-up guest).
Item {
    id: root
    width: 480
    height: 230
    QtObject {
        id: bridge
        function approvals() { return JSON.stringify([{ id: "1", kind: "screen", requester: "Guest (may control) \"Tom\", invited by admin", timeout_s: 30 }]); }
        function answerApproval(id, yes) {}
        function notify(title, text, ms) {}
    }
    QtObject {
        id: win
        property bool visible: true
        property int visibility: 2
        function show() {} function showNormal() {} function raise() {} function requestActivate() {} function alert(ms) {}
    }
    Rectangle { anchors.fill: parent; color: Theme.surface2 }
    ApprovalDialog { id: dialog; agentBridge: bridge; hostWindow: win }
    Component { id: logo; Image { source: "../../../client-qml/qml/mark-dark.png"; fillMode: Image.PreserveAspectFit; smooth: true; mipmap: true } }
    TestCase {
        name: "Pictures"
        when: windowShown
        function test_question() {
            tryVerify(function () { return dialog.opened; });
            // The mark is in the program's own resources: the same one from its file.
            var at = dialog.contentItem.children[0].children[0];
            logo.createObject(at, { width: 24, height: 17, x: 8, y: 12 });
            wait(500);
            var lang = Qt.locale().name.indexOf("vi") === 0 ? "vi" : "en";
            grabImage(root.Window.window.contentItem).save(String(Qt.resolvedUrl("../out")).replace(/^file:\/\//, "") + "/invites-question-" + lang + ".png");
            console.log("picture", "question", lang);
        }
    }
}
