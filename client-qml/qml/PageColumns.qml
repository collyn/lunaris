import QtQuick
import QtQuick.Layouts

// The blocks of a home page side by side in two columns where there is
// room, else one under the other: `first` ones, then `second`.
GridLayout {
    id: grid
    property alias first: leftColumn.data
    property alias second: rightColumn.data
    readonly property bool two: width >= 840
    readonly property real each: two ? Math.floor((width - columnSpacing) / 2) : width
    Layout.fillWidth: true
    // (Else the columns' own most would hold the page at its first width.)
    Layout.maximumWidth: Number.POSITIVE_INFINITY
    columns: two ? 2 : 1
    columnSpacing: 16
    rowSpacing: 16
    ColumnLayout { id: leftColumn; Layout.preferredWidth: grid.each; Layout.maximumWidth: grid.each; Layout.alignment: Qt.AlignTop; spacing: 16 }
    ColumnLayout { id: rightColumn; Layout.preferredWidth: grid.each; Layout.maximumWidth: grid.each; Layout.alignment: Qt.AlignTop; spacing: 16 }
}
