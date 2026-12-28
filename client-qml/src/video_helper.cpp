#include "video_helper.h"
#include "session_state.h"
#include <QDateTime>
#include <QtMultimedia/QVideoSink>
#include <QtMultimedia/QVideoFrame>
#include <QtMultimedia/QVideoFrameFormat>
#include <QCursor>
#include <QIcon>
#include <QGuiApplication>
#include <QApplication>
#include <QQuickStyle>
#include <QWindow>
#include <QScreen>
#include <QEvent>
#include <QKeyEvent>
#include <QFileOpenEvent>
#include <QUrl>
#include <QMouseEvent>
#include <QWheelEvent>
#include <QMetaObject>
#include <QPointer>
#include <QOpenGLContext>
#include <QQuickWindow>
#include <QThread>
#include <cstring>
#include <iostream>
#include <cmath>
#include <vector>
#include <atomic>
#if defined(Q_OS_LINUX)
#include <dlfcn.h>
#endif

// Untagged streams: BT.709 studio range, as decoders assume for HD video.
// Of each session: the decoder's thread sets them, the video item reads them.
struct SessionColor {
    std::atomic<bool> bt709{true};
    std::atomic<bool> fullRange{false};
    // Default request: Rec. 709, limited (DEFAULT_ENCODER_CSC_MODE of lunaris-media).
    std::atomic<int> requestedCscMode{2};
};
static PerSession<SessionColor> color;

void set_video_color(bool bt709, bool full_range) {
    color->bt709.store(bt709);
    color->fullRange.store(full_range);
}

void set_requested_csc_mode(int mode) { color->requestedCscMode.store(mode); }
int requested_csc_mode() { return color->requestedCscMode.load(); }

bool video_color_bt709() { return color->bt709.load(); }
bool video_color_full_range() { return color->fullRange.load(); }

YuvCoefficients video_yuv_coefficients() {
    YuvCoefficients c{};
    if (color->fullRange.load()) {
        c.y_offset = 0.0f;
        c.y_scale = 1.0f;
        c.c_scale = 1.0f;
    } else {
        c.y_offset = 16.0f / 255.0f;
        c.y_scale = 255.0f / 219.0f;
        c.c_scale = 255.0f / 224.0f;
    }
    if (color->bt709.load()) {
        c.rv = 1.5748f; c.gu = 0.187324f; c.gv = 0.468124f; c.bu = 1.8556f;
    } else {
        c.rv = 1.402f; c.gu = 0.344136f; c.gv = 0.714136f; c.bu = 1.772f;
    }
    return c;
}

void deliver_yuv_frame(QVideoSink* sink,
                       const uint8_t* y_data, int y_stride,
                       const uint8_t* u_data, int u_stride,
                       const uint8_t* v_data, int v_stride,
                       int width, int height) {
    if (!sink) return;

    QVideoFrameFormat format(QSize(width, height), QVideoFrameFormat::Format_YUV420P);
    format.setColorSpace(video_color_bt709() ? QVideoFrameFormat::ColorSpace_BT709 : QVideoFrameFormat::ColorSpace_BT601);
    format.setColorRange(video_color_full_range() ? QVideoFrameFormat::ColorRange_Full : QVideoFrameFormat::ColorRange_Video);
    QVideoFrame frame(format);

    if (frame.map(QVideoFrame::WriteOnly)) {
        // Copy Y plane
        uint8_t* dst_y = frame.bits(0);
        int dst_y_stride = frame.bytesPerLine(0);
        if (dst_y_stride == width && y_stride == width) {
            std::memcpy(dst_y, y_data, width * height);
        } else {
            for (int i = 0; i < height; ++i) {
                std::memcpy(dst_y + i * dst_y_stride, y_data + i * y_stride, width);
            }
        }

        // Copy U plane
        uint8_t* dst_u = frame.bits(1);
        int dst_u_stride = frame.bytesPerLine(1);
        int uv_height = height / 2;
        int uv_width = width / 2;
        if (dst_u_stride == uv_width && u_stride == uv_width) {
            std::memcpy(dst_u, u_data, uv_width * uv_height);
        } else {
            for (int i = 0; i < uv_height; ++i) {
                std::memcpy(dst_u + i * dst_u_stride, u_data + i * u_stride, uv_width);
            }
        }

        // Copy V plane
        uint8_t* dst_v = frame.bits(2);
        int dst_v_stride = frame.bytesPerLine(2);
        if (dst_v_stride == uv_width && v_stride == uv_width) {
            std::memcpy(dst_v, v_data, uv_width * uv_height);
        } else {
            for (int i = 0; i < uv_height; ++i) {
                std::memcpy(dst_v + i * dst_v_stride, v_data + i * v_stride, uv_width);
            }
        }

        frame.unmap();

        if (sink->thread() == QThread::currentThread()) {
            sink->setVideoFrame(frame);
        } else {
            QPointer<QVideoSink> sink_guard(sink);
            QMetaObject::invokeMethod(
                sink,
                [sink_guard, frame]() mutable {
                    if (sink_guard) {
                        sink_guard->setVideoFrame(frame);
                    }
                },
                Qt::DirectConnection);
        }
    }
}

// Packed BGRX (B, G, R, X bytes): used for 4:4:4 streams, whose chroma the
// YUV420P path above would halve.
void deliver_bgrx_frame(QVideoSink* sink, const uint8_t* data, int stride,
                        int width, int height) {
    if (!sink) return;

    QVideoFrameFormat format(QSize(width, height), QVideoFrameFormat::Format_BGRX8888);
    QVideoFrame frame(format);
    if (!frame.map(QVideoFrame::WriteOnly)) return;

    uint8_t* dst = frame.bits(0);
    const int dst_stride = frame.bytesPerLine(0);
    const int row_bytes = width * 4;
    if (dst_stride == stride && stride == row_bytes) {
        std::memcpy(dst, data, static_cast<size_t>(row_bytes) * height);
    } else {
        for (int i = 0; i < height; ++i) {
            std::memcpy(dst + i * dst_stride, data + i * stride, row_bytes);
        }
    }
    frame.unmap();

    if (sink->thread() == QThread::currentThread()) {
        sink->setVideoFrame(frame);
    } else {
        QPointer<QVideoSink> sink_guard(sink);
        QMetaObject::invokeMethod(
            sink,
            [sink_guard, frame]() mutable {
                if (sink_guard) {
                    sink_guard->setVideoFrame(frame);
                }
            },
            Qt::DirectConnection);
    }
}

void warp_cursor_helper(int x, int y) {
    QCursor::setPos(x, y);
}

// The screen the app's window is on (the primary one before there is one).
static QScreen *window_screen() {
    QScreen *screen = nullptr;
    if (QWindow *window = QGuiApplication::focusWindow()) {
        screen = window->screen();
    } else {
        const auto windows = QGuiApplication::topLevelWindows();
        for (QWindow *window : windows) {
            if (window->isVisible()) {
                screen = window->screen();
                break;
            }
        }
    }
    return screen ? screen : QGuiApplication::primaryScreen();
}

double window_screen_refresh_rate() {
    QScreen *screen = window_screen();
    return screen ? screen->refreshRate() : 0.0;
}

int window_screen_width() {
    QScreen *screen = window_screen();
    return screen ? qRound(screen->geometry().width() * screen->devicePixelRatio()) : 0;
}

int window_screen_height() {
    QScreen *screen = window_screen();
    return screen ? qRound(screen->geometry().height() * screen->devicePixelRatio()) : 0;
}

// set_keyboard_grab_helper: keyboard_grab.cpp.

// ---- V-Sync of the stream picture (Linux, OpenGL) ----
//
// With V-Sync a drawn frame waits for the screen's next refresh before it
// shows, and the render thread waits with it: measured on a 60 Hz laptop
// (Iris Xe, full screen, compositor bypassed) decoded -> on screen 31 ms with
// it and 8 ms without (key -> photon 69 -> 45 ms). Without it a frame may
// show part-way down the screen (tearing) in full screen; under a compositor
// the compositor still shows whole frames.
//
// Qt takes the swap interval from the window's format once, when it first
// makes the context current (QEGLPlatformContext/QGLXContext::makeCurrent
// only call it again when their own remembered value changes), so the
// interval is set here directly, on the render thread, before each frame.
#if defined(Q_OS_LINUX)
namespace {
std::atomic<int> g_swapIntervalWanted{1};
std::atomic<int> g_swapIntervalApplied{-1};
std::atomic<bool> g_swapIntervalHooked{false};

void* gl_symbol(const char* library, const char* name) {
    if (void* sym = dlsym(RTLD_DEFAULT, name)) return sym;
    void* lib = dlopen(library, RTLD_LAZY | RTLD_NOLOAD);
    return lib ? dlsym(lib, name) : nullptr;
}

// Render thread, the window's context current.
void apply_swap_interval() {
    const int want = g_swapIntervalWanted.load();
    // 1 is what a surface starts with: set once. 0 again each frame, since a
    // surface made anew (the window hidden and shown) starts with 1.
    if (want != 0 && g_swapIntervalApplied.load() == want) return;
    if (!QOpenGLContext::currentContext()) return;

    typedef void* (*GetPointerFn)();
    typedef unsigned int (*EglSwapIntervalFn)(void*, int);
    auto egl_context = (GetPointerFn)gl_symbol("libEGL.so.1", "eglGetCurrentContext");
    if (egl_context && egl_context()) {
        auto egl_display = (GetPointerFn)gl_symbol("libEGL.so.1", "eglGetCurrentDisplay");
        auto egl_swap_interval = (EglSwapIntervalFn)gl_symbol("libEGL.so.1", "eglSwapInterval");
        if (egl_display && egl_swap_interval && egl_swap_interval(egl_display(), want)) {
            if (g_swapIntervalApplied.exchange(want) != want) {
                std::cerr << "Lunaris Client: V-Sync " << (want ? "on" : "off") << " (EGL)" << std::endl;
            }
        }
        return;
    }
    typedef unsigned long (*GetDrawableFn)();
    typedef void (*GlxSwapIntervalExtFn)(void*, unsigned long, int);
    typedef int (*GlxSwapIntervalMesaFn)(unsigned int);
    auto glx_display = (GetPointerFn)gl_symbol("libGL.so.1", "glXGetCurrentDisplay");
    auto glx_drawable = (GetDrawableFn)gl_symbol("libGL.so.1", "glXGetCurrentDrawable");
    if (!glx_display || !glx_drawable || !glx_display() || !glx_drawable()) return;
    QOpenGLContext* context = QOpenGLContext::currentContext();
    if (auto ext = (GlxSwapIntervalExtFn)context->getProcAddress("glXSwapIntervalEXT")) {
        ext(glx_display(), glx_drawable(), want);
    } else if (auto mesa = (GlxSwapIntervalMesaFn)context->getProcAddress("glXSwapIntervalMESA")) {
        mesa((unsigned int)want);
    } else {
        return;
    }
    if (g_swapIntervalApplied.exchange(want) != want) {
        std::cerr << "Lunaris Client: V-Sync " << (want ? "on" : "off") << " (GLX)" << std::endl;
    }
}
}  // namespace
#endif

void set_stream_vsync_helper(bool vsync) {
#if defined(Q_OS_LINUX)
    g_swapIntervalWanted.store(vsync ? 1 : 0);
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow* candidate : windows) {
        auto* window = qobject_cast<QQuickWindow*>(candidate);
        if (!window) continue;
        if (!g_swapIntervalHooked.exchange(true)) {
            QObject::connect(window, &QQuickWindow::beforeRendering, window,
                             [] { apply_swap_interval(); }, Qt::DirectConnection);
            QObject::connect(window, &QQuickWindow::sceneGraphInitialized, window,
                             [] { g_swapIntervalApplied.store(-1); }, Qt::DirectConnection);
        }
        window->update();
        break;
    }
#else
    (void)vsync;
#endif
}

static bool g_pointerLocked = false;
static QObject* g_streamBridge = nullptr;
static int g_windowWidth = 1280;
static int g_windowHeight = 720;
static int g_centerX = 640;
static int g_centerY = 360;
static int g_globalCenterX = 640;
static int g_globalCenterY = 360;
static int g_lastGlobalX = 640;
static int g_lastGlobalY = 360;
static int g_pendingWarps = 0;

static int getButtonCode(Qt::MouseButton btn) {
    if (btn == Qt::LeftButton) return 1;
    if (btn == Qt::MiddleButton) return 2;
    if (btn == Qt::RightButton) return 3;
    return 0;
}

#if defined(Q_OS_WIN)
#include <QAbstractNativeEventFilter>
#include <windows.h>

void register_raw_input(HWND hwnd) {
    RAWINPUTDEVICE rid;
    rid.usUsagePage = 0x01; // Generic Desktop Page
    rid.usUsage = 0x02;     // Mouse
    rid.dwFlags = RIDEV_INPUTSINK;
    rid.hwndTarget = hwnd;
    if (!RegisterRawInputDevices(&rid, 1, sizeof(rid))) {
        std::cerr << "Lunaris: Failed to register Windows raw input devices." << std::endl;
    } else {
        std::cerr << "Lunaris: Registered Windows Raw Input." << std::endl;
    }
}

class WindowsRawInputFilter : public QAbstractNativeEventFilter {
public:
    bool nativeEventFilter(const QByteArray &eventType, void *message, qintptr *result) override {
        if (g_pointerLocked && g_streamBridge && eventType == "windows_generic_MSG") {
            MSG* msg = static_cast<MSG*>(message);
            if (msg->message == WM_INPUT) {
                UINT dwSize = 0;
                GetRawInputData((HRAWINPUT)msg->lParam, RID_INPUT, NULL, &dwSize, sizeof(RAWINPUTHEADER));
                if (dwSize > 0) {
                    std::vector<BYTE> lparam_buf(dwSize);
                    if (GetRawInputData((HRAWINPUT)msg->lParam, RID_INPUT, lparam_buf.data(), &dwSize, sizeof(RAWINPUTHEADER)) == dwSize) {
                        RAWINPUT* raw = (RAWINPUT*)lparam_buf.data();
                        if (raw->header.dwType == RIM_TYPEMOUSE) {
                            int rx = raw->data.mouse.lLastX;
                            int ry = raw->data.mouse.lLastY;
                            USHORT flags = raw->data.mouse.usFlags;

                            // Only process relative movement
                            if ((flags & MOUSE_MOVE_ABSOLUTE) == 0) {
                                if (rx != 0 || ry != 0) {
                                    QMetaObject::invokeMethod(g_streamBridge, "sendMouseMove",
                                                              Qt::DirectConnection,
                                                              Q_ARG(::std::int32_t, 0),
                                                              Q_ARG(::std::int32_t, 0),
                                                              Q_ARG(::std::int32_t, g_windowWidth),
                                                              Q_ARG(::std::int32_t, g_windowHeight),
                                                              Q_ARG(::std::int32_t, rx),
                                                              Q_ARG(::std::int32_t, ry),
                                                              Q_ARG(bool, true));
                                }
                            }
                        }
                    }
                }
                return true; // Consume raw mouse input while pointer lock owns relative motion.
            }
        }
        return false; // Let Qt process standard messages
    }
};

static WindowsRawInputFilter* g_nativeEventFilter = nullptr;
#endif

class InputEventFilter : public QObject {
protected:
    bool eventFilter(QObject* watched, QEvent* event) override {
        if (!g_pointerLocked || !g_streamBridge) {
            return QObject::eventFilter(watched, event);
        }

        if (event->type() == QEvent::MouseMove) {
            QMouseEvent* me = static_cast<QMouseEvent*>(event);
            
            QWindow* window = QGuiApplication::focusWindow();
            if (!window) {
                auto windows = QGuiApplication::allWindows();
                if (!windows.isEmpty()) window = windows.first();
            }
            if (window) {
                int oldGlobalX = g_globalCenterX;
                int oldGlobalY = g_globalCenterY;
                g_windowWidth = window->width();
                g_windowHeight = window->height();
                g_centerX = g_windowWidth / 2;
                g_centerY = g_windowHeight / 2;
                QPoint gCenter = window->mapToGlobal(QPoint(g_centerX, g_centerY));
                g_globalCenterX = gCenter.x();
                g_globalCenterY = gCenter.y();

                if (g_globalCenterX != oldGlobalX || g_globalCenterY != oldGlobalY) {
                    g_lastGlobalX = g_globalCenterX;
                    g_lastGlobalY = g_globalCenterY;
                    g_pendingWarps = 0;
                }
            }

#if defined(Q_OS_WIN)
            // On Windows, WindowsRawInputFilter handles relative mouse moves.
            // We only keep the cursor confined to the center of the window to avoid escaping.
            int dx = me->position().x() - g_centerX;
            int dy = me->position().y() - g_centerY;
            if (std::abs(dx) > g_windowWidth / 4 || std::abs(dy) > g_windowHeight / 4) {
                QCursor::setPos(g_globalCenterX, g_globalCenterY);
            }
            return true; // Consume the event so QML doesn't process it
#else
            // On Linux/macOS, measure mouse delta using global coordinates
            // to avoid warp-loop feedback and double-counting during fast movements.
            int gx = std::round(me->globalPosition().x());
            int gy = std::round(me->globalPosition().y());

            // After a warp to the centre was asked for, moves made before it
            // took effect still arrive: they are counted from the last place
            // of the pointer, and the first move nearer the centre than that
            // place is counted from the centre. Counting all of them from the
            // centre added the whole way back to it to a fast move: 400
            // pixels of the hand became 730 at 10000 pixels a second
            // (2026-12-07).
            int rx;
            int ry;
            if (g_pendingWarps > 0) {
                const int fromLast = std::abs(gx - g_lastGlobalX) + std::abs(gy - g_lastGlobalY);
                const int fromCenter = std::abs(gx - g_globalCenterX) + std::abs(gy - g_globalCenterY);
                if (fromCenter < fromLast) {
                    g_pendingWarps = 0;
                    rx = gx - g_globalCenterX;
                    ry = gy - g_globalCenterY;
                } else {
                    rx = gx - g_lastGlobalX;
                    ry = gy - g_lastGlobalY;
                }
            } else {
                rx = gx - g_lastGlobalX;
                ry = gy - g_lastGlobalY;
            }

            g_lastGlobalX = gx;
            g_lastGlobalY = gy;

            // LUNARIS_POINTER_TRACE=1: every relative move of a locked pointer.
            static const bool tracePointer = qEnvironmentVariableIntValue("LUNARIS_POINTER_TRACE") > 0;
            if (tracePointer) {
                std::cerr << "ptr_trace t=" << QDateTime::currentMSecsSinceEpoch() << " rx=" << rx << " ry=" << ry << " at=" << gx << "," << gy
                          << " warps=" << g_pendingWarps << std::endl;
            }

            if (rx != 0 || ry != 0) {
                QMetaObject::invokeMethod(g_streamBridge, "sendMouseMove",
                                          Qt::DirectConnection,
                                          Q_ARG(::std::int32_t, (::std::int32_t)me->position().x()),
                                          Q_ARG(::std::int32_t, (::std::int32_t)me->position().y()),
                                          Q_ARG(::std::int32_t, g_windowWidth),
                                          Q_ARG(::std::int32_t, g_windowHeight),
                                          Q_ARG(::std::int32_t, rx),
                                          Q_ARG(::std::int32_t, ry),
                                          Q_ARG(bool, true));
            }

            int dx_from_center = me->position().x() - g_centerX;
            int dy_from_center = me->position().y() - g_centerY;
            if (std::abs(dx_from_center) > g_windowWidth / 4 || std::abs(dy_from_center) > g_windowHeight / 4) {
                // Asked again with every move until it has taken effect.
                g_pendingWarps = 1;
                QCursor::setPos(g_globalCenterX, g_globalCenterY);
            }
            return true;
#endif
        }

        if (event->type() == QEvent::MouseButtonPress) {
            QMouseEvent* me = static_cast<QMouseEvent*>(event);
            QMetaObject::invokeMethod(g_streamBridge, "sendMouseClick",
                                      Qt::DirectConnection,
                                      Q_ARG(::std::int32_t, getButtonCode(me->button())),
                                      Q_ARG(bool, true));
            return true;
        }

        if (event->type() == QEvent::MouseButtonRelease) {
            QMouseEvent* me = static_cast<QMouseEvent*>(event);
            QMetaObject::invokeMethod(g_streamBridge, "sendMouseClick",
                                      Qt::DirectConnection,
                                      Q_ARG(::std::int32_t, getButtonCode(me->button())),
                                      Q_ARG(bool, false));
            return true;
        }

        if (event->type() == QEvent::Wheel) {
            QWheelEvent* we = static_cast<QWheelEvent*>(event);
            QMetaObject::invokeMethod(g_streamBridge, "sendMouseWheel",
                                      Qt::DirectConnection,
                                      Q_ARG(::std::int32_t, we->angleDelta().x()),
                                      Q_ARG(::std::int32_t, we->angleDelta().y()));
            return true;
        }

        return QObject::eventFilter(watched, event);
    }
};

static InputEventFilter* g_eventFilter = nullptr;

void register_bridge_instance(StreamBridge* bridge) {
    g_streamBridge = (QObject*)bridge;
    std::cerr << "Lunaris Client: register_bridge_instance - Registered active bridge pointer." << std::endl;
}

static bool g_cursorOverrideActive = false;

void set_pointer_locked_helper(bool locked) {
    g_pointerLocked = locked;
    std::cerr << "Lunaris Client: set_pointer_locked_helper(" << (locked ? "true" : "false") << ")" << std::endl;
    
    if (locked) {
        if (!g_cursorOverrideActive) {
            QGuiApplication::setOverrideCursor(QCursor(Qt::BlankCursor));
            g_cursorOverrideActive = true;
        }

        if (!g_eventFilter) {
            g_eventFilter = new InputEventFilter();
        }
        QGuiApplication::instance()->installEventFilter(g_eventFilter);

        QWindow* window = QGuiApplication::focusWindow();
        if (!window) {
            auto windows = QGuiApplication::allWindows();
            if (!windows.isEmpty()) window = windows.first();
        }
        if (window) {
            g_windowWidth = window->width();
            g_windowHeight = window->height();
            g_centerX = g_windowWidth / 2;
            g_centerY = g_windowHeight / 2;
            QPoint gCenter = window->mapToGlobal(QPoint(g_centerX, g_centerY));
            g_globalCenterX = gCenter.x();
            g_globalCenterY = gCenter.y();

            // Initial warp. Moves are counted from where the pointer is now
            // until the warp has taken effect (see the event filter).
            const QPoint now = QCursor::pos();
            g_lastGlobalX = now.x();
            g_lastGlobalY = now.y();
            g_pendingWarps = 1;
            QCursor::setPos(g_globalCenterX, g_globalCenterY);

#if defined(Q_OS_WIN)
            if (!g_nativeEventFilter) {
                g_nativeEventFilter = new WindowsRawInputFilter();
            }
            QGuiApplication::instance()->installNativeEventFilter(g_nativeEventFilter);
            register_raw_input((HWND)window->winId());
#endif
        }
    } else {
        if (g_cursorOverrideActive) {
            QGuiApplication::restoreOverrideCursor();
            g_cursorOverrideActive = false;
        }

        if (g_eventFilter) {
            QGuiApplication::instance()->removeEventFilter(g_eventFilter);
        }
#if defined(Q_OS_WIN)
        if (g_nativeEventFilter) {
            QGuiApplication::instance()->removeNativeEventFilter(g_nativeEventFilter);
        }
#endif
        g_pendingWarps = 0;
    }
}

namespace {
// QApplication keeps references to argc/argv for its whole lifetime.
int g_app_argc = 1;
char g_app_arg0[] = "lunaris-client";
char *g_app_argv[] = {g_app_arg0, nullptr};
QApplication *g_widgets_app = nullptr;
}

#if defined(Q_OS_MACOS)
// macOS hands a clicked `lunaris://` link to the app as an Apple event, which
// Qt turns into a QFileOpenEvent: the link is never on the command line, also
// not when the click starts the app. It goes the way a link from a second
// copy of the app goes on the other systems (lib.rs).
extern "C" void lunaris_handle_opened_url(const char* url);

namespace {
// The macOS virtual key code of the key event being delivered, plus 1 (0: not
// a key event yet). Qt gives QML no scan code on macOS, and the virtual key
// code names the key's position, which is what the host is sent.
std::atomic<unsigned int> g_nativeKeyPosition{0};

class MacApplicationFilter : public QObject {
public:
    using QObject::QObject;

protected:
    bool eventFilter(QObject* watched, QEvent* event) override {
        if (event->type() == QEvent::KeyPress || event->type() == QEvent::KeyRelease) {
            // Seen here before the stream view's key handler runs for the
            // same event. Qt gives the modifier keys no code (0, which is
            // the A key's): those are told by Qt's key.
            auto* ke = static_cast<QKeyEvent*>(event);
            bool modifier = false;
            switch (ke->key()) {
            case Qt::Key_Shift: case Qt::Key_Control: case Qt::Key_Meta: case Qt::Key_Alt:
            case Qt::Key_AltGr: case Qt::Key_CapsLock:
                modifier = true;
                break;
            default:
                break;
            }
            g_nativeKeyPosition.store(modifier ? 0 : ke->nativeVirtualKey() + 1, std::memory_order_relaxed);
        }
        if (event->type() == QEvent::FileOpen) {
            const QUrl url = static_cast<QFileOpenEvent*>(event)->url();
            if (url.scheme() == QLatin1String("lunaris")) {
                lunaris_handle_opened_url(url.toString(QUrl::FullyEncoded).toUtf8().constData());
                return true;
            }
        }
        return QObject::eventFilter(watched, event);
    }
};
} // namespace

extern "C" unsigned int lunaris_native_key_position() {
    return g_nativeKeyPosition.load(std::memory_order_relaxed);
}
#endif

// The windows' icon: the application's an application window shows
// (app_icon.rs), from the Qt thread.
extern "C" void lunaris_set_application_icon(const char* path) {
    const QIcon icon(QString::fromUtf8(path));
    if (!icon.isNull()) {
        QGuiApplication::setWindowIcon(icon);
    }
}

void create_widgets_application() {
    if (!g_widgets_app) {
#if defined(Q_OS_MACOS)
        // Qt swaps Control and Command on macOS (Command reads as Control):
        // the host is sent the keys as they are, Command as the Windows key.
        QCoreApplication::setAttribute(Qt::AA_MacDontSwapCtrlAndMeta);
#endif
        g_widgets_app = new QApplication(g_app_argc, g_app_argv);
#if defined(Q_OS_MACOS)
        g_widgets_app->installEventFilter(new MacApplicationFilter(g_widgets_app));
#endif
#ifdef LUNARIS_VERSION
        QCoreApplication::setApplicationVersion(QStringLiteral(LUNARIS_VERSION));
#endif
        // The window's icon. On Wayland a window has no icon of its own: the
        // desktop takes it from the desktop entry named here (the app id).
        // An application window has its application's (app_icon.rs).
        QGuiApplication::setDesktopFileName(qEnvironmentVariable("LUNARIS_DESKTOP_FILE", QStringLiteral("lunaris-client")));
        QGuiApplication::setWindowIcon(QIcon(QStringLiteral(":/icon.png")));
#if defined(Q_OS_LINUX)
        // KDE's platform theme switches Qt Quick Controls to "org.kde.desktop"
        // as soon as a QApplication exists; that style breaks our custom
        // controls. Keep Qt's stock Linux default unless the user chose one.
        if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE")) {
            QQuickStyle::setStyle(QStringLiteral("Fusion"));
        }
#endif
#if defined(Q_OS_MACOS)
        // The native "macOS" style, the default there, does not let controls
        // be customised (backgrounds, indicators): ours would lose their look.
        if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE")) {
            QQuickStyle::setStyle(QStringLiteral("Fusion"));
        }
#endif
    }
}

int exec_widgets_application() {
    return QApplication::exec();
}
