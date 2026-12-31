import QtQuick

// Stub of the app's HomeBridge (client-qml/src/home_bridge.rs) for the off
// screen tests: the state is what a test puts in `st`, and every call is
// noted in `calls` as [name, arguments...].
QtObject {
    id: stub
    objectName: "home"
    // The state the real object gives as JSON (see home_bridge.rs).
    property var st: ({
        server: "", signedIn: false, username: "", role: "", busy: false, error: "", notice: "",
        signIn: { step: "idle", code: "", qr: "", link: "", expiresIn: 0, error: "", fingerprint: "" },
        hosts: [], hostsLoading: false, hostsError: "", connecting: "",
        id: { welcome: false, askAgain: "", recent: [],
              here: { agent: "here", busy: false, error: "", enabled: false, online: false, id: "482 913 067 251",
                      password: "k7m4 x9qp 2rdz", chosen: false, guests: true, accounts: 0 } }
    })
    /// What `idConnect` answers ("" = it is being opened).
    property string idAnswer: ""
    /// What `staysOpen()` answers: the app goes back to its home when a
    /// stream ends (false: it was started for that one stream and quits).
    property bool stays: true
    /// What `setActive` was last told: the window shows the home.
    property bool active: false
    property var calls: []
    signal changed()

    function note(call) { var c = calls.slice(); c.push(call); calls = c; }
    /// A test's change of state: merged into `st`, then announced.
    function put(part) { var s = JSON.parse(JSON.stringify(st)); for (var k in part) s[k] = part[k]; st = s; changed(); }

    function state() { return JSON.stringify(st); }
    // The window asks ten times a second: nothing to do here.
    function poll() {}
    function setActive(on) { active = on; }
    function staysOpen() { return stays; }
    function trustCertificate() { note(["trustCertificate"]); }
    function acceptUnencrypted() { note(["acceptUnencrypted"]); }
    function showError(message) { note(["showError", message]); put({ error: message, notice: "" }); }
    function dismiss() { note(["dismiss"]); put({ error: "", notice: "" }); }
    function setServer(address) { note(["setServer", address]); }
    function signInPassword(username, password) { note(["signInPassword", username, password]); }
    function signInMfa(code) { note(["signInMfa", code]); }
    function signInDevice() { note(["signInDevice"]); }
    function cancelSignIn() { note(["cancelSignIn"]); }
    function signOut() { note(["signOut"]); }
    function refreshHosts() { note(["refreshHosts"]); }
    function setFavourite(id, on) { note(["setFavourite", id, on]); }
    function wake(id) { note(["wake", id]); }
    function connectTo(id) { note(["connectTo", id]); return true; }
    function putId(part) { var i = JSON.parse(JSON.stringify(st.id)); for (var k in part) i[k] = part[k]; put({ id: i }); }
    function putHere(part) { var h = JSON.parse(JSON.stringify(st.id.here)); for (var k in part) h[k] = part[k]; putId({ here: h }); }
    function idConnect(id, password, remember) { note(["idConnect", id, password, remember]); return idAnswer; }
    function idAskedAgain() { note(["idAskedAgain"]); var i = JSON.parse(JSON.stringify(st.id)); i.askAgain = ""; var s = JSON.parse(JSON.stringify(st)); s.id = i; st = s; }
    function idRename(id, name) { note(["idRename", id, name]); }
    function idForget(id) { note(["idForget", id]); }
    function idWelcomed(help) { note(["idWelcomed", help]); }
    function idShare(on) { note(["idShare", on]); }
    function idLetAnyone() { note(["idLetAnyone"]); }
    function idNewPassword() { note(["idNewPassword"]); }
    function openFiles(id) { note(["openFiles", id]); return true; }
    // A computer's picture and its own settings (HostStream.qml, HostSettings.qml).
    property var streams: ({})
    function streamOf(id) { return JSON.stringify(streams[id] || { width: 1920, height: 1080, fps: 0, bitrate: 0, codec: "h264", own: false }); }
    function streamOpen(id, online) { note(["streamOpen", id, online]); put({ lists: { id: id, asking: online, displays: [], encoders: [], gpu: "", os: "" } }); }
    function putLists(part) { var l = JSON.parse(JSON.stringify(st.lists || {})); for (var k in part) l[k] = part[k]; put({ lists: l }); }
    property var seenOf: ({})
    function looks() { return JSON.stringify(seenOf); }
    function screenRefreshRate() { return 75; }
    property string systemKeys: "grab"
    function systemKeysSupport() { return systemKeys; }
    function gamepadsJson() { return JSON.stringify({ pads: [] }); }
    function vibrateGamepad(slot) { note(["vibrateGamepad", slot]); }
    function setStream(id, values) { note(["setStream", id, values]); }
    function putComputer(part) { var c = JSON.parse(JSON.stringify(st.computer || {})); for (var k in part) c[k] = part[k]; put({ computer: c }); }
    function hostOpen(id) { note(["hostOpen", id]); put({ computer: { id: id, busy: true, loadError: "", error: "", notice: "", values: null, password: null } }); }
    property var appsNow: ({ id: "", busy: false, error: "", loaded: false, supported: false, apps: [], windows: [], setup: null, saved: 0 })
    property int appsVersion: 0
    function putApps(part) { var a = JSON.parse(JSON.stringify(appsNow)); for (var k in part) a[k] = part[k]; appsNow = a; appsVersion++; put({ apps: { id: a.id, version: appsVersion } }); }
    function appsState() { return JSON.stringify(appsNow); }
    function appsOpen(id) { note(["appsOpen", id]); putApps({ id: id, busy: id !== "", error: "", loaded: false, supported: false, apps: [], windows: [], setup: null }); }
    function appsLoad() { note(["appsLoad"]); }
    function appsSetup(list) { note(["appsSetup", list]); }
    function openApp(id, what) { note(["openApp", id, what]); return true; }
    function putCare(part) { var c = JSON.parse(JSON.stringify(st.care || {})); for (var k in part) c[k] = part[k]; put({ care: c }); }
    function careLook() {}
    // Adding a computer, changing one of another type (ComputerForm.qml).
    property var formNew: ({ open: false, id: "", loading: false, loadError: "", through: [], source: null, busy: false, done: false, error: "", setup: null, link: { page: "", choices: [], until: 0, added: [], error: "" } })
    function putForm(part) { var f = JSON.parse(JSON.stringify(st.form || formNew)); for (var k in part) f[k] = part[k]; put({ form: f }); }
    function formOpen(id) { note(["formOpen", id]); put({ form: Object.assign({}, formNew, { open: true, id: id, loading: true }) }); }
    function formSave(given) { note(["formSave", given]); putForm({ busy: true, error: "" }); }
    function formAgain() { note(["formAgain"]); putForm({ setup: null }); }
    function formLink() { note(["formLink"]); putForm({ link: formNew.link }); }
    function formClose() { note(["formClose"]); put({ form: formNew }); }
    function careOpen(id, what) { note(["careOpen", id, what]); putCare({ id: id, what: what, busy: false, done: false, error: "", others: 0 }); }
    function careAct(given) { note(["careAct", given]); putCare({ busy: true, others: 0, error: "" }); }
    function hostClose() { note(["hostClose"]); put({ computer: { id: "", busy: false, loadError: "", error: "", notice: "", values: null, password: null } }); }
    function hostLoad() { note(["hostLoad"]); }
    function hostSave(changes) { note(["hostSave", changes]); }
    function hostPassword(action, value) { note(["hostPassword", action, value]); }
    function hostRename(id, name) { note(["hostRename", id, name]); }
    // This computer's agent (ThisComputer.qml).
    property string page: ""
    function takePage() { var p = page; page = ""; return p; }
    function putMachine(part) { var m = JSON.parse(JSON.stringify(st.machine || {})); for (var k in part) m[k] = part[k]; put({ machine: m }); }
    function machineSeen(on) { seen = on; }
    property bool seen: false
    // The tabs: what the app asks for next, as takeTabs() gives it.
    property bool tabs: false
    property string tabsAsked: ""
    function setTabs(on) { tabs = on; }
    function takeTabs() { var t = tabsAsked; tabsAsked = ""; return t; }
    function tabEnded(session, message) { note(["tabEnded", session, message]); }
    function machineLinkOpened() { note(["machineLinkOpened"]); var s = JSON.parse(JSON.stringify(st)); s.machine.link = ""; st = s; }
    function machineJoin(code) { note(["machineJoin", code]); }
    function machineSignIn(url, user, password, code) { note(["machineSignIn", url, user, password, code]); }
    function machineLeave() { note(["machineLeave"]); }
    function machineServerSetUp() { note(["machineServerSetUp"]); }
    function machineServer(on) { note(["machineServer", on]); }
    function machineRestart() { note(["machineRestart"]); }
    function machineAutostart(on) { note(["machineAutostart", on]); }
    function machineDisconnect(id) { note(["machineDisconnect", id]); }
    function machineCheckUpdate() { note(["machineCheckUpdate"]); }
    function machineUpdate() { note(["machineUpdate"]); }
    function machineId(action, value) { note(["machineId", action, value]); }
    property string shownName: ""
    function sessionName() { return shownName; }
    function showWindow(id) { note(["showWindow", id]); return true; }
    function sessionEnded(message) { note(["sessionEnded", message]); }
}
