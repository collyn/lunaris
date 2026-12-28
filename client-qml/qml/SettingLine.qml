import QtQuick
import QtQuick.Layouts

// A name with its explanation, and its control: beside it, or under it
// where there is little room.
GridLayout {
    id: line
    property string title: ""
    property string hint: ""
    default property alias control: slot.data
    readonly property bool stacked: width > 0 && width < 420 && slot.implicitWidth > 120
    Layout.fillWidth: true
    columns: stacked ? 1 : 2
    columnSpacing: 16
    rowSpacing: 8
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2
        Text { Layout.fillWidth: true; text: line.title; textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 14; font.weight: Font.Medium; wrapMode: Text.WordWrap }
        Text { Layout.fillWidth: true; visible: text !== ""; text: line.hint; textFormat: Text.PlainText; color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
    }
    RowLayout { id: slot; spacing: 8; Layout.alignment: Qt.AlignVCenter }
}
