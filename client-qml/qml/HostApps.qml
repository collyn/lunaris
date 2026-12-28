import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// The applications of a computer, each opened in a window of its own, and
// the windows open there now (web/src/components/HostAppsDialog.tsx).
// Administrators add one of that computer's programs, or change and remove
// those listed (HostAppsPanel.tsx). host_apps.rs asks the computer.
DialogFrame {
    id: dialog
    objectName: "hostApps"
    property var home: null
    property bool admin: false
    property string of: ""
    property string name: ""
    /// Another one each time `home.appsState()` says something else.
    property string mark: ""
    property var st: ({})
    /// "" the applications, "add" the programs to add, "manage" the list to
    /// change, "edit" one of them.
    property string part: ""
    /// The application being changed (its place in the list, -1 a new one).
    property int editing: -1
    property int savedAt: 0
    readonly property bool busy: st.busy === true
    readonly property string error: String(st.error || "")
    readonly property var setup: st.setup || null
    readonly property var apps: st.apps || []
    readonly property var windows: st.windows || []
    readonly property int most: 100

    width: Math.min(620, (parent ? parent.width : 620) - 24)
    height: Math.min(560, (parent ? parent.height : 560) - 24)
    closePolicy: part === "edit" ? Popup.NoAutoClose : (Popup.CloseOnEscape | Popup.CloseOnPressOutside)

    onMarkChanged: read()
    onClosed: { search.text = ""; of = ""; home.appsOpen(""); }
    function read() {
        try { st = JSON.parse(home ? home.appsState() : "{}") || {}; } catch (e) { st = {}; }
        // The computer took the change.
        if (Number(st.saved || 0) > savedAt) { savedAt = Number(st.saved); show(part === "edit" && back === "manage" ? "manage" : ""); }
    }
    function ask(id, called) {
        name = called; of = id; savedAt = 0; part = "";
        home.appsOpen(id);
        read();
        open();
    }
    function start(what) { if (home.openApp(of, String(what))) close(); }
    property string back: ""
    function show(next) {
        part = next;
        search.text = "";
        if ((next === "add" || next === "manage") && !setup) home.appsSetup("");
        if (next === "add") search.input.forceActiveFocus();
    }
    function edit(index) {
        var app = index >= 0 ? setup.apps[index] : { name: "", path: "", args: [], working_dir: "", process_names: [] };
        back = part;
        editing = index;
        nameField.text = app.name; pathField.text = app.path; argsField.text = joinArgs(app.args || []);
        folderField.text = app.working_dir || ""; othersField.text = (app.process_names || []).join(", ");
        part = "edit";
        nameField.input.forceActiveFocus();
    }
    function save(list) { home.appsSetup(JSON.stringify(list)); }
    function add(s) {
        save(setup.apps.concat([{ id: 0, name: String(s.name).trim().slice(0, 80), path: s.path, args: s.args || [], working_dir: s.working_dir || null, process_names: s.process_names || [] }]));
    }
    function keepEdit() {
        if (problem !== "" || busy) return;
        var list = setup ? setup.apps.slice() : [];
        var app = { id: editing >= 0 ? list[editing].id : 0, name: nameField.text.trim(), path: pathField.text.trim(), args: splitArgs(argsField.text),
            working_dir: folderField.text.trim() || null, process_names: othersField.text.split(",").map(function (s) { return s.trim(); }).filter(Boolean) };
        if (editing >= 0) list[editing] = app; else list.push(app);
        save(list);
    }
    function remove(index) { save(setup.apps.filter(function (a, i) { return i !== index; })); }
    readonly property string problem: nameField.text.trim() === "" ? "Give it a name" : pathField.text.trim() === "" ? "Give the program to start" : ""

    // web/src/hostApps.ts has the same three.
    function splitArgs(text) {
        var args = [], now = "", quoted = false, started = false;
        for (var i = 0; i < text.length; i++) {
            var ch = text.charAt(i);
            if (ch === '"') { quoted = !quoted; started = true; }
            else if (/\s/.test(ch) && !quoted) { if (started) args.push(now); now = ""; started = false; }
            else { now += ch; started = true; }
        }
        if (started) args.push(now);
        return args;
    }
    function joinArgs(args) { return args.map(function (a) { return a === "" || /\s/.test(a) ? '"' + a + '"' : a; }).join(" "); }
    function toAdd(query, running) {
        if (!setup) return [];
        var q = query.trim().toLowerCase();
        return setup.suggestions.filter(function (s) {
            var listed = setup.apps.some(function (a) { return a.path.toLowerCase() === s.path.toLowerCase() && joinArgs(a.args || []) === joinArgs(s.args || []); });
            return !listed && (s.running === true) === running && (q === "" || s.name.toLowerCase().indexOf(q) >= 0 || s.path.toLowerCase().indexOf(q) >= 0);
        });
    }

    component Heading: Text { Layout.fillWidth: true; Layout.topMargin: 8; color: Theme.textMuted; font.pixelSize: 13; font.weight: Font.DemiBold }
    component Words: Text { Layout.fillWidth: true; color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
    component Tiles: Flow { Layout.fillWidth: true; spacing: 6 }
    component Field: ColumnLayout {
        id: labelled
        property string label: ""
        property alias text: box.text
        property alias input: box.input
        property alias placeholder: box.placeholder
        property string name: ""
        Layout.fillWidth: true
        spacing: 4
        Text { text: labelled.label; color: Theme.text; font.pixelSize: 13 }
        InputField { id: box; objectName: labelled.name; input.maximumLength: 1024; onAccepted: dialog.keepEdit() }
    }

    contentItem: ColumnLayout {
        spacing: 12
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            IconButton { objectName: "appsBack"; visible: dialog.part !== ""; iconName: "arrowRight"; rotation: 180; tip: I18n.t("Back"); enabled: !dialog.busy; onClicked: dialog.show(dialog.part === "edit" ? dialog.back : "") }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Text { objectName: "appsTitle"; Layout.fillWidth: true; text: dialog.part === "add" || (dialog.part === "edit" && dialog.editing < 0) ? I18n.t("Add an application") : dialog.part === "edit" ? I18n.t("Change the application") : dialog.part === "manage" ? I18n.t("Manage applications") : I18n.t("Applications"); color: Theme.textStrong; font.pixelSize: 17; font.weight: Font.DemiBold; elide: Text.ElideRight }
                Text { Layout.fillWidth: true; text: dialog.name; textFormat: Text.PlainText; color: Theme.textMuted; font.pixelSize: 13; elide: Text.ElideRight }
            }
            IconButton { objectName: "appsClose"; iconName: "close"; tip: I18n.t("Close"); onClicked: dialog.close() }
        }
        RowLayout {
            visible: dialog.error !== ""
            Layout.fillWidth: true
            spacing: 10
            Text { objectName: "appsError"; Layout.fillWidth: true; text: dialog.error === "" ? "" : I18n.tError(dialog.error); textFormat: Text.PlainText; color: Theme.danger; font.pixelSize: 13; wrapMode: Text.WordWrap }
            SecondaryButton { objectName: "appsRetry"; visible: dialog.part === "" || !dialog.setup; text: I18n.t("Try again"); onClicked: if (dialog.part === "") dialog.home.appsLoad(); else dialog.home.appsSetup("") }
        }
        InputField { id: search; objectName: "appsSearch"; visible: dialog.part === "add" && dialog.setup !== null; Layout.fillWidth: true; placeholder: I18n.t("Find a program…"); input.Accessible.name: I18n.t("Find a program…") }
        Flickable {
            id: pane
            objectName: "appsPane"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentHeight: inside.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            ColumnLayout {
                id: inside
                width: pane.width - 10
                spacing: 10

                // ---- the applications ----
                Words { objectName: "appsWaiting"; visible: dialog.busy && ((dialog.part === "" && dialog.st.loaded !== true) || ((dialog.part === "add" || dialog.part === "manage") && !dialog.setup)); text: dialog.part === "add" ? I18n.t("Looking for the programs on that computer…") : I18n.t("Asking the computer…") }
                Words { objectName: "appsUnsupported"; visible: dialog.part === "" && dialog.st.loaded === true && dialog.st.supported !== true; text: I18n.t("Applications open on their own from Windows, macOS and Linux computers (KDE Plasma, GNOME with the Lunaris extension, or an X11 desktop).") }
                Words { visible: dialog.part === "" && dialog.st.loaded === true && dialog.apps.length === 0; text: dialog.admin ? I18n.t("No applications yet. Add the programs people may open on their own.") : I18n.t("No applications yet.") }
                Tiles {
                    visible: dialog.part === "" && dialog.st.loaded === true
                    Repeater {
                        model: dialog.part === "" ? dialog.apps : []
                        AppTile { required property var modelData; objectName: "app-" + modelData.id; name: modelData.name; icon64: modelData.icon || ""; tip: I18n.t("Open %1 in its own window").arg(modelData.name); onClicked: dialog.start(modelData.id) }
                    }
                    AppTile { objectName: "appsAdd"; visible: dialog.admin && dialog.st.supported === true && dialog.apps.length < dialog.most; name: I18n.t("Add"); iconName: "plus"; onClicked: dialog.show("add") }
                }
                Words { visible: dialog.part === "" && dialog.apps.length > 0; text: I18n.t("Each one opens on its own: its windows and dialogs become windows of this computer.") }
                RowLayout {
                    visible: dialog.part === "" && dialog.st.supported === true && dialog.windows.length > 0
                    Layout.fillWidth: true
                    Heading { text: I18n.t("Open there now") }
                    IconButton { objectName: "appsRefresh"; iconName: "refresh"; iconSize: 15; tip: I18n.t("Refresh"); enabled: !dialog.busy; onClicked: dialog.home.appsLoad() }
                }
                Tiles {
                    visible: dialog.part === "" && dialog.st.supported === true && dialog.windows.length > 0
                    Repeater {
                        model: dialog.part === "" ? dialog.windows : []
                        AppTile { required property var modelData; objectName: modelData.id; name: modelData.title; icon64: modelData.icon || ""; tip: I18n.t("Open %1 in its own window").arg(modelData.title); onClicked: dialog.start(modelData.id) }
                    }
                }

                // ---- the programs to add ----
                Repeater {
                    model: dialog.part === "add" && dialog.setup ? [true, false] : []
                    ColumnLayout {
                        id: group
                        required property bool modelData
                        readonly property var found: dialog.toAdd(search.text, modelData)
                        visible: found.length > 0
                        Layout.fillWidth: true
                        Heading { text: group.modelData ? I18n.t("Open now") : I18n.t("Installed") }
                        Tiles {
                            Repeater {
                                model: group.found
                                AppTile { required property var modelData; objectName: "add-" + modelData.name; name: modelData.name; icon64: modelData.icon || ""; tip: modelData.path; enabled: !dialog.busy; onClicked: dialog.add(modelData) }
                            }
                        }
                    }
                }
                Words { visible: dialog.part === "add" && dialog.setup !== null && dialog.toAdd(search.text, true).length + dialog.toAdd(search.text, false).length === 0; text: search.text !== "" ? I18n.t("No program matches that.") : I18n.t("No programs to add were found there.") }

                // ---- the list to change ----
                Repeater {
                    model: dialog.part === "manage" && dialog.setup ? dialog.setup.apps : []
                    RowLayout {
                        id: row
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        spacing: 10
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text { Layout.fillWidth: true; text: row.modelData.name; textFormat: Text.PlainText; color: Theme.textStrong; font.pixelSize: 14; elide: Text.ElideRight }
                            Text { Layout.fillWidth: true; text: row.modelData.path + " " + dialog.joinArgs(row.modelData.args || []); textFormat: Text.PlainText; color: Theme.textMuted; font.pixelSize: 12; elide: Text.ElideMiddle }
                        }
                        IconButton { objectName: "appEdit-" + row.modelData.id; iconName: "edit"; iconSize: 16; tip: I18n.t("Change"); enabled: !dialog.busy; onClicked: dialog.edit(row.index) }
                        IconButton { objectName: "appRemove-" + row.modelData.id; iconName: "trash"; iconSize: 16; tip: I18n.t("Remove"); enabled: !dialog.busy; onClicked: dialog.remove(row.index) }
                    }
                }
                Words { visible: dialog.part === "manage" && dialog.setup !== null && dialog.setup.apps.length === 0; text: I18n.t("No applications yet.") }

                // ---- one of them ----
                ColumnLayout {
                    visible: dialog.part === "edit"
                    Layout.fillWidth: true
                    spacing: 12
                    Field { id: nameField; name: "appName"; label: I18n.t("Name"); input.maximumLength: 80 }
                    Field { id: pathField; name: "appPath"; label: I18n.t("Program"); placeholder: "C:\\Program Files\\App\\app.exe" }
                    Field { id: argsField; name: "appArgs"; label: I18n.t("Arguments"); placeholder: I18n.t("Optional") }
                    Field { id: folderField; name: "appFolder"; label: I18n.t("Start in"); placeholder: I18n.t("Optional: the program's folder") }
                    Field { id: othersField; name: "appOthers"; label: I18n.t("Other programs"); placeholder: "game-win64.exe" }
                    Words { text: I18n.t("When it starts another program whose windows are its own (a launcher): their file names, separated by commas.") }
                }
            }
        }
        RowLayout {
            visible: dialog.admin && dialog.st.loaded === true
            Layout.fillWidth: true
            spacing: 10
            SecondaryButton { objectName: "appsManage"; visible: dialog.part === "" && dialog.apps.length > 0; text: I18n.t("Manage applications"); onClicked: dialog.show("manage") }
            SecondaryButton { objectName: "appsByPath"; visible: dialog.part === "add" && dialog.setup !== null; text: I18n.t("Not in the list? Type its path"); enabled: !dialog.busy; onClicked: dialog.edit(-1) }
            Text { visible: dialog.part === "edit" && dialog.problem !== ""; Layout.fillWidth: true; text: dialog.problem === "" ? "" : I18n.t(dialog.problem); color: Theme.textMuted; font.pixelSize: 13; elide: Text.ElideRight }
            Item { Layout.fillWidth: true }
            PrimaryButton { objectName: "appKeep"; visible: dialog.part === "edit"; text: I18n.t("Save"); enabled: dialog.problem === "" && !dialog.busy; onClicked: dialog.keepEdit() }
        }
    }
}
