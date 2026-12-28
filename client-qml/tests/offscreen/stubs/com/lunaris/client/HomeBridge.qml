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
    // This computer's agent (ThisComputer.qml).
    property string page: ""
    function takePage() { var p = page; page = ""; return p; }
    function putMachine(part) { var m = JSON.parse(JSON.stringify(st.machine || {})); for (var k in part) m[k] = part[k]; put({ machine: m }); }
    function machineSeen(on) { seen = on; }
    property bool seen: false
    function machineLinkOpened() { note(["machineLinkOpened"]); var s = JSON.parse(JSON.stringify(st)); s.machine.link = ""; st = s; }
    function machineJoin(code) { note(["machineJoin", code]); }
    function machineSignIn(url, user, password, code) { note(["machineSignIn", url, user, password, code]); }
    function machineLeave() { note(["machineLeave"]); }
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
