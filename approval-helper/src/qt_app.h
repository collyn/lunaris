#ifndef LUNARIS_APPROVAL_QT_APP_H
#define LUNARIS_APPROVAL_QT_APP_H

#include <QString>

// Creates the process-wide QApplication: a QWidgets one, for the tray's
// QSystemTrayIcon and its QMenu.
void create_widgets_application();

// The tray icon and its menu (shown while an agent is connected): the
// agent's web page, restarting the agent, and leaving this helper.
void create_tray();

// A notification from the tray icon, where the system shows them.
void tray_show_message(const QString &title, const QString &text, int timeout_ms);

// Runs the Qt event loop of the application created above.
int exec_widgets_application();

// The agent's window (qml/ManageWindow.qml), through bridge.rs. The
// answers that are sentences are empty when the thing was done.
bool manage_take_request();
bool manage_primary();
QString manage_status();
QString manage_clipboard();
QString manage_join(const QString &code);
QString manage_connect(const QString &url, const QString &user, const QString &password, const QString &code);
QString manage_leave();
QString manage_autostart(bool on);
void manage_restart();
void manage_open(const QString &url);
void manage_quit();
// A newer release (JSON of `lunaris-agent update --check --json`, empty
// until known), installing it, and this helper started again afterwards.
void manage_update_check(bool again);
QString manage_update_info();
void manage_update_start();
QString manage_update_state();
void manage_update_seen();
void manage_relaunch();
// Who is connected (JSON, "" while not known) and disconnecting one.
QString manage_people();
void manage_disconnect(const QString &id);
// ID access: its state (JSON, "" while not known), changing it, copying.
void manage_id_ask(bool password);
QString manage_id_state();
QString manage_id(const QString &action, const QString &value);
void manage_copy(const QString &text);

#endif
