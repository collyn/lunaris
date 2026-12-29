//! What Main.qml and ApprovalDialog.qml see: the questions waiting, the
//! answer, and whether an agent lets this helper answer now.

use std::pin::Pin;
use std::sync::atomic::Ordering;

use cxx_qt_lib::QString;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        include!("qt_app.h");
        type QString = cxx_qt_lib::QString;

        #[rust_name = "create_widgets_application"]
        unsafe fn create_widgets_application();
        #[rust_name = "create_tray"]
        unsafe fn create_tray();
        #[rust_name = "tray_show_message"]
        fn tray_show_message(title: &QString, text: &QString, timeout_ms: i32);
        #[rust_name = "exec_widgets_application"]
        unsafe fn exec_widgets_application() -> i32;
        // The agent's window (qt_app.cpp "What qml/ManageWindow.qml asks").
        fn manage_take_request() -> bool;
        fn manage_primary() -> bool;
        fn manage_status() -> QString;
        fn manage_clipboard() -> QString;
        fn manage_join(code: &QString) -> QString;
        fn manage_connect(url: &QString, user: &QString, password: &QString, code: &QString) -> QString;
        fn manage_leave() -> QString;
        fn manage_autostart(on: bool) -> QString;
        fn manage_restart();
        fn manage_open(url: &QString);
        fn manage_quit();
        fn manage_update_check(again: bool);
        fn manage_update_info() -> QString;
        fn manage_update_start();
        fn manage_update_state() -> QString;
        fn manage_update_seen();
        fn manage_relaunch();
        fn manage_people() -> QString;
        fn manage_disconnect(id: &QString);
        fn manage_id_ask(password: bool);
        fn manage_id_state() -> QString;
        fn manage_id(action: &QString, value: &QString) -> QString;
        fn manage_copy(text: &QString);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type ApprovalBridge = super::ApprovalBridgeRust;

        /// The questions waiting, as JSON (pending.rs).
        #[qinvokable]
        fn approvals(self: &ApprovalBridge) -> QString;

        /// Answers question `id` (pending.rs).
        #[qinvokable]
        fn answer_approval(self: Pin<&mut ApprovalBridge>, id: i32, accept: bool);

        /// Whether an agent lets this helper answer now.
        #[qinvokable]
        fn connected(self: &ApprovalBridge) -> bool;

        /// A notification from the tray icon (qt_app.cpp).
        #[qinvokable]
        fn notify(self: &ApprovalBridge, title: &QString, text: &QString, timeout_ms: i32);

        // The agent's window (ManageWindow.qml). Sentences are empty when
        // the thing was done; `connect_server` answers "code" when the
        // account's two-step code is needed.
        #[qinvokable]
        fn take_manage_request(self: &ApprovalBridge) -> bool;
        #[qinvokable]
        fn primary(self: &ApprovalBridge) -> bool;
        #[qinvokable]
        fn agent_status(self: &ApprovalBridge) -> QString;
        #[qinvokable]
        fn clipboard(self: &ApprovalBridge) -> QString;
        #[qinvokable]
        fn join(self: &ApprovalBridge, code: &QString) -> QString;
        #[qinvokable]
        fn connect_server(self: &ApprovalBridge, url: &QString, user: &QString, password: &QString, code: &QString) -> QString;
        #[qinvokable]
        fn leave(self: &ApprovalBridge) -> QString;
        #[qinvokable]
        fn set_autostart(self: &ApprovalBridge, on: bool) -> QString;
        #[qinvokable]
        fn restart_agent(self: &ApprovalBridge);
        #[qinvokable]
        fn open_url(self: &ApprovalBridge, url: &QString);
        #[qinvokable]
        fn quit(self: &ApprovalBridge);

        // A newer release of the agent: what is known of it (JSON, empty
        // until asked), asking again, installing it ("running", "done" or
        // why not), and this helper started again once it is installed.
        #[qinvokable]
        fn update_info(self: &ApprovalBridge) -> QString;
        #[qinvokable]
        fn update_check(self: &ApprovalBridge);
        #[qinvokable]
        fn update_start(self: &ApprovalBridge);
        #[qinvokable]
        fn update_state(self: &ApprovalBridge) -> QString;
        #[qinvokable]
        fn update_seen(self: &ApprovalBridge);
        #[qinvokable]
        fn relaunch(self: &ApprovalBridge);

        // Who is connected to this computer now (JSON, empty while the
        // agent does not say), and disconnecting one of them.
        #[qinvokable]
        fn people(self: &ApprovalBridge) -> QString;
        #[qinvokable]
        fn disconnect_viewer(self: &ApprovalBridge, id: &QString);
        // ID access: asking for its state (the password only when asked),
        // the answer (JSON, empty while not known), changing it (empty
        // when done, otherwise why not), and copying the ID or password.
        #[qinvokable]
        fn id_ask(self: &ApprovalBridge, password: bool);
        #[qinvokable]
        fn id_state(self: &ApprovalBridge) -> QString;
        #[qinvokable]
        fn id_change(self: &ApprovalBridge, action: &QString, value: &QString) -> QString;
        #[qinvokable]
        fn copy_text(self: &ApprovalBridge, text: &QString);

        // macOS: the permissions the agent lacks (JSON, permissions.rs) and
        // System Settings opened at one of them (PermissionWindow.qml).
        #[qinvokable]
        fn permission_state(self: &ApprovalBridge) -> QString;
        #[qinvokable]
        fn open_permission_settings(self: &ApprovalBridge, which: &QString);
        // The app's page of this computer, which says the same (false:
        // there is no app, the window is shown).
        #[qinvokable]
        fn permission_in_app(self: &ApprovalBridge) -> bool;
    }
}

#[derive(Default)]
pub struct ApprovalBridgeRust;

impl qobject::ApprovalBridge {
    pub fn approvals(&self) -> QString {
        QString::from(&crate::pending::pending_json())
    }

    pub fn answer_approval(self: Pin<&mut Self>, id: i32, accept: bool) {
        crate::pending::answer(id.max(0) as u64, accept);
    }

    pub fn connected(&self) -> bool {
        crate::helper::CONNECTED.load(Ordering::SeqCst)
    }

    pub fn notify(&self, title: &QString, text: &QString, timeout_ms: i32) {
        qobject::tray_show_message(title, text, timeout_ms);
    }

    pub fn take_manage_request(&self) -> bool {
        qobject::manage_take_request()
    }
    pub fn primary(&self) -> bool {
        qobject::manage_primary()
    }
    pub fn agent_status(&self) -> QString {
        qobject::manage_status()
    }
    pub fn clipboard(&self) -> QString {
        qobject::manage_clipboard()
    }
    pub fn join(&self, code: &QString) -> QString {
        qobject::manage_join(code)
    }
    pub fn connect_server(&self, url: &QString, user: &QString, password: &QString, code: &QString) -> QString {
        qobject::manage_connect(url, user, password, code)
    }
    pub fn leave(&self) -> QString {
        qobject::manage_leave()
    }
    pub fn set_autostart(&self, on: bool) -> QString {
        qobject::manage_autostart(on)
    }
    pub fn restart_agent(&self) {
        qobject::manage_restart()
    }
    pub fn open_url(&self, url: &QString) {
        qobject::manage_open(url)
    }
    pub fn quit(&self) {
        qobject::manage_quit()
    }
    pub fn update_info(&self) -> QString {
        qobject::manage_update_info()
    }
    pub fn update_check(&self) {
        qobject::manage_update_check(true)
    }
    pub fn update_start(&self) {
        qobject::manage_update_start()
    }
    pub fn update_state(&self) -> QString {
        qobject::manage_update_state()
    }
    pub fn update_seen(&self) {
        qobject::manage_update_seen()
    }
    pub fn relaunch(&self) {
        qobject::manage_relaunch()
    }
    pub fn people(&self) -> QString {
        qobject::manage_people()
    }
    pub fn disconnect_viewer(&self, id: &QString) {
        qobject::manage_disconnect(id)
    }
    pub fn id_ask(&self, password: bool) {
        qobject::manage_id_ask(password)
    }
    pub fn id_state(&self) -> QString {
        qobject::manage_id_state()
    }
    pub fn id_change(&self, action: &QString, value: &QString) -> QString {
        qobject::manage_id(action, value)
    }
    pub fn copy_text(&self, text: &QString) {
        qobject::manage_copy(text)
    }
    pub fn permission_state(&self) -> QString {
        QString::from(&crate::permissions::state_json())
    }
    pub fn open_permission_settings(&self, which: &QString) {
        crate::permissions::open_settings(&which.to_string())
    }
    pub fn permission_in_app(&self) -> bool {
        crate::launch::open_this_computer()
    }
}
