import QtQuick
import "../kit"
import "../../../client-qml/qml"

// The settings of the app.
Item {
    width: 200
    height: 100
    Shots {
        id: shots
        chapter: "app-settings"
        function test_page() { size(1280, 665); page("settings"); shot("page"); }
        function test_light() {
            size(1280, 665);
            app.useAppSettings({ look: "light", language: lang });
            page("settings");
            shot("light");
        }
        function test_quality() {
            size(1280, 760);
            page("settings");
            mouseClick(part("setBitrate"));
            var card = part("setBitrate");
            while (card.parent && card.title !== I18n.t("Picture")) card = card.parent;
            crop("quality", [card, part("setBitrate").popup.contentItem], 12);
        }
        /// A part of the window with its marks: what `items` cover, and `pad` around.
        function crop(name, items, pad) {
            wait(400);
            var over = app.contentItem.parent, x0 = 1e6, y0 = 1e6, x1 = 0, y1 = 0;
            items.forEach(function (it) {
                var p = it.mapToItem(over, 0, 0);
                x0 = Math.min(x0, p.x); y0 = Math.min(y0, p.y);
                x1 = Math.max(x1, p.x + it.width); y1 = Math.max(y1, p.y + it.height);
            });
            x0 = Math.max(0, Math.round(x0 - pad)); y0 = Math.max(0, Math.round(y0 - pad));
            var frame = frameComponent.createObject(over, { x: x0, y: y0, width: Math.min(over.width, x1 + pad) - x0, height: Math.min(over.height, y1 + pad) - y0 });
            shot(name, frame);
            frame.destroy();
        }
        property Component frameComponent: Component { Item {} }
    }
}
