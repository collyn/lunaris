import QtQuick
import QtQuick.Layouts

// The app's own settings (kept on this computer): language and look, the
// picture a session starts with, and what sessions share. Those of a
// session that is open are in its own menu (SessionSettings.qml).
HomePage {
    id: page
    objectName: "appSettings"
    title: I18n.t("Settings")
    /// What is kept (`app_settings.json`), changed with `changedTo`.
    property var kept: ({})
    readonly property var picture: kept.picture || ({})
    signal changedTo(var kept)

    function put(key, value) {
        var next = JSON.parse(JSON.stringify(kept));
        next[key] = value;
        changedTo(next);
    }
    function putPicture(part) {
        var next = JSON.parse(JSON.stringify(picture));
        for (var key in part) next[key] = part[key];
        put("picture", next);
    }

    Card {
        title: I18n.t("Appearance")
        SettingLine {
            title: I18n.t("Language")
            ThemedCombo {
                objectName: "setLanguage"
                implicitWidth: 210
                options: [{ value: "system", label: "Same as this computer" }].concat(I18n.languages)
                value: page.kept.language || "system"
                onPicked: (v) => page.put("language", v)
            }
        }
        SettingLine {
            title: I18n.t("Light or dark")
            ThemedCombo {
                objectName: "setTheme"
                implicitWidth: 210
                options: [{ value: "system", label: "Same as this computer" }, { value: "light", label: "Light" }, { value: "dark", label: "Dark" }]
                value: page.kept.look || "system"
                onPicked: (v) => page.put("look", v)
            }
        }
    }

    Card {
        title: I18n.t("Picture")
        Text { Layout.fillWidth: true; text: I18n.t("What a connection starts with. What you change during a session is kept for that computer."); color: Theme.textMuted; font.pixelSize: 13; wrapMode: Text.WordWrap }
        SettingLine {
            title: I18n.t("Resolution")
            ThemedCombo {
                objectName: "setResolution"
                implicitWidth: 210
                options: StreamOptions.resolutions
                value: (page.picture.width || 1920) + "x" + (page.picture.height || 1080)
                onPicked: (v) => { var wh = v.split("x"); page.putPicture({ width: Number(wh[0]), height: Number(wh[1]) }); }
            }
        }
        SettingLine {
            title: I18n.t("Frame rate")
            ThemedCombo {
                objectName: "setFps"
                implicitWidth: 210
                options: StreamOptions.fps.map(function (f) { return { value: f, label: f + " fps" }; })
                value: page.picture.fps || 60
                onPicked: (v) => page.putPicture({ fps: v })
            }
        }
        SettingLine {
            title: I18n.t("Quality")
            hint: I18n.t("More looks better and needs a faster connection.")
            ThemedCombo {
                objectName: "setBitrate"
                implicitWidth: 210
                options: StreamOptions.bitrates.map(function (b) { return { value: b, label: (b / 1000) + " Mbps" }; })
                value: page.picture.bitrate || 8000
                onPicked: (v) => page.putPicture({ bitrate: v })
            }
        }
        SettingLine {
            title: I18n.t("Codec")
            hint: I18n.t("Auto takes the best one both computers handle.")
            ThemedCombo {
                objectName: "setCodec"
                implicitWidth: 210
                options: StreamOptions.codecs
                value: page.picture.codec || "h264"
                onPicked: (v) => page.putPicture({ codec: v })
            }
        }
        SettingLine {
            title: I18n.t("Display mode")
            hint: I18n.t("How the remote screen fits this window.")
            ThemedCombo {
                objectName: "setDisplayMode"
                implicitWidth: 210
                options: ViewPrefs.displayModes
                value: ViewPrefs.displayMode
                onPicked: (v) => ViewPrefs.displayMode = v
            }
        }
    }

    Card {
        title: I18n.t("Sessions")
        SettingLine {
            title: I18n.t("Play sound")
            hint: I18n.t("The remote computer's sound plays on this device.")
            Toggle { objectName: "setSound"; checked: ViewPrefs.audioEnabled; onToggled: ViewPrefs.audioEnabled = checked; Accessible.name: I18n.t("Play sound") }
        }
        SettingLine {
            title: I18n.t("Sync clipboard")
            hint: I18n.t("Text you copy here can be pasted on the remote computer, and the other way round.")
            Toggle { objectName: "setClipboard"; checked: ViewPrefs.clipboardSync; onToggled: ViewPrefs.clipboardSync = checked; Accessible.name: I18n.t("Sync clipboard") }
        }
        SettingLine {
            title: I18n.t("Use controllers in sessions")
            Toggle { objectName: "setGamepad"; checked: ViewPrefs.gamepad; onToggled: ViewPrefs.gamepad = checked; Accessible.name: I18n.t("Use controllers in sessions") }
        }
    }
}
