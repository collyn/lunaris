import QtQuick
import QtQuick.Controls

// An application to press: its icon (or its first letter) over its name.
AbstractButton {
    id: tile
    property string name: ""
    property string icon64: ""
    property string iconName: ""
    property string tip: ""
    implicitWidth: 104
    implicitHeight: 104
    hoverEnabled: true
    opacity: enabled ? 1 : 0.5
    Accessible.role: Accessible.Button
    Accessible.name: tip !== "" ? tip : name
    ToolTip.visible: hovered && tip !== ""
    ToolTip.delay: 600
    ToolTip.text: tip
    background: Rectangle {
        radius: Theme.radiusSm
        color: tile.down ? Theme.surface3 : tile.hovered || tile.visualFocus ? Theme.surface2 : "transparent"
        border.color: tile.visualFocus ? Theme.accent : "transparent"
    }
    contentItem: Item {
        Rectangle {
            id: face
            anchors.horizontalCenter: parent.horizontalCenter
            y: 4
            width: 44; height: 44
            radius: Theme.radiusSm
            color: tile.icon64 !== "" ? "transparent" : Theme.surface3
            Image { anchors.fill: parent; visible: tile.icon64 !== ""; source: tile.icon64; fillMode: Image.PreserveAspectFit; sourceSize: Qt.size(96, 96); smooth: true }
            Icon { anchors.centerIn: parent; visible: tile.iconName !== ""; name: tile.iconName; size: 22; color: Theme.text }
            Text { anchors.centerIn: parent; visible: tile.icon64 === "" && tile.iconName === ""; text: (tile.name.trim().charAt(0) || "?").toUpperCase(); color: Theme.textStrong; font.pixelSize: 20; font.weight: Font.DemiBold }
        }
        Text {
            anchors { left: parent.left; right: parent.right; top: face.bottom; topMargin: 6 }
            horizontalAlignment: Text.AlignHCenter
            text: tile.name
            textFormat: Text.PlainText
            color: Theme.text
            font.pixelSize: 12
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
    }
}
