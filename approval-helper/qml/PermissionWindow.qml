import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

// macOS: the Lunaris agent lacks a privacy permission (Accessibility: the
// mouse, the keyboard and application windows; Screen & System Audio
// Recording: the picture and the sound). The agent says so in its status
// file (src/permissions.rs); this window comes up then, with a button to
// System Settings for each, and goes away once the agent has them (it
// starts again by itself to use one turned on, agent mac_permissions.rs).
// With the Lunaris app it is that app's page of this computer that comes up
// (client-qml/qml/ThisComputer.qml says the same): this window is for a Mac
// without it.
// "Later" hides it until something else is missing or the helper starts
// again (the next login).
Window {
    id: win
    required property var agentBridge

    title: win.t("Lunaris needs permission")
    width: 520
    height: content.implicitHeight + 48
    minimumWidth: 420
    color: Theme.bg
    visible: false
    flags: Qt.Window | Qt.WindowStaysOnTopHint

    property var missing: []
    property string agent: ""
    // The missing permissions "Later" was pressed for.
    property string dismissed: ""

    // ---- Texts (Vietnamese when the system is) ----
    readonly property bool vi: Qt.locale().name.indexOf("vi") === 0
    readonly property var viText: ({
        "Lunaris needs permission": "Lunaris cần được cấp quyền",
        "macOS has not allowed Lunaris yet. Turn on lunaris-agent in System Settings so the people you let in can see and control this Mac.":
            "macOS chưa cho phép Lunaris. Hãy bật lunaris-agent trong Cài đặt hệ thống để người bạn cho phép có thể xem và điều khiển máy Mac này.",
        "Accessibility": "Trợ năng (Accessibility)",
        "The mouse, the keyboard and application windows.": "Chuột, bàn phím và cửa sổ ứng dụng.",
        "Screen & System Audio Recording": "Ghi màn hình & âm thanh hệ thống",
        "The picture and the sound of this Mac.": "Hình ảnh và âm thanh của máy Mac này.",
        "Open System Settings": "Mở Cài đặt hệ thống",
        "Not in the list? Press +, then ⌘⇧G and paste:": "Không có trong danh sách? Bấm +, rồi ⌘⇧G và dán:",
        "Copy": "Sao chép",
        "Lunaris starts again by itself once it is allowed.": "Lunaris tự khởi động lại khi đã được cho phép.",
        "Later": "Để sau"
    })
    function t(text) {
        if (vi && viText[text] !== undefined) return viText[text];
        return text;
    }

    function refresh() {
        var state = {};
        try { state = JSON.parse(agentBridge.permissionState()); } catch (e) { state = {}; }
        var now = state.missing || [];
        agent = state.agent || "";
        var key = now.join(",");
        missing = now;
        if (now.length === 0) {
            dismissed = "";
            if (visible) hide();
        } else if (!visible && key !== dismissed) {
            if (agentBridge.permissionInApp()) { dismissed = key; return; }
            // In the middle of the screen, over the other windows.
            x = Screen.virtualX + (Screen.desktopAvailableWidth - width) / 2;
            y = Screen.virtualY + Math.max(40, (Screen.desktopAvailableHeight - height) / 3);
            show();
            raise();
            requestActivate();
        }
    }

    // Only macOS has these permissions.
    Timer {
        interval: 2000; repeat: true
        running: Qt.platform.os === "osx"
        triggeredOnStart: true
        onTriggered: win.refresh()
    }

    onClosing: (close) => { win.dismissed = win.missing.join(",") }

    ColumnLayout {
        id: content
        anchors.fill: parent
        anchors.margins: 24
        spacing: 16

        Text {
            Layout.fillWidth: true
            text: win.t("Lunaris needs permission")
            color: Theme.textStrong
            font.pixelSize: 18
            font.weight: Font.DemiBold
        }
        Text {
            Layout.fillWidth: true
            text: win.t("macOS has not allowed Lunaris yet. Turn on lunaris-agent in System Settings so the people you let in can see and control this Mac.")
            color: Theme.text
            font.pixelSize: 13
            wrapMode: Text.WordWrap
        }

        Repeater {
            model: win.missing
            delegate: Rectangle {
                id: card
                required property string modelData
                Layout.fillWidth: true
                implicitHeight: row.implicitHeight + 28
                radius: Theme.radiusLg
                color: Theme.surface
                border.width: 1
                border.color: Theme.border
                RowLayout {
                    id: row
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 12
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text {
                            Layout.fillWidth: true
                            text: card.modelData === "accessibility" ? win.t("Accessibility") : win.t("Screen & System Audio Recording")
                            color: Theme.textStrong
                            font.pixelSize: 14
                            font.weight: Font.DemiBold
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            Layout.fillWidth: true
                            text: card.modelData === "accessibility" ? win.t("The mouse, the keyboard and application windows.") : win.t("The picture and the sound of this Mac.")
                            color: Theme.textMuted
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }
                    Btn {
                        label: win.t("Open System Settings")
                        kind: "primary"
                        onClicked: win.agentBridge.openPermissionSettings(card.modelData)
                    }
                }
            }
        }

        Text {
            Layout.fillWidth: true
            text: win.t("Not in the list? Press +, then ⌘⇧G and paste:")
            color: Theme.textMuted
            font.pixelSize: 12
            wrapMode: Text.WordWrap
            visible: win.agent !== ""
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            visible: win.agent !== ""
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 34
                radius: Theme.radiusSm
                color: Theme.surface2
                border.width: 1
                border.color: Theme.border
                Text {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: Text.AlignVCenter
                    text: win.agent
                    color: Theme.text
                    font.family: "Menlo"
                    font.pixelSize: 11
                    elide: Text.ElideMiddle
                }
            }
            Btn { label: win.t("Copy"); onClicked: win.agentBridge.copyText(win.agent) }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                Layout.fillWidth: true
                text: win.t("Lunaris starts again by itself once it is allowed.")
                color: Theme.textSubtle
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
            Btn {
                label: win.t("Later")
                onClicked: { win.dismissed = win.missing.join(","); win.hide() }
            }
        }
    }

    // kind: "primary" | "secondary" (ManageWindow.qml's buttons)
    component Btn: Rectangle {
        id: btn
        property string label: ""
        property string kind: "secondary"
        signal clicked()
        implicitHeight: 34
        implicitWidth: btnLabel.implicitWidth + 28
        radius: Theme.radius
        color: kind === "primary" ? (ma.containsMouse ? Theme.accentHover : Theme.accent)
             : (ma.containsMouse ? Theme.surface3 : Theme.surface2)
        border.width: kind === "primary" ? 0 : 1
        border.color: Theme.borderStrong
        activeFocusOnTab: true
        Keys.onReturnPressed: clicked()
        Keys.onSpacePressed: clicked()
        Text { id: btnLabel; anchors.centerIn: parent; text: btn.label; font.pixelSize: 13; font.weight: Font.DemiBold
            color: btn.kind === "primary" ? Theme.textOnAccent : Theme.textStrong }
        MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: btn.clicked() }
    }
}
