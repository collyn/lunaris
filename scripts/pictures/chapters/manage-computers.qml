import QtQuick
import "../kit"

// Looking after computers from the app: the menu, the settings, a restart.
Item {
    width: 200
    height: 100
    Shots {
        id: shots
        chapter: "manage-computers"
        readonly property var settings: ({
            remote_changes: true, direct_enabled: true, direct_port: 8091, has_password: true, approve_mode: "password-click", server_sessions: "trusted",
            allow_clipboard: true, allow_file_transfer: true, file_access: "home", rustdesk_enabled: false, rustdesk_port: 21128, rustdesk_file_transfer: false,
            wayland_capture: "auto", input_ready: true, version: "0.13.2", os: "windows", cover_text: "", id_ask_new: true })
        // The menu of the computer at `at` in the list.
        function menu(id) {
            home.put({ hosts: home.st.hosts.map(function (h) { return Object.assign({}, h, { canRestart: true, canUpdate: true, canGameMouse: h.os === "windows" }); }) });
            wait(200);
            mouseClick(part("more-" + id));
            tryVerify(function () { return part("hostMenuStream").visible; });
            wait(250);
        }
        function test_menu() {
            size(1280, 620);
            menu("a");
            mark([part("more-a"), part("hostMenuSettings"), part("hostMenuCare-update"), part("hostMenuCare-restart"), part("hostMenuCare-remove")]);
            // Beside the menu: it lies over the marks.
            marks.forEach(function (m, i) { if (i > 0) { m.x -= 14; m.y += 12; } });
            shot("menu");
        }
        function test_settings() {
            size(760, 660);
            menu("a");
            mouseClick(part("hostMenuSettings"));
            tryVerify(function () { return part("hostSettings").opened; });
            home.putComputer({ busy: false, values: settings });
            wait(200);
            shot("settings");
        }
        function test_restart() {
            size(760, 560);
            menu("a");
            mouseClick(part("hostMenuCare-restart"));
            tryVerify(function () { return part("hostCare").opened; });
            shot("restart");
        }
    }
}
