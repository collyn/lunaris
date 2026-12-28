import QtQuick
import QtQuick.Layouts

// A titled block of a home page, with room for a control beside the title.
Rectangle {
    id: card
    property string title: ""
    property alias head: headSlot.data
    default property alias body: inner.data
    Layout.fillWidth: true
    implicitHeight: column.implicitHeight + 36
    radius: Theme.radiusLg
    color: Theme.surface
    border.color: Theme.border
    ColumnLayout {
        id: column
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 18 }
        spacing: 14
        RowLayout {
            visible: card.title !== ""
            Layout.fillWidth: true
            spacing: 10
            Text { Layout.fillWidth: true; text: card.title; color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
            RowLayout { id: headSlot; spacing: 8 }
        }
        ColumnLayout { id: inner; Layout.fillWidth: true; spacing: 14 }
    }
}
