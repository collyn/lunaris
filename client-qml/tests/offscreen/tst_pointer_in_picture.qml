import QtQuick
import QtTest

// main.qml itself, off screen, with the stand-ins of stubs/: the viewer's
// own pointer is hidden while a button is held and the host draws its
// pointer into the picture. Either the host says so (a Windows host while a
// window is moved), or the client found the pointer in the decoded picture
// (pointerInPictureUpdated with found). The host's "maybe" alone hides
// nothing. A host whose pointer is part of its picture for the whole session
// (pointerAlwaysInPictureUpdated: a Sunshine source) gets no pointer at all
// over the picture, button or not, pointer locked or not.
Item {
    id: root
    width: 200
    height: 100

    TestCase {
        name: "PointerInPicture"
        when: windowShown

        property var app: null
        property var bridge: null

        function init() {
            var component = Qt.createComponent("../../qml/main.qml");
            compare(component.status, Component.Ready, component.errorString());
            app = component.createObject(null);
            verify(app !== null);
            bridge = findChild(app, "bridge");
            verify(bridge !== null);
        }

        function cleanup() {
            if (app) app.destroy();
            app = null;
        }

        function test_maybe_alone_hides_nothing() {
            bridge.hostOsUpdated("Windows");
            app.session.hostCursorMouseDown = true;
            bridge.hostCursorUpdated(100, 100, true, "arrow", false);
            bridge.pointerInPictureUpdated(true, false);
            verify(app.session.pointerMaybeInPicture);
            verify(!app.session.pointerFoundInPicture);
            verify(!app.session.shouldHidePredictedCursor(), "only \"maybe\": the viewer's pointer stays");
        }

        function test_found_hides_while_the_button_is_held_data() {
            // Whatever the host's system is said to be: the picture was looked at.
            return [{ tag: "windows" }, { tag: "linux" }, { tag: "unknown" }];
        }

        function test_found_hides_while_the_button_is_held(data) {
            bridge.hostOsUpdated(data.tag);
            bridge.hostCursorUpdated(100, 100, true, "arrow", false);
            verify(!app.session.shouldHidePredictedCursor());

            app.session.hostCursorMouseDown = true;
            verify(!app.session.shouldHidePredictedCursor());
            bridge.pointerInPictureUpdated(true, false);
            verify(!app.session.shouldHidePredictedCursor());
            bridge.pointerInPictureUpdated(true, true);
            verify(app.session.shouldHidePredictedCursor(), "found in the picture: hidden");

            // The host's "maybe" went false, or the button was let go: shown again.
            bridge.pointerInPictureUpdated(false, false);
            verify(!app.session.shouldHidePredictedCursor());
            bridge.pointerInPictureUpdated(true, true);
            verify(app.session.shouldHidePredictedCursor());
            app.session.hostCursorMouseDown = false;
            verify(!app.session.shouldHidePredictedCursor(), "no button held: never hidden");
        }

        function test_the_hosts_own_flag_still_hides() {
            bridge.hostOsUpdated("Windows");
            app.session.hostCursorMouseDown = true;
            bridge.hostCursorUpdated(100, 100, true, "arrow", true);
            verify(app.session.shouldHidePredictedCursor(), "in_window_move_size of a Windows host");
            bridge.hostCursorUpdated(100, 100, true, "arrow", false);
            verify(!app.session.shouldHidePredictedCursor());
            // As before, that flag counts for a Windows host only.
            bridge.hostOsUpdated("linux");
            bridge.hostCursorUpdated(100, 100, true, "arrow", true);
            verify(!app.session.shouldHidePredictedCursor());
        }

        // What the stream view shows as a pointer: the system's pointer in
        // the host's shape (HostCursor, blank while `hidden`), the mouse
        // area's own cursor shape when HostCursor is not driving it, and the
        // pointer drawn while the pointer is locked.
        function pointers() {
            var hostCursor = findChild(app, "hostCursor");
            var area = findChild(app, "streamMouseArea");
            var overlay = findChild(app, "hostCursorOverlay");
            verify(hostCursor !== null && area !== null && overlay !== null);
            return {
                // The system pointer over the picture is blank.
                systemBlank: hostCursor.active ? hostCursor.hidden : area.cursorShape === Qt.BlankCursor,
                drawn: overlay.visible
            };
        }

        // A Mac can say for a whole session that its pointer is hidden. Each
        // such message hid the viewer's pointer and the next move of the
        // mouse showed it: it flickered (2026-12-30). Unlocked, the pointer
        // under the person's own mouse stays, as on the web.
        function test_a_host_that_says_hidden_does_not_make_the_pointer_flicker() {
            bridge.hostOsUpdated("macos");
            app.session.isStreamMode = true;
            for (var i = 0; i < 5; i++) {
                app.session.updateLocalCursorPrediction(10 + i, 10);
                verify(!pointers().systemBlank);
                bridge.hostCursorUpdated(100 + i, 100, false, "arrow", false);
                verify(!pointers().systemBlank, "still shown after \"hidden\", message " + i);
            }
            // Locked, the host decides: a game hides the system's pointer.
            app.session.isPointerLocked = true;
            bridge.hostCursorUpdated(110, 100, true, "arrow", false);
            bridge.lockedCursorMoved(110, 100);
            verify(pointers().drawn);
            bridge.hostCursorUpdated(111, 100, false, "arrow", false);
            verify(!pointers().drawn);
            app.session.isPointerLocked = false;
        }

        function test_always_in_the_picture_shows_no_pointer_data() {
            // Whatever the host's system is said to be (a Sunshine host does not say).
            return [{ tag: "unknown" }, { tag: "windows" }, { tag: "linux" }];
        }

        function test_always_in_the_picture_shows_no_pointer(data) {
            bridge.hostOsUpdated(data.tag);
            app.session.isStreamMode = true;
            // The person's mouse is over the picture: an ordinary host gets a pointer.
            app.session.updateLocalCursorPrediction(10, 10);
            verify(app.session.localCursorVisible);
            verify(!app.session.shouldHidePredictedCursor());
            verify(!pointers().systemBlank, "an ordinary host: the host-shaped pointer");

            bridge.pointerAlwaysInPictureUpdated(true);
            verify(app.session.pointerAlwaysInPicture);
            // No button held, and neither of the other two flags.
            verify(!app.session.hostCursorMouseDown && !app.session.hostCursorInWindowMoveSize && !app.session.pointerFoundInPicture);
            verify(app.session.shouldHidePredictedCursor());
            verify(pointers().systemBlank, "absolute mode: no system pointer");
            verify(!pointers().drawn);

            // A cursor message that says "visible", a move, a button: still none.
            bridge.hostCursorUpdated(100, 100, true, "arrow", false);
            app.session.updateLocalCursorPrediction(20, 20);
            app.session.hostCursorMouseDown = true;
            verify(pointers().systemBlank);
            verify(!pointers().drawn);
            app.session.hostCursorMouseDown = false;
            verify(pointers().systemBlank);

            // "Show local cursor": still none over the picture.
            app.session.hideLocalCursor = false;
            verify(pointers().systemBlank, "show local cursor: no system pointer either");
            verify(!pointers().drawn);
            app.session.hideLocalCursor = true;

            // Pointer locked (relative mode): none drawn.
            app.session.isPointerLocked = true;
            verify(pointers().systemBlank, "pointer locked: no system pointer");
            verify(!pointers().drawn, "pointer locked: no drawn pointer");
            app.session.isPointerLocked = false;

            // The session ends: the next one starts as an ordinary host's.
            app.session.isStreamMode = false;
            verify(!app.session.pointerAlwaysInPicture);
            verify(!app.session.shouldHidePredictedCursor());
        }

        function test_an_ordinary_host_keeps_its_pointers() {
            bridge.hostOsUpdated("linux");
            app.session.isStreamMode = true;
            bridge.pointerAlwaysInPictureUpdated(false);
            bridge.hostCursorUpdated(100, 100, true, "arrow", false);
            app.session.updateLocalCursorPrediction(10, 10);
            verify(!app.session.pointerAlwaysInPicture);
            verify(!pointers().systemBlank, "the host-shaped system pointer");
            // Pointer locked: the pointer is drawn.
            app.session.isPointerLocked = true;
            verify(pointers().drawn, "pointer locked: the drawn pointer");
            app.session.isPointerLocked = false;
            app.session.isStreamMode = false;
        }

        // The game mouse moves the host's pointer: while the pointer is
        // locked one cursor is drawn, where the host says (the Windows
        // desktop), and none while the host's is hidden (a game that draws
        // its own into the picture).
        // What the bridge does with each of the host's positions: the
        // position, then the locked pointer's (locked_pointer.rs: the host's,
        // moved on by the moves it has not applied yet; none here).
        function hostCursor(x, y, visible, kind, inWindowMoveSize) {
            bridge.hostCursorUpdated(x, y, visible, kind, inWindowMoveSize);
            bridge.lockedCursorMoved(x, y);
        }

        function test_the_game_mouse_draws_the_hosts_pointer_where_it_is() {
            bridge.hostOsUpdated("windows");
            app.session.isStreamMode = true;
            app.session.gameMouseOn = true;
            app.session.isPointerLocked = true;
            hostCursor(100, 50, true, "arrow", false);
            verify(!app.session.shouldHidePredictedCursor());
            verify(pointers().drawn, "the host's pointer is drawn");
            compare(app.session.localCursorX, 100);
            compare(app.session.localCursorY, 50);
            // A locked move is drawn on the hand at once (the bridge adds it
            // to the host's position), then put back where the host says.
            bridge.lockedCursorMoved(140, 90);
            compare(app.session.localCursorX, 140);
            compare(app.session.localCursorY, 90);
            hostCursor(300, 200, true, "arrow", false);
            compare(app.session.localCursorX, 300);
            compare(app.session.localCursorY, 200);
            // A window dragged with the pointer locked: Windows draws its
            // pointer into the picture, and the buttons of a locked pointer
            // do not pass the stream's mouse area (hostCursorMouseDown stays
            // false): one pointer, the one in the picture.
            verify(!app.session.hostCursorMouseDown);
            hostCursor(300, 200, true, "arrow", true);
            verify(app.session.shouldHidePredictedCursor());
            verify(!pointers().drawn, "the pointer in the picture only");
            hostCursor(320, 210, true, "arrow", false);
            verify(pointers().drawn, "drawn again after the drag");
            // In a game: hidden on the host, so none drawn.
            hostCursor(300, 200, false, "arrow", false);
            verify(!pointers().drawn, "the game's pointer only");
            app.session.isPointerLocked = false;
            app.session.gameMouseOn = false;
            app.session.isStreamMode = false;
        }
    }
}
