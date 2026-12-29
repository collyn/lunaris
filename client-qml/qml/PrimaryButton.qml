import QtQuick
import QtQuick.Controls

Button {
    id: pb
    /// What it does cannot be taken back.
    property bool danger: false
    /// The side on which another button follows without a gap: "", "left" or "right".
    property string joined: ""
    hoverEnabled: true
    implicitHeight: 36
    leftPadding: 18
    rightPadding: 18
    contentItem: Text {
        text: pb.text
        color: pb.enabled ? Theme.textOnAccent : Theme.textSubtle
        font.pixelSize: 14
        font.weight: Font.DemiBold
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    background: Item {
        clip: pb.joined !== ""
        Rectangle {
            // (Corners of their own need Qt 6.7: the joined side is cut off.)
            x: pb.joined === "left" ? -radius : 0
            width: parent.width + (pb.joined !== "" ? radius : 0)
            height: parent.height
            radius: Theme.radiusSm
            color: !pb.enabled ? Theme.surface3 : pb.danger ? (pb.down || pb.hovered ? Qt.darker(Theme.danger, 1.45) : Qt.darker(Theme.danger, 1.25)) : (pb.down || pb.hovered ? Theme.accentHover : Theme.accent)
        }
    }
}
