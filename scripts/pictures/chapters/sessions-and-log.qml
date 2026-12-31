import QtQuick
import "../kit"

// Who is connected, seen from the session bar of the app.
Item {
    width: 200
    height: 100
    Shots {
        chapter: "sessions-and-log"
        function test_sessions() {
            size(1100, 520);
            var view = session(1, "Office PC", "work");
            wait(300);
            var bar = barOf(view);
            verify(bar !== null);
            bar.menu = "more";
            wait(300);
            bar.openSessions();
            bar.sessions = [
                { id: "c0", name: "alice", client: "app", ip: "192.168.1.10", started_ms: Date.now() - 12 * 60000, you: true },
                { id: "c1", name: "minh", client: "web", ip: "192.168.1.77", started_ms: Date.now() - 65 * 60000, you: false }];
            bar.sessionsCanEnd = true;
            shot("app-sessions");
        }
        function barOf(item) {
            if (item.sessionsCanEnd !== undefined && item.openSessions !== undefined) return item;
            for (var i = 0; i < item.children.length; i++) {
                var b = barOf(item.children[i]);
                if (b) return b;
            }
            return null;
        }
    }
}
