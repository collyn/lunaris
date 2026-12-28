import QtQuick

// The Lunaris mark without its tile, in one colour, as on the web page
// (web/src/components/BrandMark.tsx, same shapes): white on the dark theme,
// black on the light one. The pictures are made from
// approval-helper/qml/icons/tray-mono.svg.
Image {
    property real size: 20
    source: Theme.dark ? "mark-light.png" : "mark-dark.png"
    width: Math.round(size * 784 / 556)
    height: size
    fillMode: Image.PreserveAspectFit
    smooth: true
    mipmap: true
}
