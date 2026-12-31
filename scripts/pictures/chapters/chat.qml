import QtQuick
import "../kit"
import "../../../client-qml/qml"

// The pictures of the page "Chat" (the app).
Item {
    width: 200
    height: 100
    Shots {
        id: kit
        chapter: "chat"
        function say(en, vi) { return lang === "vi" ? vi : en; }

        function test_app() {
            size(1180, 620);
            var view = session(1, "Office PC", "work");
            wait(800);
            mouseClick(findChild(view, "simpleChatButton"));
            var panel = findChild(view, "chatPanel");
            tryCompare(panel, "visible", true);
            var b = view.bridge, now = new Date(2026, 9, 14, 10, 20).getTime();
            panel.hostName = "Office PC";
            b.chatConnected = true;
            b.chatReceive({ id: "1", text: say("Hello, I will set up the printer for you.", "Chào bạn, mình sẽ cài máy in giúp bạn nhé."), from: "alice", fromHost: false, mine: true, sentAt: now });
            b.chatReceive({ id: "2", text: say("Thank you! It is the one in the hall.", "Cảm ơn bạn! Là máy in ở sảnh."), from: "Mai", fromHost: true, mine: false, sentAt: now + 60000 });
            b.chatReceive({ id: "3", text: "", file: { name: say("Old settings.pdf", "Cài đặt cũ.pdf"), size: 734003, path: "C:\\Users\\Mai\\Documents\\x.pdf" }, from: "Mai", fromHost: true, mine: false, sentAt: now + 90000 });
            wait(500);
            mark([findChild(view, "simpleChatButton"), findChild(panel, "chatBrowseButton"), findChild(panel, "chatAttachButton")]);
            shot("app");
        }
    }
}
