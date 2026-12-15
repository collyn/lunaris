import QtQuick

// The Lunaris mark in one colour (the tray's mark, black in the file):
// the text's colour, white in the dark theme and black in the light one.
Canvas {
    id: mark
    property color ink: Theme.textStrong
    readonly property string file: "qrc:/icons/tray-mono-64.png"
    // The file's shape: 64 x 46.
    implicitWidth: 26
    implicitHeight: Math.round(26 * 46 / 64)
    onInkChanged: requestPaint()
    Component.onCompleted: loadImage(file)
    onImageLoaded: requestPaint()
    onPaint: {
        var c = getContext("2d");
        c.reset();
        if (!isImageLoaded(file))
            return;
        c.drawImage(file, 0, 0, width, height);
        c.globalCompositeOperation = "source-in";
        c.fillStyle = ink;
        c.fillRect(0, 0, width, height);
    }
}
