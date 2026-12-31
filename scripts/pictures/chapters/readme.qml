import QtQuick
import "../kit"

// The app's pictures in the README.
Item {
    width: 200
    height: 100
    Shots {
        chapter: "readme"
        function test_home() { size(1280, 560); shot("app-computers"); }
        function test_this_computer() { size(1300, 790); page("here"); shot("app-this-computer"); }
        function test_session() {
            size(1280, 760);
            session(1, "Studio Mac", "design");
            session(2, "Office PC", "work");
            shot("app-session");
        }
    }
}
