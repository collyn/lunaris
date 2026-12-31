import QtQuick
import "../kit"

// Two cures in the app: what a Mac has not allowed yet, the decoder.
Item {
    width: 200
    height: 100
    Shots {
        chapter: "troubleshooting"
        function test_mac() {
            size(900, 400);
            home.putMachine({ missing: ["screen_recording", "accessibility"] });
            page("here");
            shot("mac");
        }
        function test_decoder() {
            size(900, 700);
            home.streams = { a: { width: 1920, height: 1080, fps: 60, bitrate: 0, codec: "auto", own: false } };
            mouseClick(part("more-a"));
            tryVerify(function () { return part("hostMenuStream").visible; });
            wait(250);
            mouseClick(part("hostMenuStream"));
            tryVerify(function () { return part("hostStream").opened; });
            wait(300);
            mouseClick(part("hostStreamMore"));
            wait(500);
            var pane = part("hostStreamPane");
            pane.contentY = pane.contentHeight - pane.height;
            shot("decoder");
        }
    }
}
