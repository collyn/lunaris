# RPM packages for prebuilt Lunaris binaries (Fedora). Built by make-rpm.sh,
# which stages the files and passes them in with --define.
# rpmbuild's ELF dependency generator adds the shared-library Requires.

%global debug_package %{nil}
%global __brp_strip_static_archive %{nil}
# The approval helper in the agent's package is the only program of it that
# uses Qt: its libraries are recommended there, not required (a server
# installs the agent without any of it: dnf --setopt=install_weak_deps=False).
%global __requires_exclude_from ^/usr/bin/lunaris-approval-helper$

Name:           lunaris
Version:        %{lunaris_version}
Release:        1%{?dist}
Summary:        Low-latency remote desktop
License:        AGPL-3.0-or-later
URL:            https://github.com/collyn/lunaris

%description
Lunaris remote desktop.

%package -n lunaris-agent
Summary:        Lunaris remote desktop agent (command line, services and tray)
Recommends:     xdg-desktop-portal
Recommends:     pipewire
Recommends:     mesa-va-drivers
# For lunaris-approval-helper (a package of its own to 0.9.2).
Recommends:     qt6-qtdeclarative
Recommends:     qt6-qtwayland
Obsoletes:      lunaris-approval-helper < %{version}-%{release}
Provides:       lunaris-approval-helper = %{version}-%{release}

%description -n lunaris-agent
Shares this computer with a Lunaris server and is managed from its web page.
On a desktop it runs as the systemd user service lunaris-agent (KMS capture
through the lunaris-capture service, PipeWire/portal or X11 otherwise,
hardware encoding, remote keyboard/mouse through uinput); on a headless server
as the system service lunaris-agent-system. Join a server with
lunaris-agent --enroll (see lunaris-agent --help).
With it comes lunaris-approval-helper, the tray of the person at the computer:
started at a desktop login, it asks before anyone connects without the access
password and shows the chat. Only it uses Qt.

%package -n lunaris-client
Summary:        Lunaris remote desktop client
Requires:       qt6-qtdeclarative
Requires:       qt6-qtmultimedia
Recommends:     xdg-utils
Recommends:     mesa-va-drivers
Recommends:     qt6-qtwayland

%description -n lunaris-client
The low-latency stream window for the computers of a Lunaris server, opened
from its web page, with hardware video decoding (VAAPI, NVDEC). Computers are
managed on the server's web page; lunaris-agent shares this computer.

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
%license /usr/share/licenses/lunaris-approval-helper
/usr/bin/lunaris-approval-helper
%config(noreplace) /etc/xdg/autostart/lunaris-approval-helper.desktop
/usr/share/applications/lunaris-agent-join.desktop
/usr/share/icons/hicolor/256x256/apps/lunaris-approval-helper.png

%files -n lunaris-client
%license /usr/share/licenses/lunaris-client
/usr/bin/lunaris-client
/usr/share/applications/lunaris-client.desktop
/usr/share/icons/hicolor/256x256/apps/lunaris-client.png
