import QtQuick

// Stand-in for the native video item: never presents.
Item {
    property bool surfaceSupported: false
    property bool surfaceActive: false
    property int session: -1
}
