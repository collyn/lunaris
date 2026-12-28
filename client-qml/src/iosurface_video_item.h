#pragma once

#include <QMutex>
#include <QQuickItem>
#include <cstdint>

class QOpenGLVertexArrayObject;

// macOS: shows VideoToolbox's decoded pictures without copying them. A
// decoded picture is a CVPixelBuffer on an IOSurface, which lives in GPU
// memory; its two NV12 planes are attached to OpenGL rectangle textures
// (CGLTexImageIOSurface2D) and drawn with the YCbCr shader. Elsewhere the
// type exists (main.qml names it) and does nothing.
class IOSurfaceVideoItem : public QQuickItem {
    Q_OBJECT
    // Whose picture it shows (session_state.h).
    Q_PROPERTY(int session READ session WRITE setSession NOTIFY sessionChanged)
    Q_PROPERTY(bool surfaceSupported READ surfaceSupported CONSTANT)
    Q_PROPERTY(bool surfaceActive READ surfaceActive NOTIFY surfaceActiveChanged)

public:
    explicit IOSurfaceVideoItem(QQuickItem *parent = nullptr);
    ~IOSurfaceVideoItem();

    bool surfaceSupported() const;
    bool surfaceActive() const;

    int session() const { return m_session; }
    void setSession(int session);

    static void registerTypes();

public slots:
    void setSurfaceActive(bool active);

signals:
    void sessionChanged();
    void surfaceActiveChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *data) override;

private slots:
    void handleSceneGraphInvalidated();
    void handleWindowChanged(QQuickWindow *win);
    void renderNative();

private:
    int m_session = -1; // none yet
    void cleanupGlResources();
    bool ensureGlResources();
    bool attachPendingFrame(bool &moreQueued);

    QMutex m_mutex;
    bool m_surfaceActive = false;
    bool m_glReady = false;
    bool m_haveFrame = false;
    bool m_staticStateSet = false;
    // Without GL_ARB_texture_rg (old legacy contexts) the planes are attached
    // as luminance and luminance-alpha textures.
    bool m_redGreenTextures = true;
    int m_locYTexture = -1;
    int m_locUvTexture = -1;
    int m_locYSize = -1;
    int m_locUvSize = -1;
    int m_locRange = -1;
    int m_locCoef = -1;
    int m_yWidth = 0;
    int m_yHeight = 0;
    int m_uvWidth = 0;
    int m_uvHeight = 0;
    unsigned int m_yTexture = 0;
    unsigned int m_uvTexture = 0;
    unsigned int m_program = 0;
    unsigned int m_vbo = 0;
    QOpenGLVertexArrayObject *m_vao = nullptr;
};

extern "C" {
// `pixel_buffer` is the CVPixelBufferRef of the decoder's AVFrame `owner`
// (AV_PIX_FMT_VIDEOTOOLBOX: data[3]). True = the video item owns the frame
// now and frees it with lunaris_release_video_frame; false (not 8-bit NV12,
// no IOSurface, renderer disabled) = the caller keeps it.
bool deliver_iosurface_frame(uint64_t pixel_buffer, uint64_t owner);
bool iosurface_render_failed();
void set_iosurface_stream_active(bool active);
}
