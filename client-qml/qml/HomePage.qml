import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// A page of the home window: its title, then its blocks one under the
// other, scrolled when they do not fit.
Item {
    id: page
    property string title: ""
    default property alias body: column.data
    readonly property bool narrow: width < 600
    // The widest its blocks get; a page of two columns (PageColumns) has more.
    property int widest: 760

    Rectangle { anchors.fill: parent; color: Theme.bg }
    Flickable {
        id: scroller
        objectName: "pageScroller"
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: column.implicitHeight + 48
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        ScrollBar.vertical: ScrollBar { policy: scroller.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
        ColumnLayout {
            id: column
            x: Math.max(page.narrow ? 12 : 28, Math.round((scroller.width - width) / 2))
            y: 24
            width: Math.min(scroller.width - (page.narrow ? 24 : 56), page.widest)
            spacing: 16
            Text { Layout.fillWidth: true; Layout.bottomMargin: 4; text: page.title; color: Theme.textStrong; font.pixelSize: 24; font.weight: Font.Bold; wrapMode: Text.WordWrap }
        }
    }
}
