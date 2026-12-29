import QtQuick
import QtTest
import "../../qml"

// An application's window: its full screen button never lies over the title
// bar buttons the other computer drew in the picture.
Item {
    id: root
    width: 1000
    height: 120
    AppFullscreenButton { id: button; pictureWidth: 1000 }
    SignalSpy { id: presses; target: button; signalName: "pressed" }
    TestCase {
        name: "AppFullscreenButton"
        when: windowShown
        function test_clear_of_the_title_bar_buttons_data() {
            return [{ tag: "large", w: 2560, x: 0 }, { tag: "usual", w: 1000, x: 0 }, { tag: "beside a black bar", w: 700, x: 100 }, { tag: "small", w: 420, x: 0 }];
        }
        function test_clear_of_the_title_bar_buttons(data) {
            button.pictureWidth = data.w; button.pictureX = data.x;
            verify(button.x >= data.x);
            verify(button.x + button.width <= data.x + data.w - 280, "close, maximise and minimise of a computer at 200 %");
            if (data.w >= 700) verify(button.x - data.x > 100, "a Mac's are at the left");
        }
        function test_a_press() {
            button.pictureWidth = 1000; button.pictureX = 0;
            mouseClick(root, 500, 8);
            compare(presses.count, 1);
            mouseClick(root, 980, 8);
            compare(presses.count, 1, "the close button's place");
            button.pictureWidth = 100;
            compare(button.x, 0);
        }
    }
}
