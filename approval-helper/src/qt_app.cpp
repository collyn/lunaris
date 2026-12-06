#include "qt_app.h"
#include <QAction>
#include <QApplication>
#include <QByteArray>
#include <QCursor>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QFileDialog>
#include <QFileInfo>
#include <QHBoxLayout>
#include <QIcon>
#include <QImage>
#include <QPainter>
#include <QPalette>
#include <QPixmap>
#include <QSettings>
#include <QStyleHints>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLineEdit>
#include <QListWidget>
#include <QLocale>
#include <QMenu>
#include <QPushButton>
#include <QRegularExpression>
#include <QSet>
#include <QSystemTrayIcon>
#include <QTimer>
#include <QUrl>
#include <QVBoxLayout>
#include <QWidget>
#include <cstddef>

// tray.rs
extern "C" {
bool lunaris_helper_connected();
std::size_t lunaris_helper_web_url(unsigned char *buf, std::size_t len);
void lunaris_helper_restart();
bool lunaris_helper_chat_available();
char *lunaris_helper_chat_take();
void lunaris_helper_string_free(char *s);
void lunaris_helper_chat_send(const char *text, const char *file_path);
char *lunaris_helper_viewers();
}

namespace {
// QApplication keeps references to argc/argv for its whole lifetime.
int g_argc = 1;
char g_arg0[] = "lunaris-approval-helper";
char *g_argv[] = {g_arg0, nullptr};
QApplication *g_app = nullptr;
QSystemTrayIcon *g_tray = nullptr;

// The texts of client-qml/qml/I18n.qml; Vietnamese when the system is.
QString text(const char *en, const char *vi) {
    return QString::fromUtf8(QLocale::system().name().startsWith(QLatin1String("vi")) ? vi : en);
}

QString web_url() {
    QByteArray buf(2048, '\0');
    std::size_t n = lunaris_helper_web_url(reinterpret_cast<unsigned char *>(buf.data()), buf.size());
    if (n == 0 || n > static_cast<std::size_t>(buf.size()))
        return QString();
    return QString::fromUtf8(buf.constData(), static_cast<int>(n));
}

// ---- The chat of this computer's sessions (agent/src/chat.rs) ----
// The people watching this computer and the person here write to each
// other. Lines are shown as plain text, never as markup: they come from
// the other side.
QWidget *g_chat = nullptr;
QListWidget *g_chat_lines = nullptr;
QLineEdit *g_chat_input = nullptr;
QPushButton *g_chat_send = nullptr;
QPushButton *g_chat_file = nullptr;
QSet<QString> g_chat_seen;

QString human_size(double bytes) {
    const char *units[] = {"B", "KB", "MB", "GB", "TB"};
    int unit = 0;
    while (bytes >= 1024.0 && unit < 4) {
        bytes /= 1024.0;
        unit += 1;
    }
    return QString::number(bytes, 'f', unit == 0 ? 0 : 1) + QLatin1Char(' ') + QLatin1String(units[unit]);
}

// A path of this computer's own disks. A line names its file by a path the
// other side wrote: one that points at another machine (\\server\share,
// //server/share) is never opened, nor looked at, from here.
bool is_local_path(const QString &path) {
#ifdef Q_OS_WIN
    return path.size() >= 3 && path.at(0).isLetter() && path.at(1) == QLatin1Char(':') &&
           (path.at(2) == QLatin1Char('\\') || path.at(2) == QLatin1Char('/'));
#else
    return path.startsWith(QLatin1Char('/')) && !path.startsWith(QLatin1String("//"));
#endif
}

void chat_submit() {
    const QString line = g_chat_input->text().trimmed();
    if (line.isEmpty() || !lunaris_helper_chat_available())
        return;
    lunaris_helper_chat_send(line.toUtf8().constData(), nullptr);
    g_chat_input->clear();
}

void chat_pick_file() {
    if (!lunaris_helper_chat_available())
        return;
    const QStringList paths = QFileDialog::getOpenFileNames(
        g_chat, text("Send files to the people watching this computer", "Gửi file cho những người đang xem máy này"));
    for (const QString &path : paths)
        lunaris_helper_chat_send(nullptr, QDir::toNativeSeparators(path).toUtf8().constData());
}

void create_chat_window() {
    if (g_chat)
        return;
    g_chat = new QWidget();
    g_chat->setWindowTitle(text("Lunaris chat", "Trò chuyện Lunaris"));
    g_chat->setWindowIcon(QIcon(QStringLiteral(":/icons/icon.png")));
    g_chat->resize(380, 460);
    // A new line brings the window up without taking the keyboard from
    // what the person here is doing.
    g_chat->setAttribute(Qt::WA_ShowWithoutActivating);
#ifdef Q_OS_MACOS
    // The menu bar helper is never the active app, and macOS puts the window
    // of an inactive app behind the active one's: a chat that comes in would
    // open unseen. It floats above the others instead (still not taking the
    // keyboard).
    g_chat->setWindowFlag(Qt::WindowStaysOnTopHint, true);
#endif

    g_chat_lines = new QListWidget(g_chat);
    g_chat_lines->setWordWrap(true);
    g_chat_lines->setTextElideMode(Qt::ElideNone);
    g_chat_lines->setSelectionMode(QAbstractItemView::SingleSelection);
    g_chat_lines->setVerticalScrollMode(QAbstractItemView::ScrollPerPixel);
    g_chat_lines->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);

    g_chat_input = new QLineEdit(g_chat);
    g_chat_input->setMaxLength(1000);
    g_chat_input->setPlaceholderText(text("Write a message", "Nhập tin nhắn"));
    g_chat_send = new QPushButton(text("Send", "Gửi"), g_chat);
    g_chat_send->setDefault(true);
    g_chat_file = new QPushButton(text("File…", "File…"), g_chat);
    g_chat_file->setToolTip(text("Send files to the people watching this computer (from your home folder)",
                                 "Gửi file cho những người đang xem máy này (file trong thư mục cá nhân)"));

    auto *row = new QHBoxLayout();
    row->addWidget(g_chat_file);
    row->addWidget(g_chat_input, 1);
    row->addWidget(g_chat_send);
    auto *layout = new QVBoxLayout(g_chat);
    layout->addWidget(g_chat_lines, 1);
    layout->addLayout(row);

    QObject::connect(g_chat_send, &QPushButton::clicked, [] { chat_submit(); });
    QObject::connect(g_chat_input, &QLineEdit::returnPressed, [] { chat_submit(); });
    QObject::connect(g_chat_file, &QPushButton::clicked, [] { chat_pick_file(); });
    // A file line, double-clicked: its folder (never the file itself).
    QObject::connect(g_chat_lines, &QListWidget::itemActivated, [](QListWidgetItem *item) {
        const QString path = item->data(Qt::UserRole).toString();
        if (path.isEmpty() || !is_local_path(path))
            return;
        const QFileInfo info(path);
        if (info.exists())
            QDesktopServices::openUrl(QUrl::fromLocalFile(info.absolutePath()));
    });
}

void show_chat_window(bool activate) {
    create_chat_window();
    if (!g_chat->isVisible())
        g_chat->show();
#ifdef Q_OS_MACOS
    g_chat->raise();
#endif
    if (activate) {
        g_chat->raise();
        g_chat->activateWindow();
        g_chat_input->setFocus();
    }
}

// Shows the lines that came since the last look; a line from someone else
// brings the window up.
void chat_poll() {
    const bool available = lunaris_helper_chat_available();
    if (g_chat) {
        g_chat_input->setEnabled(available);
        g_chat_send->setEnabled(available);
        g_chat_file->setEnabled(available);
    }
    char *raw = lunaris_helper_chat_take();
    if (!raw)
        return;
    const QJsonDocument doc = QJsonDocument::fromJson(QByteArray(raw));
    lunaris_helper_string_free(raw);
    if (!doc.isArray())
        return;
    create_chat_window();
    bool from_others = false;
    QString last_from;
    QString last_text;
    const QJsonArray lines = doc.array();
    for (const QJsonValue &value : lines) {
        const QJsonObject line = value.toObject();
        const bool mine = line.value(QStringLiteral("from_host")).toBool();
        const QString id = line.value(QStringLiteral("id")).toString();
        const QString from = line.value(QStringLiteral("from")).toString();
        // The agent shows the last lines again to a helper that starts.
        const QString key = (mine ? QStringLiteral("h:") : QStringLiteral("c:")) + from + QLatin1Char(':') + id;
        if (id.isEmpty() || g_chat_seen.contains(key))
            continue;
        g_chat_seen.insert(key);

        const QString who = mine ? text("You", "Bạn") : (from.isEmpty() ? text("Someone", "Ai đó") : from);
        const qint64 sent_at = static_cast<qint64>(line.value(QStringLiteral("sent_at")).toDouble());
        const QString time = (sent_at > 0 ? QDateTime::fromMSecsSinceEpoch(sent_at) : QDateTime::currentDateTime())
                                 .toString(QStringLiteral("HH:mm"));
        QString body = line.value(QStringLiteral("text")).toString();
        QString path;
        const QJsonObject file = line.value(QStringLiteral("file")).toObject();
        const QString file_name = file.value(QStringLiteral("name")).toString();
        if (!file_name.isEmpty()) {
            path = file.value(QStringLiteral("path")).toString();
            if (!body.isEmpty())
                body += QLatin1Char('\n');
            body += text("File: ", "File: ") + file_name + QStringLiteral(" (") + human_size(file.value(QStringLiteral("size")).toDouble()) + QLatin1Char(')');
            if (!path.isEmpty() && is_local_path(path))
                body += QLatin1Char('\n') + text("Double-click to open its folder", "Nhấp đúp để mở thư mục chứa file");
        }
        auto *item = new QListWidgetItem(who + QStringLiteral("  ") + time + QLatin1Char('\n') + body, g_chat_lines);
        item->setData(Qt::UserRole, path);
        item->setTextAlignment(mine ? Qt::AlignRight : Qt::AlignLeft);
        if (!mine) {
            from_others = true;
            last_from = who;
            last_text = body;
        }
    }
    // What the list keeps is bounded, like what it has seen.
    while (g_chat_lines->count() > 500)
        delete g_chat_lines->takeItem(0);
    if (g_chat_seen.size() > 5000)
        g_chat_seen.clear();
    g_chat_lines->scrollToBottom();
    if (from_others) {
        const bool was_hidden = !g_chat->isVisible();
        show_chat_window(false);
        if (was_hidden || !g_chat->isActiveWindow())
            tray_show_message(last_from, last_text.left(200), 6000);
    }
}
} // namespace

void create_widgets_application() {
    if (!g_app) {
        g_app = new QApplication(g_argc, g_argv);
        // Only a tray and a window that hides: keep running.
        QApplication::setQuitOnLastWindowClosed(false);
        // Nor when the tray icon is hidden while the agent is away (it
        // restarted): Qt 6 then quit through its quit lock, and the helper
        // was gone until the next login. Only "Exit" in the menu quits.
        QCoreApplication::setQuitLockEnabled(false);
    }
}

// The one-colour mark (as in the macOS menu bar), on square icons in one
// colour: Windows and Linux trays have no template images, so the tray
// shows the white or the black one to suit the taskbar or panel. The
// tray-mono-<side>.png files are tray-mono.svg drawn <side> pixels wide
// (rsvg-convert -w <side>). `watched`: with a green dot in the corner,
// shown while someone is connected to this computer.
QIcon tray_mono_icon(bool white, bool watched) {
    QIcon icon;
    for (int side : {16, 20, 24, 32, 40, 48, 64}) {
        const QImage mark = QImage(QStringLiteral(":/icons/tray-mono-%1.png").arg(side))
                                .convertToFormat(QImage::Format_ARGB32_Premultiplied);
        QImage square(side, side, QImage::Format_ARGB32_Premultiplied);
        square.fill(Qt::transparent);
        const QImage scaled = mark.scaled(side, side, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        QPainter painter(&square);
        painter.drawImage((side - scaled.width()) / 2, (side - scaled.height()) / 2, scaled);
        // Keep the mark's shape (alpha), in one colour.
        painter.setCompositionMode(QPainter::CompositionMode_SourceIn);
        painter.fillRect(square.rect(), white ? Qt::white : Qt::black);
        if (watched) {
            // The dot, bottom right, with a gap around it so that it reads
            // on the mark at 16 pixels too.
            const qreal d = side * 0.46;
            const qreal gap = qMax<qreal>(1.0, side / 14.0);
            const QRectF dot(side - d, side - d, d, d);
            painter.setRenderHint(QPainter::Antialiasing);
            painter.setPen(Qt::NoPen);
            painter.setCompositionMode(QPainter::CompositionMode_Clear);
            painter.setBrush(Qt::black);
            painter.drawEllipse(dot.adjusted(-gap, -gap, gap, gap));
            painter.setCompositionMode(QPainter::CompositionMode_SourceOver);
            painter.setBrush(QColor(0x22, 0xc5, 0x5e));
            painter.drawEllipse(dot);
        }
        painter.end();
        icon.addPixmap(QPixmap::fromImage(square));
    }
    return icon;
}

// Whether the taskbar or panel is dark, so the tray icon is white.
bool tray_is_dark() {
#ifdef Q_OS_WIN
    // The taskbar follows "Windows mode" (SystemUsesLightTheme), not the
    // apps' mode. Absent before Windows 10 1903, whose taskbar is dark.
    QSettings personalize(QStringLiteral("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                          QSettings::NativeFormat);
    return personalize.value(QStringLiteral("SystemUsesLightTheme"), 0).toInt() == 0;
#else
    // GNOME's top bar is dark in the light style too.
    const QByteArray desktop = qgetenv("XDG_CURRENT_DESKTOP").toLower();
    if (desktop.contains("gnome") || desktop.contains("unity"))
        return true;
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    switch (QGuiApplication::styleHints()->colorScheme()) {
    case Qt::ColorScheme::Dark:
        return true;
    case Qt::ColorScheme::Light:
        return false;
    default:
        break;
    }
#endif
    return QGuiApplication::palette().color(QPalette::Window).lightness() < 128;
#endif
}

// Shows the icon that suits the taskbar or panel now (they can change
// theme while the helper runs), with the green dot while someone is
// connected (`watched`).
void update_tray_icon(bool watched) {
    static int shown = -1;
    const bool dark = tray_is_dark();
    const int wanted = (dark ? 1 : 0) | (watched ? 2 : 0);
    if (shown == wanted)
        return;
    shown = wanted;
#ifdef Q_OS_MACOS
    // Nobody connected: the template image, which macOS draws black or
    // white itself. A template has no colours, so the dot needs an
    // ordinary icon.
    if (!watched) {
        QIcon trayIcon(QStringLiteral(":/icons/tray-mono.png"));
        trayIcon.setIsMask(true);
        g_tray->setIcon(trayIcon);
        return;
    }
#endif
    static const QIcon icons[4] = {tray_mono_icon(false, false), tray_mono_icon(true, false),
                                   tray_mono_icon(false, true), tray_mono_icon(true, true)};
    g_tray->setIcon(icons[wanted]);
}

// Who is connected to this computer now, one name per session (an empty
// name: not known); empty while nobody is.
QStringList viewers_now(bool *anyone) {
    char *raw = lunaris_helper_viewers();
    *anyone = raw != nullptr;
    if (!raw)
        return {};
    const QStringList names = QString::fromUtf8(raw).split(QLatin1Char('\n'));
    lunaris_helper_string_free(raw);
    return names;
}

// "alice", "alice, bob", "alice and 2 others": who is connected, short.
QString viewers_text(const QStringList &names) {
    QStringList known;
    for (const QString &name : names) {
        if (!name.isEmpty() && !known.contains(name))
            known.append(name);
    }
    const int unknown = names.size() - names.filter(QRegularExpression(QStringLiteral(".+"))).size();
    if (known.isEmpty()) {
        return names.size() == 1 ? text("Someone", "Có người")
                                 : text("%1 people", "%1 người").arg(names.size());
    }
    QString shown = known.mid(0, 3).join(QStringLiteral(", "));
    const int more = (known.size() - qMin<int>(known.size(), 3)) + unknown;
    if (more > 0)
        shown += text(" and %1 more", " và %1 người nữa").arg(more);
    return shown;
}

void create_tray() {
    if (g_tray || !g_app)
        return;
    // A QMenu and QSystemTrayIcon of Qt Widgets: the Qt.labs.platform menu
    // showed nothing on right-click (Windows, and Linux trays).
    auto *menu = new QMenu();
    // Who is connected now: shown while someone is.
    QAction *watching = menu->addAction(QString());
    watching->setEnabled(false);
    watching->setVisible(false);
    QAction *status = menu->addAction(text("You are asked before anyone connects without the password",
                                           "Bạn sẽ được hỏi trước khi ai đó kết nối mà không có mật khẩu"));
    status->setEnabled(false);
    menu->addSeparator();
    QAction *chat = menu->addAction(text("Chat with the people watching this computer", "Trò chuyện với người đang xem máy này"));
    QAction *open = menu->addAction(text("Open the Lunaris web page", "Mở trang web Lunaris"));
    QAction *restart = menu->addAction(text("Restart the agent", "Khởi động lại agent"));
    menu->addSeparator();
    QAction *quit = menu->addAction(text("Exit", "Thoát"));

    QObject::connect(open, &QAction::triggered, [] {
        const QString url = web_url();
        if (!url.isEmpty())
            QDesktopServices::openUrl(QUrl(url));
    });
    QObject::connect(chat, &QAction::triggered, [] { show_chat_window(true); });
    QObject::connect(restart, &QAction::triggered, [] { lunaris_helper_restart(); });
    QObject::connect(quit, &QAction::triggered, [] { QApplication::quit(); });

    // The one-colour mark (as on the web page); on the macOS menu bar a
    // template image that macOS draws black or white to suit it.
    g_tray = new QSystemTrayIcon();
    update_tray_icon(false);
    // For tests: the four icons (black or white, with and without the dot)
    // as pictures in the folder LUNARIS_TRAY_ICON_DUMP names.
    const QString dump = qEnvironmentVariable("LUNARIS_TRAY_ICON_DUMP");
    if (!dump.isEmpty()) {
        for (int i = 0; i < 4; ++i) {
            tray_mono_icon(i & 1, i & 2).pixmap(64, 64).save(
                QStringLiteral("%1/tray-%2%3.png").arg(dump, (i & 1) ? "white" : "black", (i & 2) ? "-connected" : ""));
            tray_mono_icon(i & 1, i & 2).pixmap(16, 16).save(
                QStringLiteral("%1/tray-%2%3-16.png").arg(dump, (i & 1) ? "white" : "black", (i & 2) ? "-connected" : ""));
        }
    }
    g_tray->setToolTip(QStringLiteral("Lunaris Agent"));
    g_tray->setContextMenu(menu);
#ifndef Q_OS_MACOS
    // A left click shows the same menu (Windows gives it only the right;
    // the macOS menu bar opens it by itself).
    QObject::connect(g_tray, &QSystemTrayIcon::activated, [menu](QSystemTrayIcon::ActivationReason reason) {
        // Not on Wayland: a popup there needs a parent window that had input
        // ("Failed to create grabbing popup"), and the tray has none; the
        // panel shows the menu itself on a right click.
        if (reason == QSystemTrayIcon::Trigger && QGuiApplication::platformName() != QLatin1String("wayland"))
            menu->popup(QCursor::pos());
    });
#endif

    // Shown while an agent lets this helper answer; what it offers follows.
    auto refresh = [open, restart, chat, watching] {
        const bool connected = lunaris_helper_connected();
        chat->setEnabled(connected && lunaris_helper_chat_available());
        open->setEnabled(connected && !web_url().isEmpty());
        restart->setEnabled(connected);
        // Who is connected to this computer: the green dot, the tooltip and
        // the menu's first line while someone is; a notification when
        // someone comes and when the last one leaves.
        bool watched = false;
        const QStringList names = viewers_now(&watched);
        watched = watched && connected;
        update_tray_icon(watched);
        if (g_tray->isVisible() != connected)
            g_tray->setVisible(connected);
        static QStringList last;
        static bool was_watched = false;
        if (watched != was_watched || names != last) {
            const QString who = watched ? viewers_text(names) : QString();
            watching->setVisible(watched);
            watching->setText(text("Connected now: %1", "Đang kết nối: %1").arg(who));
            g_tray->setToolTip(watched ? text("Lunaris Agent: %1 connected to this computer", "Lunaris Agent: %1 đang kết nối vào máy này").arg(who)
                                       : QStringLiteral("Lunaris Agent"));
            if (watched && names.size() > last.size()) {
                // The one who came is the last of the list.
                const QString came = viewers_text({names.last()});
                tray_show_message(text("Someone is connected to this computer", "Có người đang kết nối vào máy này"),
                                  names.size() > 1
                                      ? text("%1 connected. Connected now: %2", "%1 vừa kết nối. Đang kết nối: %2").arg(came, who)
                                      : text("%1 can see this screen now", "%1 đang xem màn hình này").arg(came),
                                  6000);
            } else if (!watched && was_watched && connected) {
                tray_show_message(QStringLiteral("Lunaris"),
                                  text("Nobody is connected to this computer any more", "Không còn ai kết nối vào máy này"), 4000);
            }
            last = watched ? names : QStringList();
            was_watched = watched;
        }
    };
    auto *timer = new QTimer(g_tray);
    QObject::connect(timer, &QTimer::timeout, refresh);
    timer->start(1000);
    // The menu is up to date when it opens, not up to a second late.
    QObject::connect(menu, &QMenu::aboutToShow, refresh);
    refresh();

    // The chat's lines, as they come.
    auto *chat_timer = new QTimer(g_tray);
    QObject::connect(chat_timer, &QTimer::timeout, [] { chat_poll(); });
    chat_timer->start(300);
}

void tray_show_message(const QString &title, const QString &message, int timeout_ms) {
    if (g_tray && g_tray->isVisible() && QSystemTrayIcon::supportsMessages())
        g_tray->showMessage(title, message, QSystemTrayIcon::Information, timeout_ms);
}

int exec_widgets_application() {
    return QApplication::exec();
}
