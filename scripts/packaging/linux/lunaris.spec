# RPM packages for prebuilt Lunaris binaries (Fedora). Built by make-rpm.sh,
# which stages the files and passes them in with --define.
# rpmbuild's ELF dependency generator adds the shared-library Requires.

%global debug_package %{nil}
%global __brp_strip_static_archive %{nil}
# The approval helper and the viewer are the programs of the package that
# use Qt: their libraries are recommended, not required (a server installs
# the agent without any of it: dnf --setopt=install_weak_deps=False).
%global __requires_exclude_from ^/usr/bin/lunaris-(approval-helper|client)$

Name:           lunaris
Version:        %{lunaris_version}
Release:        1%{?dist}
Summary:        Low-latency remote desktop
License:        AGPL-3.0-or-later
URL:            https://github.com/collyn/lunaris

%description
Lunaris remote desktop.

%package -n lunaris-agent
Summary:        Lunaris remote desktop: viewer, agent and tray
Recommends:     xdg-desktop-portal
Recommends:     pipewire
Recommends:     mesa-va-drivers
# For lunaris-approval-helper (a package of its own to 0.9.2).
Recommends:     qt6-qtdeclarative
Recommends:     qt6-qtwayland
# For lunaris-client (a package of its own to 0.10).
Recommends:     qt6-qtmultimedia
Recommends:     xdg-utils
Obsoletes:      lunaris-approval-helper < %{version}-%{release}
Provides:       lunaris-approval-helper = %{version}-%{release}
Obsoletes:      lunaris-client < %{version}-%{release}
Provides:       lunaris-client = %{version}-%{release}

%description -n lunaris-agent
The Lunaris app. lunaris-client is the low-latency window of a remote
computer, opened from the server's web page (lunaris:// links), with hardware
video decoding (VAAPI, NVDEC).
lunaris-agent shares this computer once it is added to a server
(lunaris-agent --enroll; until then nothing of it runs) and is managed from
the server's web page.
On a desktop it runs as the systemd user service lunaris-agent (KMS capture
through the lunaris-capture service, PipeWire/portal or X11 otherwise,
hardware encoding, remote keyboard/mouse through uinput); on a headless server
as the system service lunaris-agent-system. Join a server with
lunaris-agent --enroll (see lunaris-agent --help).
With it comes lunaris-approval-helper, the tray of the person at the computer:
started at a desktop login, it asks before anyone connects without the access
password and shows the chat. Only the viewer and the tray use Qt.

%install
cp -a %{stage_agent}/. %{buildroot}/
cp -a %{stage_helper}/. %{buildroot}/
cp -a %{stage_client}/. %{buildroot}/

%post -n lunaris-agent
# The account of the headless system service (lunaris-agent-system.service).
systemd-sysusers lunaris-agent.conf >/dev/null 2>&1 || :
modprobe uinput >/dev/null 2>&1 || :
udevadm control --reload-rules >/dev/null 2>&1 || :
udevadm trigger --subsystem-match=misc --sysname-match=uinput >/dev/null 2>&1 || :
# Capture service (unattended Wayland capture): enable on install, restart
# on upgrade, stop and disable on removal.
if [ -d /run/systemd/system ]; then
    systemctl daemon-reload >/dev/null 2>&1 || :
    if [ "$1" -eq 1 ]; then
        systemctl enable --now lunaris-capture.service >/dev/null 2>&1 || :
    else
        # Runs while enabled, also when something stopped it.
        if systemctl -q is-enabled lunaris-capture.service 2>/dev/null; then
            systemctl restart lunaris-capture.service >/dev/null 2>&1 || :
        fi
        systemctl try-restart lunaris-agent-system.service >/dev/null 2>&1 || :
    fi
fi

%preun -n lunaris-agent
if [ "$1" -eq 0 ] && [ -d /run/systemd/system ]; then
    systemctl disable --now lunaris-capture.service lunaris-agent-system.service >/dev/null 2>&1 || :
fi

%postun -n lunaris-agent
if [ -d /run/systemd/system ]; then
    systemctl daemon-reload >/dev/null 2>&1 || :
fi

%files -n lunaris-agent
%license /usr/share/licenses/lunaris-agent
/usr/bin/lunaris-agent
/usr/lib/systemd/user/lunaris-agent.service
/usr/lib/systemd/system/lunaris-agent-system.service
/usr/lib/sysusers.d/lunaris-agent.conf
/usr/lib/udev/rules.d/60-lunaris-input.rules
/usr/lib/modules-load.d/lunaris.conf
/usr/share/applications/lunaris-agent-kwin.desktop
/usr/share/gnome-shell/extensions/lunaris-windows@lunaris
/usr/lib/systemd/system/lunaris-capture.service
%if 0%{?full}
# The server's program, not installed as one (make-full.sh).
%dir /usr/lib/lunaris
/usr/lib/lunaris/lunaris-server
%else
# Updates from the server's web page install a .deb with apt
# (agent/src/update_helper.rs): not for this package.
%exclude /usr/lib/systemd/system/lunaris-agent-update.path
%exclude /usr/lib/systemd/system/lunaris-agent-update.service
%exclude /usr/lib/tmpfiles.d/lunaris-agent-update.conf
%endif
%license /usr/share/licenses/lunaris-approval-helper
/usr/bin/lunaris-approval-helper
%config(noreplace) /etc/xdg/autostart/lunaris-approval-helper.desktop
/usr/share/applications/lunaris-agent-join.desktop
/usr/share/icons/hicolor/256x256/apps/lunaris-approval-helper.png
%license /usr/share/licenses/lunaris-client
/usr/bin/lunaris-client
/usr/share/applications/lunaris-client.desktop
/usr/share/icons/hicolor/256x256/apps/lunaris-client.png
