// The Lunaris agent's view of GNOME's windows (lunaris-media
// src/capture/linux_gnome.rs). GNOME has no public API to list the windows
// (org.gnome.Shell.Introspect only answers its own programs), so this
// extension says on the session bus (org.lunaris.Windows,
// /org/lunaris/Windows) which windows there are and does to them what the
// viewer asks: activate, minimize, maximize, close, resize. Their pictures
// come from Mutter's own org.gnome.Mutter.ScreenCast (RecordWindow with the
// id given here).
//
// Only the Lunaris agent is answered (a caller whose program is named
// lunaris*): another program of a sandbox (Flatpak, Snap) may reach the
// session bus, and the list says what the person has open.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const BUS_NAME = 'org.lunaris.Windows';
const OBJECT_PATH = '/org/lunaris/Windows';
const VERSION = 1;

const IFACE = `<node>
  <interface name="org.lunaris.Windows">
    <property name="Version" type="u" access="read"/>
    <method name="List"><arg type="s" direction="out" name="windows"/></method>
    <method name="SetState">
      <arg type="t" direction="in" name="id"/>
      <arg type="u" direction="in" name="flags"/>
      <arg type="b" direction="in" name="on"/>
    </method>
    <method name="Close"><arg type="t" direction="in" name="id"/></method>
    <method name="Resize">
      <arg type="t" direction="in" name="id"/>
      <arg type="u" direction="in" name="width"/>
      <arg type="u" direction="in" name="height"/>
    </method>
  </interface>
</node>`;

// The state flags of lunaris-media's capture::linux_kwin::state.
const ACTIVE = 0x1;
const MINIMIZED = 0x2;
const MAXIMIZED = 0x4;
const FULLSCREEN = 0x8;
const SKIP_TASKBAR = 0x1000;
const MOVING = 0x80000;

// The window being moved by the window manager now (its title bar dragged,
// or its application asking to be moved): its id.
let moving = null;

const MOVE_OPS = ['MOVING', 'MOVING_UNCONSTRAINED', 'KEYBOARD_MOVING']
    .map(name => Meta.GrabOp[name]).filter(op => op !== undefined);

const LISTED = new Set([
    Meta.WindowType.NORMAL, Meta.WindowType.DIALOG, Meta.WindowType.MODAL_DIALOG,
    Meta.WindowType.UTILITY, Meta.WindowType.SPLASHSCREEN,
]);

// Menus and drop-down lists: windows of their own, which Mutter leaves out
// of a window's stream; each window tells of its open ones (its viewer's
// picture is then taken from the screen, linux_gnome.rs).
const MENUS = new Set([
    Meta.WindowType.DROPDOWN_MENU, Meta.WindowType.POPUP_MENU, Meta.WindowType.COMBO, Meta.WindowType.MENU,
]);

const rect = r => [r.x, r.y, r.width, r.height];

const overlaps = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

// The window a menu is of: the one it is transient for (a menu of a menu:
// that one's), else (an X11 menu tells of none) a window of its program,
// else the focused one, under it.
function menuOwner(menu, windows) {
    let owner = menu.get_transient_for();
    while (owner && MENUS.has(owner.get_window_type()) && owner.get_transient_for() && owner !== owner.get_transient_for())
        owner = owner.get_transient_for();
    if (owner)
        return owner;
    const frame = menu.get_frame_rect();
    const under = windows.filter(w => overlaps(w.get_frame_rect(), frame));
    return under.find(w => menu.get_pid() > 0 && w.get_pid() === menu.get_pid()) ?? under.find(w => w.has_focus()) ?? null;
}

// Each window's open menus (frame rects), by window id.
function openMenus(windows) {
    const menus = new Map();
    for (const m of global.display.list_all_windows()) {
        if (!MENUS.has(m.get_window_type()) || m.minimized)
            continue;
        const owner = menuOwner(m, windows);
        if (!owner)
            continue;
        const id = owner.get_id();
        menus.set(id, [...(menus.get(id) ?? []), rect(m.get_frame_rect())]);
    }
    return menus;
}

const isMaximized = w => typeof w.is_maximized === 'function'
    ? w.is_maximized()
    : w.get_maximized() === Meta.MaximizeFlags.BOTH;

// Mutter 18 (GNOME 50) maximizes both ways with no argument; before, the
// directions were given.
const maximize = w => (w.maximize.length > 0 ? w.maximize(Meta.MaximizeFlags.BOTH) : w.maximize());
const unmaximize = w => (w.unmaximize.length > 0 ? w.unmaximize(Meta.MaximizeFlags.BOTH) : w.unmaximize());

function appId(w) {
    // A dialog is its application's, whatever its own class says.
    const parent = w.get_transient_for();
    if (parent && parent !== w)
        return appId(parent);
    const app = Shell.WindowTracker.get_default().get_window_app(w);
    const id = app?.get_id() ?? '';
    if (id && !id.startsWith('window:'))
        return id.replace(/\.desktop$/, '');
    return w.get_sandboxed_app_id() || w.get_gtk_application_id() || w.get_wm_class() || '';
}

function describe(w, menus = new Map()) {
    let state = 0;
    if (w.has_focus())
        state |= ACTIVE;
    if (w.minimized)
        state |= MINIMIZED;
    if (isMaximized(w))
        state |= MAXIMIZED;
    if (w.is_fullscreen())
        state |= FULLSCREEN;
    if (w.is_skip_taskbar())
        state |= SKIP_TASKBAR;
    if (moving !== null && moving === w.get_id())
        state |= MOVING;
    return {
        id: w.get_id(),
        title: w.get_title() ?? '',
        app_id: appId(w),
        pid: w.get_pid(),
        frame: rect(w.get_frame_rect()),
        buffer: rect(w.get_buffer_rect()),
        state,
        parent: w.get_transient_for()?.get_id() ?? null,
        menus: menus.get(w.get_id()) ?? [],
    };
}

const listed = () => global.display.list_all_windows().filter(w => LISTED.has(w.get_window_type()));
const find = id => listed().find(w => w.get_id() === id) ?? null;

export default class LunarisWindows extends Extension {
    enable() {
        this._object = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._object.export(Gio.DBus.session, OBJECT_PATH);
        this._owner = Gio.bus_own_name_on_connection(Gio.DBus.session, BUS_NAME,
            Gio.BusNameOwnerFlags.NONE, null, null);
        this._grabs = [
            global.display.connect('grab-op-begin', (_display, window, op) => {
                if (window && MOVE_OPS.includes(op))
                    moving = window.get_id();
            }),
            global.display.connect('grab-op-end', () => {
                moving = null;
            }),
        ];
    }

    disable() {
        for (const id of this._grabs ?? [])
            global.display.disconnect(id);
        this._grabs = [];
        moving = null;
        if (this._owner) {
            Gio.bus_unown_name(this._owner);
            this._owner = 0;
        }
        this._object?.unexport();
        this._object = null;
    }

    get Version() {
        return VERSION;
    }

    // Whether the caller of `invocation` is the Lunaris agent, then `answer`.
    _ifAgent(invocation, answer) {
        const conn = invocation.get_connection();
        conn.call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
            'GetConnectionUnixProcessID', new GLib.Variant('(s)', [invocation.get_sender()]),
            new GLib.VariantType('(u)'), Gio.DBusCallFlags.NONE, -1, null, (c, res) => {
                let exe = '';
                try {
                    const [pid] = c.call_finish(res).deepUnpack();
                    exe = GLib.file_read_link(`/proc/${pid}/exe`);
                } catch {
                    // Gone, or not readable.
                }
                const name = GLib.path_get_basename(exe.replace(/ \(deleted\)$/, ''));
                if (!name.startsWith('lunaris')) {
                    invocation.return_error_literal(Gio.DBusError, Gio.DBusError.ACCESS_DENIED,
                        'Only the Lunaris agent may use this');
                    return;
                }
                try {
                    invocation.return_value(answer());
                } catch (e) {
                    invocation.return_error_literal(Gio.DBusError, Gio.DBusError.FAILED, String(e));
                }
            });
    }

    _list() {
        const windows = listed();
        const menus = openMenus(windows);
        return windows.map(w => describe(w, menus));
    }

    ListAsync(_params, invocation) {
        this._ifAgent(invocation, () => new GLib.Variant('(s)', [JSON.stringify(this._list())]));
    }

    SetStateAsync([id, flags, on], invocation) {
        this._ifAgent(invocation, () => {
            const w = find(id);
            if (!w)
                throw new Error('no such window');
            const now = global.get_current_time();
            if (flags & MINIMIZED) {
                if (on)
                    w.minimize();
                else
                    w.unminimize();
            }
            if (flags & MAXIMIZED) {
                if (on)
                    maximize(w);
                else
                    unmaximize(w);
            }
            if (flags & FULLSCREEN) {
                if (on)
                    w.make_fullscreen();
                else
                    w.unmake_fullscreen();
            }
            if (flags & ACTIVE && on)
                w.activate(now);
            return null;
        });
    }

    CloseAsync([id], invocation) {
        this._ifAgent(invocation, () => {
            find(id)?.delete(global.get_current_time());
            return null;
        });
    }

    ResizeAsync([id, width, height], invocation) {
        this._ifAgent(invocation, () => {
            const w = find(id);
            if (!w)
                throw new Error('no such window');
            if (isMaximized(w))
                unmaximize(w);
            // Within its screen's work area (GNOME keeps windows off the
            // dock and the top bar): each side no larger, and moved into it
            // where the new size would reach past its edges.
            const mon = w.get_work_area_for_monitor(w.get_monitor());
            width = Math.min(width, mon.width);
            height = Math.min(height, mon.height);
            const r = w.get_frame_rect();
            const x = Math.max(mon.x, Math.min(r.x, mon.x + mon.width - width));
            const y = Math.max(mon.y, Math.min(r.y, mon.y + mon.height - height));
            w.move_resize_frame(true, x, y, width, height);
            return null;
        });
    }
}
