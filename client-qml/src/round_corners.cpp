#include "round_corners.h"

#include <QQuickWindow>
#include <QSGGeometry>
#include <QSGGeometryNode>
#include <QSGMaterial>
#include <QSGMaterialShader>
#include <QtMath>
#include <QtQml>

#include <cstring>

namespace {

// Qt's own per-vertex colour shaders (in QtQuick's resources), with blending
// that keeps what is under the shape times (1 - its alpha): a clear corner.
class EraseShader : public QSGMaterialShader {
public:
    EraseShader() {
        setShaderFileName(VertexStage, QStringLiteral(":/qt-project.org/scenegraph/shaders_ng/vertexcolor.vert.qsb"));
        setShaderFileName(FragmentStage, QStringLiteral(":/qt-project.org/scenegraph/shaders_ng/vertexcolor.frag.qsb"));
        setFlag(UpdatesGraphicsPipelineState);
    }

    bool updateUniformData(RenderState &state, QSGMaterial *, QSGMaterial *) override {
        // buf { mat4 matrix; float opacity; }
        QByteArray *buf = state.uniformData();
        bool changed = false;
        if (state.isMatrixDirty()) {
            const QMatrix4x4 m = state.combinedMatrix();
            std::memcpy(buf->data(), m.constData(), 64);
            changed = true;
        }
        if (state.isOpacityDirty()) {
            const float opacity = state.opacity();
            std::memcpy(buf->data() + 64, &opacity, 4);
            changed = true;
        }
        return changed;
    }

    bool updateGraphicsPipelineState(RenderState &, GraphicsPipelineState *ps, QSGMaterial *, QSGMaterial *) override {
        ps->blendEnable = true;
        ps->srcColor = GraphicsPipelineState::Zero;
        ps->dstColor = GraphicsPipelineState::OneMinusSrcAlpha;
        return true;
    }
};

class EraseMaterial : public QSGMaterial {
public:
    EraseMaterial() { setFlag(Blending); }
    QSGMaterialType *type() const override {
        static QSGMaterialType type;
        return &type;
    }
    QSGMaterialShader *createShader(QSGRendererInterface::RenderMode) const override { return new EraseShader; }
};

void put(QSGGeometry::ColoredPoint2D *&v, float x, float y, unsigned char alpha) {
    v->set(x, y, 0, 0, 0, alpha);
    ++v;
}

}  // namespace

RoundCorners::RoundCorners(QQuickItem *parent) : QQuickItem(parent) {
    setFlag(ItemHasContents);
}

void RoundCorners::setRadius(qreal radius) {
    if (qFuzzyCompare(radius, m_radius)) return;
    m_radius = radius;
    emit radiusChanged();
    update();
}

void RoundCorners::geometryChange(const QRectF &newGeometry, const QRectF &oldGeometry) {
    QQuickItem::geometryChange(newGeometry, oldGeometry);
    if (newGeometry.size() != oldGeometry.size()) update();
}

QSGNode *RoundCorners::updatePaintNode(QSGNode *old, UpdatePaintNodeData *) {
    const qreal r = qMin(m_radius, qMin(width(), height()) / 2);
    if (r <= 0.5) {
        delete old;
        return nullptr;
    }
    auto *node = static_cast<QSGGeometryNode *>(old);
    // Arc steps: about one per two device pixels of arc, 6 at least.
    const qreal dpr = window() ? window()->effectiveDevicePixelRatio() : 1.0;
    const int steps = qBound(6, int(r * dpr * M_PI_2 / 2), 64);
    // Per corner: a fan from the corner to the outer arc (cleared), and a
    // band one device pixel wide across the arc fading out (smooth edge).
    const int perCorner = steps * 3 + steps * 6;
    if (!node) {
        node = new QSGGeometryNode;
        auto *geometry = new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(), 4 * perCorner);
        geometry->setDrawingMode(QSGGeometry::DrawTriangles);
        node->setGeometry(geometry);
        node->setFlag(QSGNode::OwnsGeometry);
        node->setMaterial(new EraseMaterial);
        node->setFlag(QSGNode::OwnsMaterial);
    } else if (node->geometry()->vertexCount() != 4 * perCorner) {
        node->geometry()->allocate(4 * perCorner);
    }
    const qreal half = 0.5 / dpr;
    const qreal inner = qMax<qreal>(0, r - half), outer = r + half;
    auto *v = node->geometry()->vertexDataAsColoredPoint2D();
    const qreal w = width(), h = height();
    // Corner point, and the directions from the circle's centre towards it.
    const struct { qreal x, y, sx, sy; } corners[4] = {
        {0, 0, -1, -1}, {w, 0, 1, -1}, {w, h, 1, 1}, {0, h, -1, 1}};
    for (const auto &c : corners) {
        const qreal cx = c.x - c.sx * r, cy = c.y - c.sy * r;
        for (int i = 0; i < steps; ++i) {
            const qreal a0 = M_PI_2 * i / steps, a1 = M_PI_2 * (i + 1) / steps;
            const qreal dx0 = c.sx * qCos(a0), dy0 = c.sy * qSin(a0);
            const qreal dx1 = c.sx * qCos(a1), dy1 = c.sy * qSin(a1);
            const float ox0 = cx + dx0 * outer, oy0 = cy + dy0 * outer;
            const float ox1 = cx + dx1 * outer, oy1 = cy + dy1 * outer;
            const float ix0 = cx + dx0 * inner, iy0 = cy + dy0 * inner;
            const float ix1 = cx + dx1 * inner, iy1 = cy + dy1 * inner;
            put(v, c.x, c.y, 255);
            put(v, ox0, oy0, 255);
            put(v, ox1, oy1, 255);
            put(v, ix0, iy0, 0);
            put(v, ox0, oy0, 255);
            put(v, ix1, iy1, 0);
            put(v, ix1, iy1, 0);
            put(v, ox0, oy0, 255);
            put(v, ox1, oy1, 255);
        }
    }
    node->markDirty(QSGNode::DirtyGeometry);
    return node;
}

void RoundCorners::registerTypes() {
    qmlRegisterType<RoundCorners>("com.lunaris.client.gpu", 1, 0, "RoundCorners");
}
