import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// The home window's pages: beside them with their names, only icons in a
// smaller window, along the bottom in a very narrow one. Over them, this
// computer's ID and password where there is room (HerePanel). Under them,
// whether this computer can be reached and who is connected to it.
Rectangle {
    id: bar
    /// "connect" | "here" | "settings"
    property string page: "connect"
    /// "wide" | "icons" | "bottom"
    property string shape: "wide"
    property bool sharing: false
    property bool online: false
    property int viewers: 0
    signal picked(string page)
    /// For this computer's ID and password, over the pages.
    property var home: null
    /// They are here: beside the pages, and tall enough for both.
    readonly property bool panelHere: wide && height >= 520

    readonly property bool low: shape === "bottom"
    readonly property bool wide: shape === "wide"
    implicitWidth: wide ? 272 : 64
    implicitHeight: 60
    color: Theme.side

    Rectangle {
        color: Theme.border
        anchors.right: parent.right
        anchors.top: parent.top
        width: bar.low ? parent.width : 1
        height: bar.low ? 1 : parent.height
    }

    readonly property var pages: [
        { id: "connect", icon: "link", label: "Connect" },
        { id: "here", icon: "monitor", label: "This computer" },
        { id: "settings", icon: "settings", label: "Settings" }
    ]

    component Page: AbstractButton {
        id: item
        property var page: ({})
        readonly property bool on: bar.page === page.id
        objectName: "nav-" + page.id
        implicitHeight: bar.low ? 58 : 42
        hoverEnabled: true
        text: I18n.t(page.label)
        Accessible.name: text
        Accessible.role: Accessible.PageTab
        Accessible.selected: on
        onClicked: bar.picked(page.id)
        ToolTip.visible: bar.shape === "icons" && hovered
        ToolTip.text: text
        ToolTip.delay: 400
        background: Rectangle {
            radius: bar.low ? 0 : Theme.radius
            color: item.on && !bar.low ? Theme.accentA(0.14) : item.hovered ? Theme.surface2 : "transparent"
            border.width: item.visualFocus ? 2 : 0
            border.color: Theme.accent
        }
        contentItem: Item {
            Icon {
                id: glyph
                name: item.page.icon
                size: 19
                color: item.on ? Theme.accentFg : Theme.textMuted
                x: bar.wide ? 12 : Math.round((parent.width - width) / 2)
                y: bar.low ? 9 : Math.round((parent.height - height) / 2)
            }
            Text {
                visible: bar.shape !== "icons"
                text: item.text
                color: item.on ? (bar.low ? Theme.accentFg : Theme.textStrong) : Theme.text
                font.pixelSize: bar.low ? 11 : 14
                font.weight: item.on ? Font.DemiBold : Font.Medium
                elide: Text.ElideRight
                horizontalAlignment: bar.low ? Text.AlignHCenter : Text.AlignLeft
                x: bar.low ? 2 : 43
                y: bar.low ? 34 : Math.round((parent.height - height) / 2)
                width: bar.low ? parent.width - 4 : parent.width - 50
            }
        }
    }

    Column {
        id: brand
        visible: !bar.low
        x: 0; y: 16
        width: parent.width
        Row {
            x: bar.wide ? 20 : Math.round((bar.width - 28) / 2)
            spacing: 10
            BrandMark { anchors.verticalCenter: parent.verticalCenter; size: 20 }
            Text { visible: bar.wide; anchors.verticalCenter: parent.verticalCenter; text: "Lunaris"; color: Theme.textStrong; font.pixelSize: 16; font.weight: Font.Bold }
        }
    }

    HerePanel {
        id: panel
        objectName: "navPanel"
        visible: bar.visible && bar.panelHere
        x: 20; y: 62
        width: bar.width - 40
        beside: true
        home: bar.home
        onSettingsRequested: bar.picked("here")
    }
    Rectangle { visible: panel.visible; x: 20; y: panel.y + panel.height + 18; width: bar.width - 40; height: 1; color: Theme.border }

    GridLayout {
        x: bar.low ? 0 : 10
        y: bar.low ? 1 : panel.visible ? panel.y + panel.height + 32 : 62
        width: bar.low ? parent.width : parent.width - 20
        columns: bar.low ? bar.pages.length : 1
        columnSpacing: 0
        rowSpacing: 4
        Repeater {
            model: bar.low ? bar.pages : bar.pages.slice(0, 2)
            Page {
                required property var modelData
                page: modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
            }
        }
    }
    // The settings of the app are the last thing in it.
    Loader {
        active: !bar.low
        anchors { left: parent.left; right: parent.right; bottom: foot.visible ? foot.top : parent.bottom; leftMargin: 10; rightMargin: 10; bottomMargin: foot.visible ? 2 : 10 }
        sourceComponent: Page { page: bar.pages[2] }
    }

    // Whether this computer can be reached, and by whom it is now.
    AbstractButton {
        id: foot
        objectName: "navState"
        // (Over the pages it says so itself.)
        visible: !bar.low && (!bar.panelHere || bar.viewers > 0)
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 10 }
        implicitHeight: 44
        hoverEnabled: true
        readonly property string words: bar.viewers === 1 ? I18n.t("1 person connected")
            : bar.viewers > 1 ? I18n.t("%1 people connected").arg(bar.viewers)
            : !bar.sharing ? I18n.t("Not shared by ID") : bar.online ? I18n.t("Ready for connections") : I18n.t("Connecting to Lunadesk…")
        text: words
        Accessible.name: words
        onClicked: bar.picked("here")
        ToolTip.visible: !bar.wide && hovered
        ToolTip.text: words
        ToolTip.delay: 400
        background: Rectangle { radius: Theme.radius; color: foot.hovered ? Theme.surface2 : "transparent" }
        contentItem: Item {
            Rectangle {
                id: dot
                width: 9; height: 9; radius: 5
                x: bar.wide ? 6 : Math.round((parent.width - width) / 2)
                anchors.verticalCenter: parent.verticalCenter
                color: bar.viewers > 0 ? Theme.accent : !bar.sharing ? Theme.textSubtle : bar.online ? Theme.success : Theme.warning
            }
            Text {
                visible: bar.wide
                anchors { left: dot.right; leftMargin: 10; right: parent.right; verticalCenter: parent.verticalCenter }
                text: foot.words
                color: Theme.textMuted
                font.pixelSize: 12
                elide: Text.ElideRight
            }
        }
    }
}
