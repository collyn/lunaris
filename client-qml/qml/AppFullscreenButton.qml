import QtQuick
import QtQuick.Controls

// Full screen (F11) for an application's window: a small tab at the middle
// of its top edge. The window of the other computer draws its own title bar
// in the picture, with its buttons at the right (Windows, Linux) or the left
// (macOS): the tab stays clear of both, and low enough to leave the rest of
// the title bar to be pressed.
Rectangle {
    id: tab
    property bool full: false
    /// The picture's place in the window.
    property real pictureX: 0
    property real pictureY: 0
    property real pictureWidth: 0
    readonly property bool hovered: area.containsMouse
    signal pressed()
    // Three title bar buttons, also of a computer scaled to 200 %.
    readonly property real buttonsRoom: 280
    x: Math.max(0, pictureX) + Math.max(0, Math.min((pictureWidth - width) / 2, pictureWidth - buttonsRoom - width))
    y: Math.max(0, pictureY)
    width: 44
    height: 16
    radius: 6
    color: area.containsMouse ? "#f0303030" : "#b0202020"
    border.color: "#40ffffff"
    border.width: 1
    Icon {
        anchors.centerIn: parent
        name: tab.full ? "fullscreenExit" : "fullscreen"
        color: "white"
        size: 12
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: tab.pressed()
    }
    Accessible.role: Accessible.Button
    Accessible.name: tab.full ? I18n.t("Exit full screen (F11)") : I18n.t("Full screen (F11)")
    ToolTip.visible: area.containsMouse
    ToolTip.delay: 600
    ToolTip.text: Accessible.name
}
