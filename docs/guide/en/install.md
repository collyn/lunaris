# Install, update, remove

One download has everything: the app that controls other computers, and the part that lets this computer be controlled. All files are on the [download page](https://github.com/collyn/lunaris/releases/latest).

## Which file

Take the file of your system from the first table of the download page. `<version>` stands for the version number.

| Your computer | File |
|---|---|
| Windows 10 or 11 | `Lunaris-<version>-Windows-Full-Setup.exe` |
| Mac with Apple silicon (M1 and newer) | `Lunaris-<version>-Mac-AppleSilicon-Full.zip` |
| Mac with an Intel processor | `Lunaris-<version>-Mac-Intel-Full.zip` |
| Ubuntu 24.04 or newer, Debian 13 or newer | `Lunaris-<version>-Ubuntu-Debian-Full.deb` |
| Fedora | `Lunaris-<version>-Fedora-Full.rpm` |
| Arch Linux | `Lunaris-<version>-Arch-Full.pkg.tar.zst` |

A Mac needs macOS 13 or newer. To see which processor it has, open the Apple menu → **About This Mac**.

**Full** means that a server comes along. It is set up only if you ask for it. The other files are:

| File | For |
|---|---|
| the same names without **Full** | the app without a server |
| `Lunaris-<version>-Windows.zip` | Windows, without an installer |
| `Lunaris-<version>-Linux.AppImage` | any other Linux |
| `Lunaris-Server-…` | a server alone, on a computer that stays on: see [Set up a server](server-setup.md) |

## Windows

1. Open the downloaded file. Windows asks for an administrator: answer **Yes**.
2. Go on to the page **What is Lunaris for on this computer?** and choose.

   | Choice | What you get |
   |---|---|
   | **Control other computers and be controlled (recommended)** | Everything. Nobody gets in by ID until you turn it on in Lunaris. |
   | **Only control other computers** | The app only. Nothing runs in the background. |
   | **Only be controlled** | For a computer nobody sits at. |
   | **Set up a Lunaris server of your own** | For many computers and accounts. This computer must stay on. See [Set up a server](server-setup.md). |
   | **Choose the parts myself** | A list of the parts, with an explanation of each. |

3. Choose the folder, or leave it as it is, and install.
4. On the last page leave **Open Lunaris** ticked and finish.

To change your choice later, run the installer again.

## Mac

1. Open the downloaded zip and drag **Lunaris** into the **Applications** folder.
2. Open Lunaris. macOS stops it the first time, because the app does not come from the App Store. Close that message.
3. Open **System Settings** → **Privacy & Security**, scroll down to the message about Lunaris and press **Open Anyway**. Confirm. This is needed once.

### Mac: allow the screen, the mouse and the keyboard

Only needed when this Mac is to be controlled. After you turn on **Allow control**, the page **This computer** shows this card:

![The two permissions macOS asks for](../images/install-mac-permissions-en.webp)

1. Beside **Screen & System Audio Recording** press **Open System Settings** (1) and turn on **Lunaris** in the list. Without it, others do not see your screen.
2. Do the same beside **Accessibility** (2). Without it, others see the screen but cannot use the mouse and the keyboard.

The card goes away by itself a few seconds after both are on. The permissions stay through updates.

## Linux

Open a terminal in the folder of the downloaded file and run the line for your system:

```bash
# Ubuntu, Debian
sudo apt install ./Lunaris-<version>-Ubuntu-Debian-Full.deb
# Fedora
sudo dnf install ./Lunaris-<version>-Fedora-Full.rpm
# Arch Linux
sudo pacman -U Lunaris-<version>-Arch-Full.pkg.tar.zst
```

Then open **Lunaris** from the menu of applications.

**Another Linux:** take the AppImage. Allow it to run (`chmod +x Lunaris-<version>-Linux.AppImage`) and open it. It installs nothing, so a computer that is to be *controlled* through it also needs [the rights for the mouse and the keyboard](https://github.com/collyn/lunaris/blob/main/docs/agent.md#linux-host-x11-and-wayland).

## The first start

![The first question the app asks](../images/install-first-start-en.webp)

Choose **Get help on this computer** if someone is to control this computer, or **Control another computer**. You can change your mind at any time with the switch **Allow control**. Go on with the [Quick start](quick-start.md).

## Update

1. Open Lunaris → **This computer**. The card **Lunaris** says whether there is a newer version. **Check for updates** looks again at once.

   ![A newer version is available](../images/install-update-en.webp)

2. Press **Update now**. Lunaris downloads the new version, checks that it is genuine and installs it. You may be asked for an administrator. Open sessions can end.
3. Close Lunaris and open it again.

If the button is called **Open the releases page** (Fedora, Arch, AppImage), download the new file there and install it over the old one. Your settings, ID and password stay.

If the card says that the new version is installed but sharing still runs the old one, press **Restart** beside it.

Computers on a server of your own can be updated from the server's web page: see [Look after computers from afar](manage-computers.md). The server has its own updates: see [Server settings and updates](server-settings.md).

## Remove

- **Windows:** **Settings** → **Apps** → **Lunaris** → **Uninstall**. A server is a separate entry, **Lunaris Server**.
- **Mac:** on the page **This computer** turn off **Start with the computer**. Then choose **Stop sharing this Mac** from the Lunaris icon in the menu bar, close the app and drag it from **Applications** to the Trash.
- **Ubuntu, Debian:** `sudo apt remove lunaris-agent`
- **Fedora:** `sudo dnf remove lunaris-agent`
- **Arch Linux:** `sudo pacman -R lunaris-agent`
- **AppImage:** turn off **Allow control** and **Start with the computer**, then delete the file.

If the computer is on a server, press **Leave server** on the page **This computer** first, or it stays in the server's list.

> **Note:** Your settings stay on the computer, with its ID and password. If you install Lunaris again, they are used again.

## Technical details

Installing without questions, every command and the places of the settings: [Installing the agent](https://github.com/collyn/lunaris/blob/main/docs/agent.md). Each release also says how to check a download yourself.
