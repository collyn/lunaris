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
        hosts: [], hostsLoading: false, hostsError: "", connecting: ""
    })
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
    function openFiles(id) { note(["openFiles", id]); return true; }
}
