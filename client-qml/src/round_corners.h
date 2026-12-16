#pragma once

#include <QQuickItem>

// Clears its box's four corners outside a circle of `radius` back to
// transparent, so a macOS host's window (round corners, transparent outside
// them, black once encoded) is drawn round in a transparent viewer window.
// Four small fans of triangles drawn with "destination out" blending: what is
// under them goes, nothing else is drawn again.
class RoundCorners : public QQuickItem {
    Q_OBJECT
    Q_PROPERTY(qreal radius READ radius WRITE setRadius NOTIFY radiusChanged)

public:
    explicit RoundCorners(QQuickItem *parent = nullptr);

    qreal radius() const { return m_radius; }
    void setRadius(qreal radius);

    static void registerTypes();

signals:
    void radiusChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override;
    void geometryChange(const QRectF &newGeometry, const QRectF &oldGeometry) override;

private:
    qreal m_radius = 0;
};
