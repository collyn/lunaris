import QtQuick

// The borders of a window without a frame of its own (app window mode: the
// host's window draws its own): dragged, they resize it.
Item {
    id: edges
    // The window resized.
    property var target: null
    property int grip: 6
    anchors.fill: parent
    z: 1000

    component Edge: MouseArea {
        property int sides: 0
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton
        onPressed: (mouse) => {
            if (edges.target) edges.target.startSystemResize(sides);
        }
    }

    Edge { sides: Qt.LeftEdge; x: 0; y: edges.grip; width: edges.grip; height: parent.height - 2 * edges.grip; cursorShape: Qt.SizeHorCursor }
    Edge { sides: Qt.RightEdge; x: parent.width - edges.grip; y: edges.grip; width: edges.grip; height: parent.height - 2 * edges.grip; cursorShape: Qt.SizeHorCursor }
    Edge { sides: Qt.BottomEdge; x: edges.grip; y: parent.height - edges.grip; width: parent.width - 2 * edges.grip; height: edges.grip; cursorShape: Qt.SizeVerCursor }
    Edge { sides: Qt.TopEdge; x: edges.grip; y: 0; width: parent.width - 2 * edges.grip; height: Math.max(2, edges.grip / 2); cursorShape: Qt.SizeVerCursor }
    Edge { sides: Qt.LeftEdge | Qt.TopEdge; x: 0; y: 0; width: edges.grip; height: edges.grip; cursorShape: Qt.SizeFDiagCursor }
    Edge { sides: Qt.RightEdge | Qt.BottomEdge; x: parent.width - edges.grip; y: parent.height - edges.grip; width: edges.grip; height: edges.grip; cursorShape: Qt.SizeFDiagCursor }
    Edge { sides: Qt.RightEdge | Qt.TopEdge; x: parent.width - edges.grip; y: 0; width: edges.grip; height: edges.grip; cursorShape: Qt.SizeBDiagCursor }
    Edge { sides: Qt.LeftEdge | Qt.BottomEdge; x: 0; y: parent.height - edges.grip; width: edges.grip; height: edges.grip; cursorShape: Qt.SizeBDiagCursor }
}
