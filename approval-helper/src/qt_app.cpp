#include "qt_app.h"
#include <QAction>
#include <QApplication>
#include <QByteArray>
#include <QCursor>
#include <QDateTime>
#include <QElapsedTimer>
#include <QDesktopServices>
#include <QDir>
#include <QFileDialog>
#include <QFileInfo>
#include <QHBoxLayout>
#include <QIcon>
#include <QCheckBox>
#include <QClipboard>
#include <QMessageBox>
#include <QSignalBlocker>
#include <QEvent>
#include <QEnterEvent>
#include <QFont>
#include <QGraphicsDropShadowEffect>
#include <QStyle>
#include <QLabel>
#include <QPlainTextEdit>
#include <QProcess>
#include <QTemporaryDir>
#include <QFile>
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
#include <QLockFile>
#include <QStandardPaths>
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
#include <QScreen>
#include <QMouseEvent>
#include <QWidget>
#include <QPointer>
#include <cstdint>
#include <algorithm>
#include <cstddef>
#include <cstdlib>
#include <atomic>
#include <mutex>
#include <thread>
#ifdef Q_OS_MACOS
#include <unistd.h>
#endif
#ifdef Q_OS_WIN
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <string>
#include <windows.h>
#include <shellapi.h>
#endif

// tray.rs
extern "C" {
bool lunaris_helper_connected();
std::size_t lunaris_helper_web_url(unsigned char *buf, std::size_t len);
void lunaris_helper_restart();
int lunaris_helper_joined();
bool lunaris_helper_join_wanted();
bool lunaris_helper_app_available();
bool lunaris_helper_app_open();
bool lunaris_helper_app_manage();
bool lunaris_helper_chat_available();
char *lunaris_helper_chat_take();
void lunaris_helper_string_free(char *s);
void lunaris_helper_chat_send(const char *text, const char *file_path);
char *lunaris_helper_viewers();
char *lunaris_helper_people();
bool lunaris_helper_id_session();
void lunaris_helper_disconnect(const char *id);
bool lunaris_helper_known(const char *id);
void lunaris_helper_id_ask(bool password);
char *lunaris_helper_id_here();
void lunaris_helper_disconnect_all();
char *lunaris_helper_id_state();
std::uint64_t lunaris_helper_cover_version();
char *lunaris_helper_cover();
}

namespace {
// QApplication keeps references to argc/argv for its whole lifetime.
int g_argc = 1;
char g_arg0[] = "lunaris-approval-helper";
char *g_argv[] = {g_arg0, nullptr};
QApplication *g_app = nullptr;
QSystemTrayIcon *g_tray = nullptr;
// The one helper of this person that shows the tray icon. A second one
// (the "Lunaris Agent" entry of the applications menu while the first
// runs) shows only its "Join a server" window and ends with it.
bool g_primary = true;
QLockFile *g_lock = nullptr;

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
    // The helper is never the active program, and the system puts the window
    // of one that is not behind the active one's: a chat that comes in would
    // open unseen. It floats above the others instead (still not taking the
    // keyboard).
    g_chat->setWindowFlag(Qt::WindowStaysOnTopHint, true);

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
    g_chat->raise();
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
        // Nobody was there to get it (the agent says so): kept in sight.
        const bool not_sent = line.value(QStringLiteral("not_sent")).toBool();
        if (not_sent)
            body += QLatin1Char('\n') + text("Not sent: nobody is connected", "Chưa gửi được: không có ai đang kết nối");
        auto *item = new QListWidgetItem(who + QStringLiteral("  ") + time + QLatin1Char('\n') + body, g_chat_lines);
        item->setData(Qt::UserRole, path);
        item->setTextAlignment(mine ? Qt::AlignRight : Qt::AlignLeft);
        if (not_sent)
            item->setForeground(QColor(0xdc, 0x26, 0x26));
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
        // was gone until the next login. Only "Close this icon" in the menu quits.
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

QString manage_people();
void manage_disconnect(const QString &id);
QString manage_id(const QString &action, const QString &value);

// While someone controls this computer through Lunadesk ID access (a
// password only: nobody here was asked), a card at the top of the screen
// says so, how long, and ends it with one click, like the panels of
// TeamViewer and RustDesk. Over every window and never taking the focus;
// it can be dragged along the top edge. It folds into a small tab (the dot
// and the time: someone is still seen to be connected) and opens again
// with a click; a new session shows it whole. Someone who comes by this
// computer's ID for the first time is asked about: scams begin like that.
// Not on Wayland, where a
// program cannot place a window or keep it on top: the tray says it there.
class IdBar : public QWidget {
public:
    IdBar()
        : QWidget(nullptr, Qt::FramelessWindowHint | Qt::WindowStaysOnTopHint | Qt::Tool | Qt::WindowDoesNotAcceptFocus |
                               Qt::X11BypassWindowManagerHint) {
        setAttribute(Qt::WA_ShowWithoutActivating);
        setAttribute(Qt::WA_TranslucentBackground);
        setWindowTitle(text("Lunaris: this computer is controlled through Lunadesk",
                            "Lunaris: máy này đang được điều khiển qua Lunadesk"));
        // Dark like the Lunaris session bar, but a warning and not a menu: an
        // amber edge, square corners, and in the bottom right corner above
        // the taskbar (the session bar of a viewer is at the top, and the
        // picture of this screen is shown under it).
        setStyleSheet(QStringLiteral(
            "#card { background: rgba(17, 17, 20, 245); border: 1px solid rgba(245, 158, 11, 140); border-radius: 10px; }"
            "#card[folded=\"true\"] { border-radius: 8px; }"
            "QLabel { background: transparent; }"
            "#dot { background: #f59e0b; border-radius: 4px; }"
            "#title { color: #fafafa; font-size: 14px; font-weight: 600; }"
            "#who { color: #a1a1aa; font-size: 12.5px; }"
            "#sep { background: rgba(255, 255, 255, 38); }"
            "#end { background: transparent; color: #fafafa; border: none; border-radius: 8px; padding: 0 12px;"
            "  height: 32px; font-size: 13.5px; font-weight: 500; }"
            "#end:hover { background: #e81123; color: #ffffff; }"
            "#end:disabled { color: #71717a; background: transparent; }"
            "#ask { color: #fafafa; font-size: 14px; font-weight: 600; }"
            "#why { color: #d4d4d8; font-size: 12.5px; }"
            "#block, #known { background: rgba(255, 255, 255, 20); color: #fafafa; border: none; border-radius: 8px;"
            "  padding: 0 14px; font-size: 13px; }"
            "#block:hover { background: #e81123; }"
            "#known:hover { background: rgba(255, 255, 255, 40); }"
            "#fold { background: transparent; color: #fafafa; border: none; border-radius: 6px; font-size: 13px; }"
            "#fold:hover { background: rgba(255, 255, 255, 26); }"));
        // Room around the pill for its shadow (clicks pass through there:
        // the window is transparent).
        auto *outer = new QVBoxLayout(this);
        outer->setContentsMargins(16, 10, 16, 22);
        card_ = new QWidget(this);
        card_->setObjectName(QStringLiteral("card"));
        card_->setAttribute(Qt::WA_StyledBackground);
        auto *shadow = new QGraphicsDropShadowEffect(card_);
        shadow->setBlurRadius(32);
        shadow->setOffset(0, 8);
        shadow->setColor(QColor(0, 0, 0, 128));
        card_->setGraphicsEffect(shadow);
        outer->addWidget(card_);
        auto *column = new QVBoxLayout(card_);
        column->setContentsMargins(0, 0, 0, 0);
        column->setSpacing(0);
        warn_ = new QWidget(card_);
        auto *warn = new QVBoxLayout(warn_);
        warn->setContentsMargins(16, 14, 16, 6);
        warn->setSpacing(6);
        ask_ = new QLabel(warn_);
        ask_->setObjectName(QStringLiteral("ask"));
        warn->addWidget(ask_);
        auto *why = new QLabel(text("They are here for the first time. A bank, the police or a phone company never asks to control your computer.",
                                    "Họ kết nối vào máy này lần đầu. Ngân hàng, công an hay nhà mạng không bao giờ yêu cầu điều khiển máy của bạn."),
                               warn_);
        why->setObjectName(QStringLiteral("why"));
        why->setWordWrap(true);
        why->setFixedWidth(500);
        why->setMinimumHeight(why->heightForWidth(500));
        warn->addWidget(why);
        auto *answers = new QHBoxLayout();
        answers->setSpacing(8);
        answers->addStretch(1);
        auto *block = new QPushButton(text("Disconnect and block", "Ngắt và chặn"), warn_);
        block->setObjectName(QStringLiteral("block"));
        auto *known = new QPushButton(text("I know them", "Tôi quen"), warn_);
        known->setObjectName(QStringLiteral("known"));
        for (QPushButton *b : {block, known}) {
            b->setCursor(Qt::PointingHandCursor);
            b->setFocusPolicy(Qt::NoFocus);
            b->setFixedHeight(32);
            answers->addWidget(b);
        }
        warn->addLayout(answers);
        warn_->hide();
        column->addWidget(warn_);
        QObject::connect(known, &QPushButton::clicked, this, [this] {
            // The agent knows whose click it was: the one warned about sees
            // this button too. It says when the warning goes (`set_person`).
            if (!lunaris_helper_known(id_.toUtf8().constData())) {
                set_warned(false);
                return;
            }
            const QString asked = id_;
            QTimer::singleShot(1200, this, [this, asked] {
                if (id_ == asked && !warn_->isHidden())
                    ask_->setText(text("Only someone sitting at this computer can answer. Click again there.",
                                       "Chỉ người ngồi tại máy này mới trả lời được. Hãy bấm lại ngay trên máy này."));
            });
        });
        QObject::connect(block, &QPushButton::clicked, this, [this] {
            // Out at once; the list is the agent's own command (on Windows
            // an administrator's question), on a thread of its own.
            manage_disconnect(id_);
            const QString who = viewer_;
            std::thread([who] { manage_id(QStringLiteral("block"), who); }).detach();
            set_warned(false);
            end_->setEnabled(false);
        });
        line_ = new QWidget(card_);
        column->addWidget(line_);
        auto *row = new QHBoxLayout(line_);
        row_ = row;
        row->setSpacing(8);
        auto *dot = new QLabel(card_);
        dot->setObjectName(QStringLiteral("dot"));
        dot->setFixedSize(8, 8);
        row->addWidget(dot);
        title_ = new QLabel(text("Being controlled", "Đang được điều khiển"), card_);
        title_->setObjectName(QStringLiteral("title"));
        row->addWidget(title_);
        who_ = new QLabel(card_);
        who_->setObjectName(QStringLiteral("who"));
        // The name comes from the other side (cleaned by the agent): text only.
        who_->setTextFormat(Qt::PlainText);
        row->addWidget(who_);
        sep_ = new QWidget(card_);
        sep_->setObjectName(QStringLiteral("sep"));
        sep_->setAttribute(Qt::WA_StyledBackground);
        sep_->setFixedSize(1, 18);
        row->addWidget(sep_);
        end_ = new QPushButton(text("Disconnect", "Ngắt kết nối"), card_);
        end_->setObjectName(QStringLiteral("end"));
        end_->setCursor(Qt::PointingHandCursor);
        end_->setFocusPolicy(Qt::NoFocus);
        end_->setFixedHeight(32);
        row->addWidget(end_);
        fold_ = new QPushButton(card_);
        fold_->setObjectName(QStringLiteral("fold"));
        fold_->setCursor(Qt::PointingHandCursor);
        fold_->setFocusPolicy(Qt::NoFocus);
        fold_->setFixedSize(40, 32);
        row->addWidget(fold_);
        QObject::connect(end_, &QPushButton::clicked, this, [this] {
            if (!id_.isEmpty())
                manage_disconnect(id_);
            end_->setEnabled(false);
        });
        QObject::connect(fold_, &QPushButton::clicked, this, [this] { set_folded(!folded_); });
        auto *tick = new QTimer(this);
        QObject::connect(tick, &QTimer::timeout, this, [this] { update_who(); });
        tick->start(1000);
        // Where it was left (its distance from the bottom right corner).
        const QPoint kept = QSettings(QStringLiteral("Lunaris"), QStringLiteral("ApprovalHelper"))
                                .value(QStringLiteral("idBarCorner"), QPoint(0, 0))
                                .toPoint();
        corner_ = QPoint(std::max(0, kept.x()), std::max(0, kept.y()));
        if (QScreen *screen = QGuiApplication::primaryScreen())
            QObject::connect(screen, &QScreen::availableGeometryChanged, this, [this] { place(); });
        set_folded(false);
    }

    // The session shown: connection id, who (as the agent says) and since
    // when (seconds since 1970). A new session shows the bar whole.
    // `viewer`: the ID of its own, "" without one; `first`: never here before.
    void set_person(const QString &id, const QString &name, qint64 since, const QString &viewer, bool first) {
        const bool fresh = id != id_;
        if (fresh) {
            id_ = id;
            viewer_ = viewer;
            end_->setEnabled(true);
            ask_->setText(text("Do you know this person?", "Bạn có quen người này không?"));
            set_warned(first && !viewer.isEmpty());
        } else if (!first && !warn_->isHidden()) {
            set_warned(false);
        }
        name_ = name;
        since_ = since;
        update_who();
        if (fresh && folded_)
            set_folded(false);
        else
            fit();
    }

protected:
    void mousePressEvent(QMouseEvent *e) override {
        press_ = e->globalPosition().toPoint();
        grab_ = press_ - pos();
        grabbing_ = true;
        dragged_ = false;
    }
    // Moved anywhere on the screen; it keeps its distance from the bottom
    // right corner, so folding or a longer name grows it to the left.
    void mouseMoveEvent(QMouseEvent *e) override {
        if (!grabbing_)
            return;
        const QPoint g = e->globalPosition().toPoint();
        if ((g - press_).manhattanLength() > 4)
            dragged_ = true;
        const QRect a = area();
        const QPoint top_left = g - grab_;
        corner_ = QPoint(a.right() + 1 - (top_left.x() + width()), a.bottom() + 1 - (top_left.y() + height()));
        place();
    }
    // Folded it stays faint, clear under the pointer.
    void enterEvent(QEnterEvent *) override { setWindowOpacity(1.0); }
    void leaveEvent(QEvent *) override { setWindowOpacity(folded_ ? kFaint : 1.0); }
    void mouseReleaseEvent(QMouseEvent *) override {
        // A click (not a drag) on the folded tab opens it.
        if (grabbing_ && !dragged_ && folded_)
            set_folded(false);
        if (grabbing_ && dragged_)
            QSettings(QStringLiteral("Lunaris"), QStringLiteral("ApprovalHelper")).setValue(QStringLiteral("idBarCorner"), corner_);
        grabbing_ = false;
    }

private:
    // The question of a first visit; not to be folded away unanswered.
    void set_warned(bool on) {
        warned_ = on;
        warn_->setVisible(on);
        fold_->setVisible(!on && !folded_);
        fit();
    }
    void set_folded(bool folded) {
        folded_ = folded;
        title_->setVisible(!folded);
        sep_->setVisible(!folded);
        end_->setVisible(!folded);
        fold_->setVisible(!folded && !warned_);
        // Whole: 44 px high like the session bar; folded, a small pill of
        // the dot and the time.
        if (folded)
            row_->setContentsMargins(12, 6, 14, 6);
        else
            row_->setContentsMargins(16, 6, 6, 6);
        line_->setFixedHeight(folded ? 32 : 44);
        card_->setProperty("folded", folded);
        card_->style()->unpolish(card_);
        card_->style()->polish(card_);
        // A dash, as a window's minimise button.
        fold_->setText(QString(QChar(0x2014)));
        fold_->setToolTip(text("Make small (click it to open again)", "Thu nhỏ (bấm vào để mở lại)"));
        card_->setToolTip(folded ? text("Being controlled: click to show", "Đang được điều khiển: bấm để hiện") : QString());
        setCursor(folded ? Qt::PointingHandCursor : Qt::ArrowCursor);
        setWindowOpacity(folded && !underMouse() ? kFaint : 1.0);
        update_who();
        fit();
    }
    void fit() {
        card_->adjustSize();
        adjustSize();
        resize(sizeHint());
        place();
    }
    // The screen without the taskbar.
    QRect area() const {
        QScreen *s = QGuiApplication::primaryScreen();
        return s ? s->availableGeometry() : QRect(0, 0, 1280, 720);
    }
    void place() {
        const QRect a = area();
        corner_.setX(std::clamp(corner_.x(), 0, std::max(0, a.width() - width())));
        corner_.setY(std::clamp(corner_.y(), 0, std::max(0, a.height() - height())));
        move(a.right() + 1 - width() - corner_.x(), a.bottom() + 1 - height() - corner_.y());
    }
    void update_who() {
        const qint64 secs = std::max<qint64>(0, QDateTime::currentSecsSinceEpoch() - since_);
        const QString time = secs >= 3600 ? QStringLiteral("%1:%2:%3")
                                                .arg(secs / 3600)
                                                .arg(secs / 60 % 60, 2, 10, QLatin1Char('0'))
                                                .arg(secs % 60, 2, 10, QLatin1Char('0'))
                                          : QStringLiteral("%1:%2").arg(secs / 60, 2, 10, QLatin1Char('0')).arg(secs % 60, 2, 10, QLatin1Char('0'));
        const QString who = name_.isEmpty() ? text("Someone", "Một người") : name_;
        if (folded_) {
            who_->setText(time);
        } else {
            const QString line = QStringLiteral("%1 %2 %3").arg(who, QString(QChar(0x00B7)), time);
            who_->setText(who_->fontMetrics().elidedText(line, Qt::ElideMiddle, 300));
        }
        who_->setToolTip(who);
    }

    static constexpr double kFaint = 0.45;
    QWidget *card_ = nullptr;
    QWidget *warn_ = nullptr;
    QLabel *ask_ = nullptr;
    QWidget *line_ = nullptr;
    QHBoxLayout *row_ = nullptr;
    QLabel *title_ = nullptr;
    QWidget *sep_ = nullptr;
    QLabel *who_ = nullptr;
    QPushButton *end_ = nullptr;
    QPushButton *fold_ = nullptr;
    QString id_, name_, viewer_;
    bool warned_ = false;
    qint64 since_ = 0;
    QPoint press_, grab_;
    bool grabbing_ = false;
    bool dragged_ = false;
    bool folded_ = false;
    // The distance of the window from the bottom right corner of the screen
    // without the taskbar (its transparent margins leave a gap at 0, 0).
    QPoint corner_;
};

// Shows the bar while an ID session is open (`on`), for the first one the
// agent lists; hides it otherwise.
// ---- The covers of this computer's screens (agent/src/cover.rs) ----
// While a viewer asked for this computer's screens to be covered: a window
// over each screen (but those the agent keeps), with the picture and the
// words the administrator set. Not to be closed from here (the people here
// are not to see what is done); it goes when the agent says, or when the
// agent goes away. A hidden one is kept out of the screen captures and lets
// the clicks through: the viewer sees and works on the screen under it.
class CoverWindow : public QWidget {
public:
    CoverWindow(QScreen *screen, const QImage &image, const QString &words, bool hidden)
        : QWidget(nullptr, Qt::FramelessWindowHint | Qt::WindowStaysOnTopHint | Qt::Tool |
                               (hidden ? Qt::WindowTransparentForInput | Qt::WindowDoesNotAcceptFocus : Qt::WindowFlags())),
          m_image(image), m_words(words) {
        setAttribute(Qt::WA_DeleteOnClose);
        setAttribute(Qt::WA_ShowWithoutActivating);
        setAttribute(Qt::WA_OpaquePaintEvent);
        setWindowTitle(QStringLiteral("Lunaris"));
        setScreen(screen);
        setGeometry(screen->geometry());
    }

protected:
    void paintEvent(QPaintEvent *) override {
        QPainter p(this);
        p.setRenderHint(QPainter::SmoothPixmapTransform);
        p.setRenderHint(QPainter::Antialiasing);
        p.fillRect(rect(), QColor(0x10, 0x14, 0x1c));
        if (!m_image.isNull()) {
            // Filling the screen, cut at the sides that do not fit.
            const QSize size = m_image.size().scaled(this->size(), Qt::KeepAspectRatioByExpanding);
            const QRect target(QPoint((width() - size.width()) / 2, (height() - size.height()) / 2), size);
            p.drawImage(target, m_image);
        }
        if (m_words.isEmpty())
            return;
        QFont font = p.font();
        font.setPixelSize(std::max(18, height() / 24));
        font.setWeight(QFont::DemiBold);
        p.setFont(font);
        const int margin = width() / 10;
        const QRect area(margin, 0, width() - 2 * margin, height());
        QRect box = p.boundingRect(area, Qt::AlignCenter | Qt::TextWordWrap, m_words);
        const int pad = font.pixelSize();
        box.adjust(-pad, -pad / 2, pad, pad / 2);
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(0, 0, 0, m_image.isNull() ? 0 : 150));
        p.drawRoundedRect(box, pad / 2, pad / 2);
        p.setPen(Qt::white);
        p.drawText(area, Qt::AlignCenter | Qt::TextWordWrap, m_words);
    }

private:
    QImage m_image;
    QString m_words;
};

// Keeps `w` out of every capture of the screens (WDA_EXCLUDEFROMCAPTURE,
// Windows 10 2004 and later); false where it cannot be.
bool hide_from_capture(QWidget *w) {
#ifdef Q_OS_WIN
#ifndef WDA_EXCLUDEFROMCAPTURE
#define WDA_EXCLUDEFROMCAPTURE 0x00000011
#endif
    const HWND hwnd = reinterpret_cast<HWND>(w->winId());
    return SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) != 0;
#else
    Q_UNUSED(w);
    return false;
#endif
}

QList<QPointer<CoverWindow>> g_covers;
QJsonObject g_cover_shown;

void covers_down() {
    for (auto &w : g_covers)
        if (w)
            w->close();
    g_covers.clear();
}

// Puts the covers up as `cover` says (agent's approval_channel::Cover), on
// the screens there are now.
void covers_up(const QJsonObject &cover) {
    covers_down();
    // Nothing asked (the covers were taken down meanwhile): none.
    if (!cover.value(QStringLiteral("on")).toBool())
        return;
    QSet<QString> keep;
    for (const auto &name : cover.value(QStringLiteral("keep")).toArray())
        keep.insert(name.toString());
    QString words = cover.value(QStringLiteral("text")).toString().trimmed();
    if (words.isEmpty())
        words = text("This computer is being used remotely.", "Máy tính này đang được điều khiển từ xa.");
    const bool hidden = cover.value(QStringLiteral("hidden")).toBool();
    QImage image;
    const QString path = cover.value(QStringLiteral("image")).toString();
    if (!path.isEmpty())
        image.load(path);
    for (QScreen *screen : QGuiApplication::screens()) {
        const QPoint at = screen->geometry().topLeft();
        if (keep.contains(screen->name()) || keep.contains(QStringLiteral("@%1,%2").arg(at.x()).arg(at.y())))
            continue;
        auto *w = new CoverWindow(screen, image, words, hidden);
        if (hidden && !hide_from_capture(w)) {
            // Seen by the viewer, it would hide the screen from them too.
            qWarning("Lunaris: a cover could not be kept out of the screen capture; none on %s", qPrintable(screen->name()));
            w->close();
            continue;
        }
        w->showFullScreen();
        g_covers.append(w);
    }
}

void covers_poll() {
    static std::uint64_t seen = 0;
    const std::uint64_t version = lunaris_helper_cover_version();
    if (version == seen)
        return;
    seen = version;
    char *json = lunaris_helper_cover();
    if (!json) {
        g_cover_shown = QJsonObject();
        covers_down();
        return;
    }
    g_cover_shown = QJsonDocument::fromJson(QByteArray(json)).object();
    lunaris_helper_string_free(json);
    covers_up(g_cover_shown);
}

void show_id_bar(bool on) {
    static IdBar *bar = nullptr;
    if (QGuiApplication::platformName() == QLatin1String("wayland"))
        return;
    QJsonObject person;
    if (on) {
        const QJsonArray people = QJsonDocument::fromJson(manage_people().toUtf8()).array();
        for (const QJsonValue &v : people) {
            if (v.toObject().value(QStringLiteral("id")).toString().startsWith(QLatin1String("id-"))) {
                person = v.toObject();
                break;
            }
        }
    }
    if (person.isEmpty()) {
        if (bar)
            bar->hide();
        return;
    }
    if (!bar)
        bar = new IdBar();
    bar->set_person(person.value(QStringLiteral("id")).toString(), person.value(QStringLiteral("name")).toString(),
                    static_cast<qint64>(person.value(QStringLiteral("since")).toDouble()),
                    person.value(QStringLiteral("viewer_id")).toString(), person.value(QStringLiteral("first_time")).toBool());
    if (!bar->isVisible())
        bar->show();
    bar->raise();
}

// On Wayland there is no bar to ask about someone's first visit (IdBar):
// the notification says it; empty otherwise.
QString first_visit_words() {
    if (QGuiApplication::platformName() != QLatin1String("wayland"))
        return {};
    for (const QJsonValue &v : QJsonDocument::fromJson(manage_people().toUtf8()).array()) {
        if (v.toObject().value(QStringLiteral("first_time")).toBool())
            return text(", for the first time. Do you know them? A bank or the police never asks to control your computer.",
                        ", lần đầu tiên. Bạn có quen họ không? Ngân hàng, công an không bao giờ yêu cầu điều khiển máy của bạn.");
    }
    return {};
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

// ---- "Join a server": the join code of the server's web page ----
// The agent's own command does the work (`lunaris-agent --join`): the code
// holds the server's addresses, its certificate and an install token.

// lunaris-agent beside this program (macOS: in the Lunaris.app around it,
// main.rs agent_of), else the one on PATH.
QString agent_program() {
#ifdef Q_OS_WIN
    const QString name = QStringLiteral("lunaris-agent.exe");
#else
    const QString name = QStringLiteral("lunaris-agent");
#endif
#ifdef Q_OS_MACOS
    const QString around = QDir::cleanPath(QCoreApplication::applicationDirPath() + QStringLiteral("/../../../../MacOS/") + name);
    if (QFileInfo::exists(around))
        return around;
#endif
    const QString beside = QDir(QCoreApplication::applicationDirPath()).filePath(name);
    return QFileInfo::exists(beside) ? beside : name;
}

// The agent's commands run in the home folder, where the agent's service
// runs: the agent takes an `agent_config.json` in its working folder over
// the per-user one, so a helper started from some other folder (a checkout
// with a test config) changed that file and not the running agent's.
void agent_folder(QProcess &agent) {
    agent.setWorkingDirectory(QDir::homePath());
}

// What run_agent answers when the account has two-step sign-in and its code
// was not given (the agent's exit status 3): the window asks for the code.
const QString kCodeNeeded = QStringLiteral("\x01code");

// Runs the agent's own command (`lunaris-agent <args>`), `input` on its
// standard input; an empty answer means done, anything else is why not.
// On Windows the agent is the service (SYSTEM): its config is changed as
// administrator (one UAC question), `input` goes through a file only this
// person can read (`@file` in place of `-` in the arguments), and
// `restart` starts the service again. Elsewhere `restart` asks the running
// agent to start again.
// `out`, when given, gets what the agent printed (its standard output).
QString run_agent(QStringList args, const QString &input, bool restart, int wait_ms = 60000, QString *out = nullptr) {
#ifdef Q_OS_WIN
    // A folder of this person's own for what goes to and comes from the
    // elevated agent: its standard input (`@file`), what it prints, and why
    // it failed. Files made by the agent's own command line, not held open
    // here (an open QTemporaryFile kept the elevated agent from writing
    // into it: the owner link failed, 2026-12-11).
    QTemporaryDir folder(QDir(QDir::tempPath()).filePath(QStringLiteral("lunaris-XXXXXX")));
    if (!folder.isValid())
        return text("The agent could not be told", "Không chuyển được yêu cầu cho agent");
    const QString in_path = folder.filePath(QStringLiteral("in.txt"));
    const QString out_path = folder.filePath(QStringLiteral("out.txt"));
    const QString err_path = folder.filePath(QStringLiteral("err.txt"));
    if (!input.isEmpty()) {
        QFile file(in_path);
        if (!file.open(QIODevice::WriteOnly))
            return text("The agent could not be told", "Không chuyển được yêu cầu cho agent");
        file.write(input.toUtf8());
        file.close();
        args.replaceInStrings(QRegularExpression(QStringLiteral("^-$")), QLatin1Char('@') + QDir::toNativeSeparators(in_path));
    }
    QString command = QStringLiteral("\"%1\" --system").arg(QDir::toNativeSeparators(agent_program()));
    for (const QString &arg : args)
        command += QStringLiteral(" \"%1\"").arg(arg);
    command += QStringLiteral(" > \"%1\" 2> \"%2\"").arg(QDir::toNativeSeparators(out_path), QDir::toNativeSeparators(err_path));
    if (restart)
        command += QStringLiteral(" && (net stop LunarisAgentService & net start LunarisAgentService)");
    const std::wstring wide = QStringLiteral("/c \"%1\"").arg(command).toStdWString();
    SHELLEXECUTEINFOW run = {};
    run.cbSize = sizeof(run);
    run.fMask = SEE_MASK_NOCLOSEPROCESS;
    run.lpVerb = L"runas";
    run.lpFile = L"cmd.exe";
    run.lpParameters = wide.c_str();
    run.nShow = SW_HIDE;
    if (!ShellExecuteExW(&run) || !run.hProcess)
        return text("This needs an administrator: the question was not accepted",
                    "Việc này cần quyền quản trị: yêu cầu đã không được chấp nhận");
    WaitForSingleObject(run.hProcess, wait_ms < 120000 ? 120000 : wait_ms);
    DWORD exit_code = 1;
    GetExitCodeProcess(run.hProcess, &exit_code);
    CloseHandle(run.hProcess);
    if (exit_code == 3)
        return kCodeNeeded;
    if (exit_code != 0) {
        // The last line the agent wrote is why (as on the other systems).
        QFile err(err_path);
        const QStringList lines = err.open(QIODevice::ReadOnly)
            ? QString::fromUtf8(err.readAll()).trimmed().split(QLatin1Char('\n'), Qt::SkipEmptyParts)
            : QStringList();
        if (!lines.isEmpty())
            return lines.last().trimmed().right(300);
        return text("The agent could not do it (wrong details, or the server cannot be reached)",
                    "Agent không làm được việc này (sai thông tin, hoặc không tới được máy chủ)");
    }
    if (out) {
        QFile printed(out_path);
        if (printed.open(QIODevice::ReadOnly))
            *out = QString::fromUtf8(printed.readAll());
    }
    return QString();
#else
    QProcess agent;
    agent_folder(agent);
    agent.start(agent_program(), args);
    if (!agent.waitForStarted(5000))
        return text("lunaris-agent could not be started", "Không chạy được lunaris-agent");
    if (!input.isEmpty())
        agent.write(input.toUtf8() + '\n');
    agent.closeWriteChannel();
    if (!agent.waitForFinished(wait_ms)) {
        agent.kill();
        return text("lunaris-agent did not answer", "lunaris-agent không trả lời");
    }
    if (agent.exitStatus() == QProcess::NormalExit && agent.exitCode() == 3)
        return kCodeNeeded;
    if (agent.exitStatus() != QProcess::NormalExit || agent.exitCode() != 0) {
        // The last line is why (warnings of libraries may come before it).
        const QStringList lines = QString::fromUtf8(agent.readAllStandardError()).trimmed().split(QLatin1Char('\n'), Qt::SkipEmptyParts);
        return lines.isEmpty() ? text("The agent could not do it", "Agent không làm được việc này") : lines.last().right(300);
    }
    if (out)
        *out = QString::fromUtf8(agent.readAllStandardOutput());
    if (restart)
        lunaris_helper_restart();
    return QString();
#endif
}

// `lunaris-agent status --json`: {running, connected, joined, server,
// autostart, ...}; values that cannot be told are null. On Windows the
// service's config is not this person's to read: what the connected agent
// says of itself fills in.
QJsonObject agent_status() {
    QProcess agent;
    agent_folder(agent);
    QStringList args{QStringLiteral("status"), QStringLiteral("--json")};
#ifdef Q_OS_WIN
    args.prepend(QStringLiteral("--system"));
#endif
    agent.start(agent_program(), args);
    QJsonObject status;
    if (agent.waitForStarted(3000) && agent.waitForFinished(8000))
        status = QJsonDocument::fromJson(agent.readAllStandardOutput().trimmed()).object();
    const bool connected = lunaris_helper_connected();
    if (connected)
        status.insert(QStringLiteral("running"), true);
    if (status.value(QStringLiteral("joined")).isNull() && connected && lunaris_helper_joined() >= 0)
        status.insert(QStringLiteral("joined"), lunaris_helper_joined() == 1);
    if (status.value(QStringLiteral("server")).toString().isEmpty() && !web_url().isEmpty()
        && status.value(QStringLiteral("joined")).toBool())
        status.insert(QStringLiteral("server"), web_url());
    return status;
}

// The window of the agent (qml/ManageWindow.qml) is shown by Main.qml when
// the tray asks for it: it looks here a few times a second.
std::atomic<bool> g_manage_wanted{false};

void show_manage_window() {
    g_manage_wanted.store(true);
}

#ifdef Q_OS_MACOS
// launchd's job `label` of this user ("gui/<uid>/<label>").
static QString launchd_job(const char *label) {
    return QStringLiteral("gui/%1/%2").arg(getuid()).arg(QLatin1String(label));
}

// Whether launchd has the job (the LaunchAgent is loaded).
static bool launchd_has(const char *label) {
    QProcess print;
    print.start(QStringLiteral("/bin/launchctl"), {QStringLiteral("print"), launchd_job(label)});
    return print.waitForFinished(5000) && print.exitStatus() == QProcess::NormalExit && print.exitCode() == 0;
}
#endif

// This computer's agent is managed in the Lunaris app; the window of this
// program (ManageWindow.qml) is for a computer without the app.
static void open_manage() {
    if (!lunaris_helper_app_manage())
        show_manage_window();
}

void create_tray() {
    if (g_tray || !g_app)
        return;
    // One tray icon per person: the lock is held while this helper runs
    // (a lock left by one that died is taken over).
#ifdef Q_OS_LINUX
    const QString lock_dir = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
#else
    const QString lock_dir = QDir::tempPath();
#endif
    g_lock = new QLockFile(QDir(lock_dir).filePath(QStringLiteral("lunaris-approval-helper.lock")));
    g_lock->setStaleLockTime(0);
    g_primary = g_lock->tryLock(0);
    if (!g_primary && !lunaris_helper_join_wanted())
        std::exit(0);
    // A QMenu and QSystemTrayIcon of Qt Widgets: the Qt.labs.platform menu
    // showed nothing on right-click (Windows, and Linux trays).
    auto *menu = new QMenu();
    // Who is connected now, and what can be done about it: shown while
    // someone is.
    QAction *watching = menu->addAction(QString());
    watching->setEnabled(false);
    QAction *chat = menu->addAction(text("Chat and send files…", "Trò chuyện và gửi file…"));
    QAction *hang_up = menu->addAction(text("Disconnect", "Ngắt kết nối"));
    QAction *people_end = menu->addSeparator();
    // Said only when it is so: nobody can connect to this computer.
    QAction *status = menu->addAction(text("Sharing is not running", "Chia sẻ máy này đang không chạy"));
    status->setEnabled(false);
    // The Lunaris app (installed with this helper): the computers of a
    // server and those with an ID.
    const bool app = lunaris_helper_app_available();
    QAction *computers = menu->addAction(text("Open Lunaris", "Mở Lunaris"));
    computers->setVisible(app);
    if (app)
        menu->setDefaultAction(computers);
    // Its page of this computer: who may connect, its server, its start.
    QAction *join = menu->addAction(text("This computer…", "Máy này…"));
    // What the person tells someone who is to help them.
    QAction *copy_id = menu->addAction(QString());
    copy_id->setVisible(false);
    QAction *open = menu->addAction(text("Open the server's web page", "Mở trang web của máy chủ"));
    // (With the app it is on the page of this computer.)
    QAction *restart = menu->addAction(text("Restart sharing", "Khởi động lại chia sẻ"));
    restart->setVisible(!app);
#ifdef Q_OS_MACOS
    // "Close this icon" closes only that: the agent is kept running by launchd and
    // the Mac stayed shared, with nothing on the menu bar to say so (and
    // Finder could not replace the app to update it, 2026-12-22). This stops
    // it until Lunaris is opened again or the next login.
    QAction *stop = menu->addAction(text("Stop sharing this Mac", "Dừng chia sẻ máy này"));
    QObject::connect(stop, &QAction::triggered, [] {
        QMessageBox ask(QMessageBox::Question, QStringLiteral("Lunaris"),
                        text("Stop sharing this Mac? Anyone connected is disconnected, and nobody can connect until you open Lunaris again or log in again.",
                             "Dừng chia sẻ máy này? Người đang kết nối sẽ bị ngắt, và không ai kết nối được cho tới khi bạn mở lại Lunaris hoặc đăng nhập lại."),
                        QMessageBox::Yes | QMessageBox::Cancel);
        ask.setDefaultButton(QMessageBox::Cancel);
        if (ask.exec() != QMessageBox::Yes)
            return;
        QProcess bootout;
        bootout.start(QStringLiteral("/bin/launchctl"), {QStringLiteral("bootout"), launchd_job("com.lunaris.agent")});
        bootout.waitForFinished(15000);
        if (launchd_has("com.lunaris.agent")) {
            QMessageBox::warning(nullptr, QStringLiteral("Lunaris"),
                                 text("The agent could not be stopped: %1", "Không dừng được agent: %1")
                                     .arg(QString::fromUtf8(bootout.readAllStandardError()).trimmed()));
            return;
        }
        QApplication::quit();
    });
#endif
    menu->addSeparator();
    // This icon only: the agent runs on and this computer stays shared.
    QAction *quit = menu->addAction(text("Close this icon", "Đóng biểu tượng này"));

    QObject::connect(open, &QAction::triggered, [] {
        const QString url = web_url();
        if (!url.isEmpty())
            QDesktopServices::openUrl(QUrl(url));
    });
    QObject::connect(chat, &QAction::triggered, [] { show_chat_window(true); });
    auto open_app = [] {
        if (!lunaris_helper_app_open())
            tray_show_message(QStringLiteral("Lunaris"),
                              text("The Lunaris app could not be started", "Không mở được ứng dụng Lunaris"), 6000);
    };
    QObject::connect(computers, &QAction::triggered, open_app);
    QObject::connect(hang_up, &QAction::triggered, [] { lunaris_helper_disconnect_all(); });
    QObject::connect(copy_id, &QAction::triggered, [copy_id] {
        QGuiApplication::clipboard()->setText(copy_id->data().toString());
    });
    QObject::connect(join, &QAction::triggered, [] { open_manage(); });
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
    g_tray->setToolTip(QStringLiteral("Lunaris"));
    g_tray->setContextMenu(menu);
#ifndef Q_OS_MACOS
    // A click opens the app, as other programs' icons do; the right button
    // (and the macOS menu bar) shows the menu by itself.
    QObject::connect(g_tray, &QSystemTrayIcon::activated, [menu, app, open_app](QSystemTrayIcon::ActivationReason reason) {
        if (reason != QSystemTrayIcon::Trigger)
            return;
        if (app)
            open_app();
        // Not on Wayland: a popup there needs a parent window that had input
        // ("Failed to create grabbing popup"), and the tray has none.
        else if (QGuiApplication::platformName() != QLatin1String("wayland"))
            menu->popup(QCursor::pos());
        else
            open_manage();
    });
#endif

    // Always shown, with or without an agent that runs (one started by
    // systemd shows nothing itself: this icon is how the person sees it);
    // what the menu offers follows the agent.
    auto refresh = [open, restart, chat, hang_up, people_end, watching, status, copy_id] {
        const bool connected = lunaris_helper_connected();
        status->setVisible(!connected);
        open->setVisible(connected && !web_url().isEmpty());
        restart->setEnabled(connected);
        // The ID, in groups of three. The agent is asked now and then: it
        // may be turned on or off elsewhere.
        static int ticks = 0;
        if (connected && ticks++ % 15 == 0)
            lunaris_helper_id_ask(false);
        QString id;
        if (char *raw = connected ? lunaris_helper_id_here() : nullptr) {
            id = QString::fromLatin1(raw);
            lunaris_helper_string_free(raw);
        }
        for (int at = id.size() - 3; at > 0; at -= 3)
            id.insert(at, QLatin1Char(' '));
        copy_id->setVisible(!id.isEmpty());
        copy_id->setData(id);
        copy_id->setText(text("Copy ID %1", "Sao chép ID %1").arg(id));
        // Who is connected to this computer: the green dot, the tooltip and
        // the menu's first line while someone is; a notification when
        // someone comes and when the last one leaves.
        bool watched = false;
        const QStringList names = viewers_now(&watched);
        watched = watched && connected;
        watching->setVisible(watched);
        hang_up->setVisible(watched);
        chat->setVisible(watched && lunaris_helper_chat_available());
        people_end->setVisible(watched);
        update_tray_icon(watched);
        show_id_bar(watched && lunaris_helper_id_session());
        if (g_tray->isVisible() != g_primary)
            g_tray->setVisible(g_primary);
        if (!watched)
            g_tray->setToolTip(connected ? QStringLiteral("Lunaris")
                                         : text("Lunaris: sharing is not running", "Lunaris: chia sẻ đang không chạy"));
        static QStringList last;
        static bool was_watched = false;
        if (watched != was_watched || names != last) {
            const QString who = watched ? viewers_text(names) : QString();
            watching->setText(text("Connected now: %1", "Đang kết nối: %1").arg(who));
            g_tray->setToolTip(watched ? text("Lunaris: %1 connected to this computer", "Lunaris: %1 đang kết nối vào máy này").arg(who)
                                       : QStringLiteral("Lunaris"));
            if (watched && names.size() > last.size()) {
                // The one who came is the last of the list.
                const QString came = viewers_text({names.last()});
                tray_show_message(text("Someone is connected to this computer", "Có người đang kết nối vào máy này"),
                                  names.size() > 1
                                      ? text("%1 connected. Connected now: %2", "%1 vừa kết nối. Đang kết nối: %2").arg(came, who)
                                      : text("%1 can see this screen now", "%1 đang xem màn hình này").arg(came) + first_visit_words(),
                                  6000);
            } else if (!watched && was_watched && connected) {
                tray_show_message(QStringLiteral("Lunaris"),
                                  text("Nobody is connected to this computer any more", "Không còn ai kết nối vào máy này"), 4000);
            }
            last = watched ? names : QStringList();
            was_watched = watched;
        }
    };
    // By itself: the join window when the helper was started for it (--join,
    // without the app), and the app once for an agent that has joined no
    // server yet.
    if (lunaris_helper_join_wanted())
        show_manage_window();
    auto *join_timer = new QTimer(g_tray);
    QObject::connect(join_timer, &QTimer::timeout, [join_timer] {
        if (!lunaris_helper_connected() || lunaris_helper_joined() < 0)
            return;
        join_timer->stop();
        QSettings settings(QStringLiteral("Lunaris"), QStringLiteral("ApprovalHelper"));
        if (lunaris_helper_joined() == 0 && !settings.value(QStringLiteral("joinOffered")).toBool()) {
            settings.setValue(QStringLiteral("joinOffered"), true);
            // The app asks what it is wanted for (control, or be helped).
            if (!lunaris_helper_app_open())
                show_manage_window();
        }
    });
    join_timer->start(1500);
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

    // The covers of the screens, as the agent asks; again on the screens
    // there are when one comes or goes.
    auto *cover_timer = new QTimer(g_tray);
    QObject::connect(cover_timer, &QTimer::timeout, [] { covers_poll(); });
    cover_timer->start(250);
    // Once the screens have settled: the virtual screen made the main one
    // moves every screen, and a cover kept off it by its place must follow.
    auto *settle = new QTimer(g_tray);
    settle->setSingleShot(true);
    settle->setInterval(500);
    QObject::connect(settle, &QTimer::timeout, [] {
        if (!g_cover_shown.isEmpty())
            covers_up(g_cover_shown);
    });
    auto again = [settle] { settle->start(); };
    auto follow = [again](QScreen *screen) {
        QObject::connect(screen, &QScreen::geometryChanged, g_tray, again);
    };
    for (QScreen *screen : QGuiApplication::screens())
        follow(screen);
    QObject::connect(g_app, &QGuiApplication::screenAdded, g_tray, [again, follow](QScreen *screen) { follow(screen); again(); });
    QObject::connect(g_app, &QGuiApplication::screenRemoved, g_tray, again);
    QObject::connect(g_app, &QGuiApplication::primaryScreenChanged, g_tray, again);
}

void tray_show_message(const QString &title, const QString &message, int timeout_ms) {
    if (g_tray && g_tray->isVisible() && QSystemTrayIcon::supportsMessages())
        g_tray->showMessage(title, message, QSystemTrayIcon::Information, timeout_ms);
}

int exec_widgets_application() {
    return QApplication::exec();
}

// ---- What qml/ManageWindow.qml asks (through bridge.rs) ----
// Each answer is empty when done, else why not, as a sentence.

bool manage_take_request() {
    return g_manage_wanted.exchange(false);
}

bool manage_primary() {
    return g_primary;
}

QString manage_status() {
    return QString::fromUtf8(QJsonDocument(agent_status()).toJson(QJsonDocument::Compact));
}

QString manage_clipboard() {
    return QGuiApplication::clipboard()->text().trimmed();
}

QString manage_join(const QString &code) {
#ifdef Q_OS_WIN
    return run_agent({QStringLiteral("--join"), QStringLiteral("-")}, code, true);
#else
    // Joining starts the agent with the new server itself.
    return run_agent({QStringLiteral("--join"), QStringLiteral("-")}, code, false);
#endif
}

QString manage_connect(const QString &url, const QString &user, const QString &password, const QString &code) {
    // The password (and the two-step code) on the agent's standard input,
    // never on its command line.
    const QString secrets = code.trimmed().isEmpty() ? password : password + QLatin1Char('\n') + code.trimmed();
    const QStringList args{QStringLiteral("--connect"), url.trimmed(), QStringLiteral("--user"), user.trimmed(),
                           QStringLiteral("--secrets"), QStringLiteral("-")};
#ifdef Q_OS_WIN
    const QString why = run_agent(args, secrets, true);
#else
    const QString why = run_agent(args, secrets, false);
#endif
    return why == kCodeNeeded ? QStringLiteral("code") : why;
}

QString manage_leave() {
    return run_agent({QStringLiteral("leave")}, QString(), true);
}

QString manage_autostart(bool on) {
    return run_agent({QStringLiteral("set"), QStringLiteral("autostart"), on ? QStringLiteral("on") : QStringLiteral("off")}, QString(), false);
}

void manage_restart() {
    lunaris_helper_restart();
}

void manage_open(const QString &url) {
    if (url.startsWith(QLatin1String("http://")) || url.startsWith(QLatin1String("https://")))
        QDesktopServices::openUrl(QUrl(url));
}

void manage_quit() {
    QApplication::quit();
}

// ---- A newer release, and updating to it (`lunaris-agent update`) ----

namespace {
// What `update --check --json` last said (empty: nothing yet), and when.
QString g_update_info;
QElapsedTimer g_update_asked;
bool g_update_asking = false;
// The update being installed: "" (none), "running", "done", or why not.
std::mutex g_update_mutex;
QString g_update_state;
}

// Asks in the background (GitHub, through the agent's own command) when
// nothing was asked yet, `again` is set, or the answer is six hours old.
void manage_update_check(bool again) {
    const bool old = !g_update_asked.isValid() || g_update_asked.elapsed() > 6 * 60 * 60 * 1000;
    if (g_update_asking || (!again && !old))
        return;
    g_update_asking = true;
    g_update_asked.start();
    auto *agent = new QProcess(g_app);
    agent_folder(*agent);
    QObject::connect(agent, &QProcess::finished, [agent](int code, QProcess::ExitStatus status) {
        if (status == QProcess::NormalExit && code == 0) {
            const QByteArray out = agent->readAllStandardOutput().trimmed();
            if (QJsonDocument::fromJson(out).isObject())
                g_update_info = QString::fromUtf8(out);
        }
        g_update_asking = false;
        agent->deleteLater();
    });
    QObject::connect(agent, &QProcess::errorOccurred, [agent](QProcess::ProcessError) {
        g_update_asking = false;
        agent->deleteLater();
    });
    agent->start(agent_program(), {QStringLiteral("update"), QStringLiteral("--check"), QStringLiteral("--json")});
}

QString manage_update_info() {
    manage_update_check(false);
    return g_update_info;
}

// Installs the newer release in the background (a download, then the
// system's installer, which asks for an administrator): its state is read
// with manage_update_state.
void manage_update_start() {
    {
        std::lock_guard<std::mutex> hold(g_update_mutex);
        if (g_update_state == QLatin1String("running"))
            return;
        g_update_state = QStringLiteral("running");
    }
    std::thread([] {
        const QString why = run_agent({QStringLiteral("update")}, QString(), false, 20 * 60 * 1000);
        std::lock_guard<std::mutex> hold(g_update_mutex);
        g_update_state = why.isEmpty() ? QStringLiteral("done") : why;
    }).detach();
}

QString manage_update_state() {
    std::lock_guard<std::mutex> hold(g_update_mutex);
    return g_update_state;
}

void manage_update_seen() {
    std::lock_guard<std::mutex> hold(g_update_mutex);
    if (g_update_state != QLatin1String("running"))
        g_update_state.clear();
}


// After an update: this helper is the old program still. The new one is
// started in its place (the tray icon comes back with it).
void manage_relaunch() {
    if (g_lock && g_primary)
        g_lock->unlock();
#ifdef Q_OS_MACOS
    // Started by launchd at login: launchd starts it again from the new
    // app (and keeps it as its job).
    if (launchd_has("com.lunaris.approval-helper")) {
        QProcess::startDetached(QStringLiteral("/bin/launchctl"),
                                {QStringLiteral("kickstart"), QStringLiteral("-k"), launchd_job("com.lunaris.approval-helper")});
        return;
    }
#endif
    QProcess::startDetached(QCoreApplication::applicationFilePath(), {});
    QApplication::quit();
}

// ---- Who is connected, for the management window ----

// JSON of `pending::people_json` ("" while the agent does not say: no
// agent, or one before 0.9.8).
QString manage_people() {
    char *raw = lunaris_helper_people();
    if (!raw)
        return QString();
    const QString json = QString::fromUtf8(raw);
    lunaris_helper_string_free(raw);
    return json;
}

void manage_disconnect(const QString &id) {
    const QByteArray utf8 = id.toUtf8();
    lunaris_helper_disconnect(utf8.constData());
}

// ---- ID access (remote by ID and password through Lunadesk) ----

// Asks the agent for its ID state (the password only when `password`);
// manage_id_state gives the answer once it came.
void manage_id_ask(bool password) {
    lunaris_helper_id_ask(password);
}

// JSON of approval_channel::IdState ("" while not known: no agent, an
// older one, or not asked yet). A password in it is given out this once.
QString manage_id_state() {
    char *raw = lunaris_helper_id_state();
    if (!raw)
        return QString();
    const QString json = QString::fromUtf8(raw);
    lunaris_helper_string_free(raw);
    return json;
}

// Changes ID access with the agent's own command (`lunaris-agent id …`; on
// Windows as administrator): `action` is on, off, clipboard-on,
// clipboard-off, password-random, password (the chosen one in `value`, on
// standard input or in a file, never on the command line), forget (the
// account in `value`), guests-on, guests-off (anyone with the password, no
// account), block, unblock (the viewer's ID in `value`), or claim (the owner link, opened in the browser).
// Empty when done; otherwise why not.
QString manage_id(const QString &action, const QString &value) {
    const QString id = QStringLiteral("id");
    if (action == QLatin1String("on") || action == QLatin1String("off"))
        return run_agent({id, action}, QString(), false);
    if (action == QLatin1String("clipboard-on") || action == QLatin1String("clipboard-off"))
        return run_agent({id, QStringLiteral("clipboard"), action.mid(10)}, QString(), false);
    if (action == QLatin1String("guests-on") || action == QLatin1String("guests-off"))
        return run_agent({id, QStringLiteral("guests"), action.mid(7)}, QString(), false);
    if (action == QLatin1String("block") || action == QLatin1String("unblock")) {
        static const QRegularExpression viewer(QStringLiteral("^[0-9]{12}$"));
        if (!viewer.match(value).hasMatch())
            return text("Not an ID", "Không phải ID");
        return run_agent({id, action, value}, QString(), false);
    }
    if (action == QLatin1String("password-random"))
        return run_agent({id, QStringLiteral("password"), QStringLiteral("random")}, QString(), false);
    if (action == QLatin1String("password")) {
        if (value.trimmed().isEmpty() || value.contains(QLatin1Char('\n')))
            return text("Enter the new password", "Hãy nhập mật khẩu mới");
        return run_agent({id, QStringLiteral("password"), QStringLiteral("-")}, value, false);
    }
    if (action == QLatin1String("forget")) {
        static const QRegularExpression account(QStringLiteral("^[a-z0-9]{16}$"));
        if (!account.match(value).hasMatch())
            return text("Not an account code", "Không phải mã tài khoản");
        return run_agent({id, QStringLiteral("forget"), value}, QString(), false);
    }
    if (action == QLatin1String("claim")) {
        QString printed;
        const QString why = run_agent({id, QStringLiteral("claim")}, QString(), false, 60000, &printed);
        if (!why.isEmpty())
            return why;
        for (const QString &line : printed.split(QLatin1Char('\n'))) {
            const QString link = line.trimmed();
            if (link.startsWith(QLatin1String("https://")) && link.contains(QLatin1String("/id/claim#"))) {
                QDesktopServices::openUrl(QUrl(link));
                return QString();
            }
        }
        return text("The agent gave no link", "Agent không đưa ra link");
    }
    return text("Unknown request", "Yêu cầu không rõ");
}

// Puts `text` on the clipboard (the ID, or the password when asked to).
void manage_copy(const QString &text) {
    QGuiApplication::clipboard()->setText(text);
}
