// OpenGL is deprecated on macOS, not removed; the client's scene graph runs on it.
#define GL_SILENCE_DEPRECATION 1

#include "video_helper.h"
#include "iosurface_video_item.h"
#include "session_state.h"
#include "vaapi_dmabuf_video_item.h" // lunaris_release_video_frame

#include <QOpenGLContext>
#include <QOpenGLFunctions>
#include <QOpenGLVertexArrayObject>
#include <QQuickWindow>
#include <QScreen>
#include <QSGNode>
#include <QtQml/qqml.h>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <deque>
#include <iostream>
#include <string>

#if defined(Q_OS_MACOS)
#include <CoreVideo/CoreVideo.h>
#include <IOSurface/IOSurface.h>
#include <OpenGL/CGLIOSurface.h>
#include <OpenGL/OpenGL.h>
#endif

namespace {
#if defined(Q_OS_MACOS)
// Not in the legacy profile's header under these names.
constexpr GLenum kTextureRectangle = 0x84F5; // GL_TEXTURE_RECTANGLE
constexpr GLenum kRed = 0x1903;              // GL_RED
constexpr GLenum kRg = 0x8227;               // GL_RG
constexpr GLenum kR8 = 0x8229;               // GL_R8
constexpr GLenum kRg8 = 0x822B;              // GL_RG8
constexpr GLenum kLuminance = 0x1909;        // GL_LUMINANCE
constexpr GLenum kLuminanceAlpha = 0x190A;   // GL_LUMINANCE_ALPHA

struct PendingSurfaceFrame {
    CVPixelBufferRef pixelBuffer = nullptr; // kept alive by `owner`
    uint64_t owner = 0;
};

constexpr size_t MAX_PACING_QUEUE = 8;
const bool g_statsEnabled = qEnvironmentVariableIsSet("LUNARIS_CLIENT_STATS");
QOpenGLFunctions *g_gl = nullptr;

#endif

struct SessionState {
#if defined(Q_OS_MACOS)
    QMutex frameMutex;
    // The pacing of the DMA-BUF item (vaapi_dmabuf_video_item.cpp): a short
    // queue, emptied to one picture per display refresh.
    std::deque<PendingSurfaceFrame> pacingQueue;
    std::deque<int> pacingQueueHistory;
    uint64_t displayedOwner = 0; // the frame on screen (render thread only)
    uint64_t streamGeneration = 0;
    int streamFps = 0;
    int streamFpsCount = 0;
    std::chrono::steady_clock::time_point streamFpsSince = std::chrono::steady_clock::now();
    std::atomic_int statDelivered{0}, statShown{0}, statReplaced{0};
    std::chrono::steady_clock::time_point statSince = std::chrono::steady_clock::now();
    std::atomic_bool formatLogged{false};
#endif
    std::atomic<IOSurfaceVideoItem *> activeItem{nullptr};
    std::atomic_bool renderFailed{false};
    std::atomic_bool streamActive{false};
};
PerSession<SessionState> st;

#if defined(Q_OS_MACOS)
void releaseOwner(uint64_t &owner) {
    if (owner) {
        lunaris_release_video_frame(owner);
        owner = 0;
    }
}

void clearPacingQueueLocked() {
    for (PendingSurfaceFrame &frame : st->pacingQueue) releaseOwner(frame.owner);
    st->pacingQueue.clear();
    st->pacingQueueHistory.clear();
}
#endif


#if defined(Q_OS_MACOS)
void markFailed(const char *reason) {
    st->renderFailed.store(true, std::memory_order_release);
    std::cerr << "Lunaris: IOSurface renderer disabled: " << reason << std::endl;
    {
        QMutexLocker locker(&st->frameMutex);
        clearPacingQueueLocked();
    }
    if (IOSurfaceVideoItem *item = st->activeItem.load()) {
        QMetaObject::invokeMethod(item, "setSurfaceActive", Qt::QueuedConnection, Q_ARG(bool, false));
    }
}
#endif
} // namespace

IOSurfaceVideoItem::IOSurfaceVideoItem(QQuickItem *parent) : QQuickItem(parent) {
    setFlag(ItemHasContents, true);
    connect(this, &QQuickItem::windowChanged, this, &IOSurfaceVideoItem::handleWindowChanged);
}

IOSurfaceVideoItem::~IOSurfaceVideoItem() {
    SessionScope scope(m_session);
    if (st->activeItem == this) st->activeItem = nullptr;
    QMutexLocker locker(&m_mutex);
    cleanupGlResources();
}

bool IOSurfaceVideoItem::surfaceSupported() const {
#if defined(Q_OS_MACOS)
    return true;
#else
    return false;
#endif
}

bool IOSurfaceVideoItem::surfaceActive() const {
    return m_surfaceActive;
}

void IOSurfaceVideoItem::setSurfaceActive(bool active) {
    if (m_surfaceActive == active) {
        return;
    }
    m_surfaceActive = active;
    emit surfaceActiveChanged();
    update();
}

void IOSurfaceVideoItem::setSession(int session) {
    if (m_session == session) return;
    if (m_session >= 0) {
        SessionScope before(m_session);
        if (st->activeItem == this) st->activeItem = nullptr;
    }
    m_session = session;
    {
        SessionScope scope(m_session);
        st->activeItem = this;
    }
    emit sessionChanged();
}

void IOSurfaceVideoItem::registerTypes() {
    qmlRegisterType<IOSurfaceVideoItem>("com.lunaris.client.gpu", 1, 0, "IOSurfaceVideoItem");
}

void IOSurfaceVideoItem::handleWindowChanged(QQuickWindow *win) {
    if (win) {
        connect(win, &QQuickWindow::beforeRenderPassRecording, this, &IOSurfaceVideoItem::renderNative,
                Qt::DirectConnection);
        connect(win, &QQuickWindow::sceneGraphInvalidated, this, &IOSurfaceVideoItem::handleSceneGraphInvalidated,
                Qt::DirectConnection);
    }
}

void IOSurfaceVideoItem::handleSceneGraphInvalidated() {
    SessionScope scope(m_session);
    QMutexLocker locker(&m_mutex);
    cleanupGlResources();
#if defined(Q_OS_MACOS)
    g_gl = nullptr;
#endif
}

QSGNode *IOSurfaceVideoItem::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *) {
    delete oldNode;
    return nullptr;
}

bool IOSurfaceVideoItem::ensureGlResources() {
#if defined(Q_OS_MACOS)
    if (!window()) {
        return false;
    }
    QOpenGLContext *ctx = QOpenGLContext::currentContext();
    if (!ctx) {
        // The scene graph is not on OpenGL (QSG_RHI_BACKEND=metal).
        markFailed("no current OpenGL context");
        return false;
    }
    if (!g_gl) {
        g_gl = ctx->functions();
        g_gl->initializeOpenGLFunctions();
    }
    if (m_glReady) {
        return true;
    }

    const bool core = ctx->format().profile() == QSurfaceFormat::CoreProfile;
    m_redGreenTextures = core || ctx->hasExtension(QByteArrayLiteral("GL_ARB_texture_rg"));

    // Rectangle textures are addressed in pixels: the 0..1 coordinate is
    // scaled by each plane's size.
    std::string vertexSrc;
    std::string fragmentSrc;
    if (core) {
        vertexSrc = "#version 150\n"
                    "in vec2 position;\nin vec2 texCoord;\nout vec2 vTexCoord;\n";
        fragmentSrc = "#version 150\n"
                      "in vec2 vTexCoord;\nout vec4 fragColor;\n"
                      "#define SAMPLE texture\n#define OUT fragColor\n";
    } else {
        vertexSrc = "#version 120\n"
                    "attribute vec2 position;\nattribute vec2 texCoord;\nvarying vec2 vTexCoord;\n";
        fragmentSrc = "#version 120\n#extension GL_ARB_texture_rectangle : enable\n"
                      "varying vec2 vTexCoord;\n"
                      "#define SAMPLE texture2DRect\n#define OUT gl_FragColor\n";
    }
    vertexSrc += "void main() {\n"
                 "    gl_Position = vec4(position, 0.0, 1.0);\n"
                 "    vTexCoord = texCoord;\n"
                 "}\n";
    fragmentSrc += m_redGreenTextures ? "#define CHROMA rg\n" : "#define CHROMA ra\n";
    fragmentSrc += "uniform sampler2DRect yTexture;\n"
                   "uniform sampler2DRect uvTexture;\n"
                   "uniform vec2 uYSize;\n"
                   "uniform vec2 uUvSize;\n"
                   "uniform vec4 uRange;\n"
                   "uniform vec4 uCoef;\n"
                   "void main() {\n"
                   "    float y = (SAMPLE(yTexture, vTexCoord * uYSize).r - uRange.x) * uRange.y;\n"
                   "    vec2 uv = (SAMPLE(uvTexture, vTexCoord * uUvSize).CHROMA - vec2(128.0 / 255.0)) * uRange.z;\n"
                   "    float r = y + uCoef.x * uv.y;\n"
                   "    float g = y - uCoef.y * uv.x - uCoef.z * uv.y;\n"
                   "    float b = y + uCoef.w * uv.x;\n"
                   "    OUT = vec4(r, g, b, 1.0);\n"
                   "}\n";

    auto compileShader = [](GLenum type, const std::string &text) -> GLuint {
        const char *src = text.c_str();
        GLuint shader = g_gl->glCreateShader(type);
        g_gl->glShaderSource(shader, 1, &src, nullptr);
        g_gl->glCompileShader(shader);
        GLint ok = 0;
        g_gl->glGetShaderiv(shader, GL_COMPILE_STATUS, &ok);
        if (!ok) {
            char log[512] = {};
            g_gl->glGetShaderInfoLog(shader, sizeof(log), nullptr, log);
            std::cerr << "Lunaris: IOSurface shader compile failed: " << log << std::endl;
            g_gl->glDeleteShader(shader);
            return 0;
        }
        return shader;
    };
    GLuint vs = compileShader(GL_VERTEX_SHADER, vertexSrc);
    GLuint fs = compileShader(GL_FRAGMENT_SHADER, fragmentSrc);
    if (!vs || !fs) {
        if (vs) g_gl->glDeleteShader(vs);
        if (fs) g_gl->glDeleteShader(fs);
        markFailed("shader compile failed");
        return false;
    }
    m_program = g_gl->glCreateProgram();
    g_gl->glAttachShader(m_program, vs);
    g_gl->glAttachShader(m_program, fs);
    g_gl->glBindAttribLocation(m_program, 0, "position");
    g_gl->glBindAttribLocation(m_program, 1, "texCoord");
    g_gl->glLinkProgram(m_program);
    g_gl->glDeleteShader(vs);
    g_gl->glDeleteShader(fs);
    GLint linked = 0;
    g_gl->glGetProgramiv(m_program, GL_LINK_STATUS, &linked);
    if (!linked) {
        g_gl->glDeleteProgram(m_program);
        m_program = 0;
        markFailed("shader link failed");
        return false;
    }
    m_locYTexture = g_gl->glGetUniformLocation(m_program, "yTexture");
    m_locUvTexture = g_gl->glGetUniformLocation(m_program, "uvTexture");
    m_locYSize = g_gl->glGetUniformLocation(m_program, "uYSize");
    m_locUvSize = g_gl->glGetUniformLocation(m_program, "uUvSize");
    m_locRange = g_gl->glGetUniformLocation(m_program, "uRange");
    m_locCoef = g_gl->glGetUniformLocation(m_program, "uCoef");

    g_gl->glGenTextures(1, &m_yTexture);
    g_gl->glGenTextures(1, &m_uvTexture);
    for (GLuint texture : {m_yTexture, m_uvTexture}) {
        g_gl->glBindTexture(kTextureRectangle, texture);
        g_gl->glTexParameteri(kTextureRectangle, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        g_gl->glTexParameteri(kTextureRectangle, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        g_gl->glTexParameteri(kTextureRectangle, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        g_gl->glTexParameteri(kTextureRectangle, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    }
    g_gl->glBindTexture(kTextureRectangle, 0);
    g_gl->glGenBuffers(1, &m_vbo);
    // A core profile draws nothing without a vertex array object.
    m_vao = new QOpenGLVertexArrayObject();
    m_vao->create();
    m_staticStateSet = false;
    m_glReady = true;
    std::cerr << "Lunaris: IOSurface renderer on OpenGL " << (core ? "core" : "legacy") << " profile, "
              << (m_redGreenTextures ? "R/RG" : "luminance") << " textures" << std::endl;
    return true;
#else
    return false;
#endif
}

void IOSurfaceVideoItem::cleanupGlResources() {
#if defined(Q_OS_MACOS)
    if (QOpenGLContext::currentContext() && g_gl) {
        if (m_yTexture) g_gl->glDeleteTextures(1, &m_yTexture);
        if (m_uvTexture) g_gl->glDeleteTextures(1, &m_uvTexture);
        if (m_vbo) g_gl->glDeleteBuffers(1, &m_vbo);
        if (m_program) g_gl->glDeleteProgram(m_program);
        if (m_vao) m_vao->destroy();
    }
    delete m_vao;
    m_vao = nullptr;
    // The textures no longer show the frame: its surface goes back to the decoder.
    releaseOwner(st->displayedOwner);
#endif
    m_yTexture = 0;
    m_uvTexture = 0;
    m_vbo = 0;
    m_program = 0;
    m_haveFrame = false;
    m_glReady = false;
    m_staticStateSet = false;
}

bool IOSurfaceVideoItem::attachPendingFrame(bool &moreQueued) {
#if defined(Q_OS_MACOS)
    moreQueued = false;
    const int displayFps = (window() && window()->screen()) ? qRound(window()->screen()->refreshRate()) : 0;
    PendingSurfaceFrame frame;
    uint64_t generation = 0;
    {
        QMutexLocker locker(&st->frameMutex);
        // A stream as fast as the display: keep a little slack when the
        // queue ran dry lately, else show the newest picture.
        size_t frameDropTarget = 1;
        if (displayFps > 0 && st->streamFps >= displayFps) {
            for (int queueHistoryEntry : st->pacingQueueHistory) {
                if (queueHistoryEntry <= 1) {
                    frameDropTarget = 3;
                    break;
                }
            }
            if (static_cast<int>(st->pacingQueueHistory.size()) >= displayFps / 2) {
                st->pacingQueueHistory.pop_front();
            }
            st->pacingQueueHistory.push_back(static_cast<int>(st->pacingQueue.size()));
        }
        while (st->pacingQueue.size() > frameDropTarget) {
            releaseOwner(st->pacingQueue.front().owner);
            st->pacingQueue.pop_front();
            st->statReplaced++;
        }
        if (st->pacingQueue.empty()) {
            return m_haveFrame;
        }
        frame = st->pacingQueue.front();
        st->pacingQueue.pop_front();
        moreQueued = !st->pacingQueue.empty();
        generation = st->streamGeneration;
    }

    IOSurfaceRef surface = CVPixelBufferGetIOSurface(frame.pixelBuffer);
    CGLContextObj cgl = CGLGetCurrentContext();
    if (!surface || !cgl) {
        releaseOwner(frame.owner);
        markFailed(surface ? "no current CGL context" : "the decoded picture has no IOSurface");
        return false;
    }
    const int yWidth = static_cast<int>(IOSurfaceGetWidthOfPlane(surface, 0));
    const int yHeight = static_cast<int>(IOSurfaceGetHeightOfPlane(surface, 0));
    const int uvWidth = static_cast<int>(IOSurfaceGetWidthOfPlane(surface, 1));
    const int uvHeight = static_cast<int>(IOSurfaceGetHeightOfPlane(surface, 1));

    g_gl->glBindTexture(kTextureRectangle, m_yTexture);
    CGLError yErr = CGLTexImageIOSurface2D(cgl, kTextureRectangle, m_redGreenTextures ? kR8 : kLuminance, yWidth,
                                           yHeight, m_redGreenTextures ? kRed : kLuminance, GL_UNSIGNED_BYTE,
                                           surface, 0);
    g_gl->glBindTexture(kTextureRectangle, m_uvTexture);
    CGLError uvErr = CGLTexImageIOSurface2D(cgl, kTextureRectangle, m_redGreenTextures ? kRg8 : kLuminanceAlpha,
                                            uvWidth, uvHeight, m_redGreenTextures ? kRg : kLuminanceAlpha,
                                            GL_UNSIGNED_BYTE, surface, 1);
    g_gl->glBindTexture(kTextureRectangle, 0);
    if (yErr != kCGLNoError || uvErr != kCGLNoError) {
        std::cerr << "Lunaris: CGLTexImageIOSurface2D failed: " << CGLErrorString(yErr != kCGLNoError ? yErr : uvErr)
                  << " (" << yWidth << "x" << yHeight << ", chroma " << uvWidth << "x" << uvHeight << ")" << std::endl;
        releaseOwner(frame.owner);
        markFailed("the decoded picture could not be attached to a texture");
        return false;
    }

    // The textures show the new surface: the one before goes back to the decoder.
    releaseOwner(st->displayedOwner);
    st->displayedOwner = frame.owner;
    st->statShown++;
    m_yWidth = yWidth;
    m_yHeight = yHeight;
    m_uvWidth = uvWidth;
    m_uvHeight = uvHeight;
    m_haveFrame = true;

    bool stopped;
    {
        QMutexLocker locker(&st->frameMutex);
        stopped = (generation != st->streamGeneration);
    }
    if (!stopped) {
        setSurfaceActive(true);
    }
    return true;
#else
    Q_UNUSED(moreQueued);
    return false;
#endif
}

void IOSurfaceVideoItem::renderNative() {
    SessionScope scope(m_session);
#if defined(Q_OS_MACOS)
    if (!st->streamActive || st->renderFailed.load(std::memory_order_acquire) || !window() || !lunaris_session_in_front()) {
        return;
    }
    QMutexLocker itemLocker(&m_mutex);
    bool moreQueued = false;
    if (!ensureGlResources() || !attachPendingFrame(moreQueued)) {
        return;
    }
    if (moreQueued) {
        QMetaObject::invokeMethod(this, [this]() { update(); }, Qt::QueuedConnection);
    }

    QPointF globalPos = mapToScene(QPointF(0, 0));
    qreal dpr = window()->devicePixelRatio();
    int x = static_cast<int>(globalPos.x() * dpr);
    int y = static_cast<int>((window()->height() - globalPos.y() - height()) * dpr);
    int w = static_cast<int>(width() * dpr);
    int h = static_cast<int>(height() * dpr);

    window()->beginExternalCommands();
    g_gl->glDisable(GL_DEPTH_TEST);
    g_gl->glDisable(GL_CULL_FACE);
    g_gl->glDisable(GL_BLEND);
    g_gl->glDisable(GL_SCISSOR_TEST);
    g_gl->glViewport(x, y, w, h);
    g_gl->glUseProgram(m_program);
    if (m_vao->isCreated()) m_vao->bind();
    g_gl->glBindBuffer(GL_ARRAY_BUFFER, m_vbo);
    if (!m_staticStateSet) {
        const float vertices[] = {
            -1.0f, -1.0f, 0.0f, 1.0f,
             1.0f, -1.0f, 1.0f, 1.0f,
            -1.0f,  1.0f, 0.0f, 0.0f,
             1.0f,  1.0f, 1.0f, 0.0f,
        };
        g_gl->glBufferData(GL_ARRAY_BUFFER, sizeof(vertices), vertices, GL_STATIC_DRAW);
        g_gl->glUniform1i(m_locYTexture, 0);
        g_gl->glUniform1i(m_locUvTexture, 1);
        m_staticStateSet = true;
    }
    g_gl->glActiveTexture(GL_TEXTURE1);
    g_gl->glBindTexture(kTextureRectangle, m_uvTexture);
    g_gl->glActiveTexture(GL_TEXTURE0);
    g_gl->glBindTexture(kTextureRectangle, m_yTexture);
    g_gl->glUniform2f(m_locYSize, static_cast<float>(m_yWidth), static_cast<float>(m_yHeight));
    g_gl->glUniform2f(m_locUvSize, static_cast<float>(m_uvWidth), static_cast<float>(m_uvHeight));
    {
        const YuvCoefficients c = video_yuv_coefficients();
        g_gl->glUniform4f(m_locRange, c.y_offset, c.y_scale, c.c_scale, 0.0f);
        g_gl->glUniform4f(m_locCoef, c.rv, c.gu, c.gv, c.bu);
    }
    g_gl->glEnableVertexAttribArray(0);
    g_gl->glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 4 * sizeof(float), nullptr);
    g_gl->glEnableVertexAttribArray(1);
    g_gl->glVertexAttribPointer(1, 2, GL_FLOAT, GL_FALSE, 4 * sizeof(float),
                                reinterpret_cast<void *>(2 * sizeof(float)));
    g_gl->glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
    g_gl->glDisableVertexAttribArray(0);
    g_gl->glDisableVertexAttribArray(1);
    g_gl->glBindBuffer(GL_ARRAY_BUFFER, 0);
    if (m_vao->isCreated()) m_vao->release();
    g_gl->glBindTexture(kTextureRectangle, 0);
    g_gl->glActiveTexture(GL_TEXTURE1);
    g_gl->glBindTexture(kTextureRectangle, 0);
    g_gl->glActiveTexture(GL_TEXTURE0);
    g_gl->glUseProgram(0);
    window()->endExternalCommands();
#endif
}

extern "C" bool deliver_iosurface_frame(uint64_t pixel_buffer, uint64_t owner) {
#if defined(Q_OS_MACOS)
    if (st->renderFailed.load(std::memory_order_acquire) || !st->activeItem.load()) {
        return false;
    }
    CVPixelBufferRef pixelBuffer = reinterpret_cast<CVPixelBufferRef>(static_cast<uintptr_t>(pixel_buffer));
    if (!pixelBuffer) {
        return false;
    }
    // 8-bit NV12, video or full range (the shader takes the range from the
    // stream). Anything else (10-bit) goes through the CPU.
    const OSType format = CVPixelBufferGetPixelFormatType(pixelBuffer);
    if ((format != kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
         && format != kCVPixelFormatType_420YpCbCr8BiPlanarFullRange)
        || !CVPixelBufferGetIOSurface(pixelBuffer)) {
        if (!st->formatLogged.exchange(true)) {
            std::fprintf(stderr,
                         "Lunaris: VideoToolbox pictures go through the CPU: format '%c%c%c%c', IOSurface %s\n",
                         static_cast<char>(format >> 24), static_cast<char>(format >> 16),
                         static_cast<char>(format >> 8), static_cast<char>(format),
                         CVPixelBufferGetIOSurface(pixelBuffer) ? "yes" : "no");
        }
        return false;
    }

    QMutexLocker locker(&st->frameMutex);
    const auto now = std::chrono::steady_clock::now();
    st->streamFpsCount++;
    if (now - st->streamFpsSince >= std::chrono::seconds(1)) {
        st->streamFps = qRound(st->streamFpsCount / std::chrono::duration<double>(now - st->streamFpsSince).count());
        st->streamFpsCount = 0;
        st->streamFpsSince = now;
    }
    if (g_statsEnabled) {
        st->statDelivered++;
        if (now - st->statSince >= std::chrono::seconds(1)) {
            std::cerr << "Present stats: delivered=" << st->statDelivered << " shown=" << st->statShown
                      << " replaced_unshown=" << st->statReplaced << " queued=" << st->pacingQueue.size() << std::endl;
            st->statDelivered = st->statShown = st->statReplaced = 0;
            st->statSince = now;
        }
    }
    while (st->pacingQueue.size() >= MAX_PACING_QUEUE) {
        releaseOwner(st->pacingQueue.front().owner);
        st->pacingQueue.pop_front();
        st->statReplaced++;
    }
    PendingSurfaceFrame frame;
    frame.pixelBuffer = pixelBuffer;
    frame.owner = owner;
    st->pacingQueue.push_back(frame);
    st->streamActive = true;
    if (IOSurfaceVideoItem *item = st->activeItem.load(); item && lunaris_session_in_front()) {
        QMetaObject::invokeMethod(item, [item]() { item->update(); }, Qt::QueuedConnection);
    }
    return true;
#else
    Q_UNUSED(pixel_buffer);
    Q_UNUSED(owner);
    return false;
#endif
}

extern "C" bool iosurface_render_failed() {
    return st->renderFailed.load(std::memory_order_acquire);
}

extern "C" void set_iosurface_stream_active(bool active) {
#if defined(Q_OS_MACOS)
    // On with the first delivered picture (deliver_iosurface_frame): a
    // stream shown through the CPU sets nothing up here.
    if (!active) {
        st->streamActive = false;
        QMutexLocker locker(&st->frameMutex);
        clearPacingQueueLocked();
        st->streamGeneration++;
        if (IOSurfaceVideoItem *item = st->activeItem.load()) {
            QMetaObject::invokeMethod(item, "setSurfaceActive", Qt::QueuedConnection, Q_ARG(bool, false));
        }
    }
#else
    Q_UNUSED(active);
#endif
}
