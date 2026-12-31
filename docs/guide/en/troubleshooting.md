# When something does not work

Find what you see below and try the steps in order. Often it helps to update Lunaris on both computers first: see [Install, update, remove](install.md).

## I cannot connect by ID

The app says what is wrong:

| Message | What to do |
|---|---|
| **That computer cannot be reached: it is off, or it does not accept connections now.** | Turn the computer on, open Lunaris there and turn on **Allow control**. Check that it has internet and is not asleep |
| **Wrong password.** | Read the password again on the other computer. It is next to the ID and may have changed |
| **Too many wrong passwords. Try again later.** | Wait at least 15 minutes, then try with the right password. Each further lock lasts longer |
| **That computer did not answer.** | Try again. Then restart Lunaris on the other computer |
| **Lunaris is too old on one of the two computers. Update both.** | Update both |
| **Lunadesk cannot be reached. Check the internet connection.** | Your own computer has no internet, or a firewall blocks Lunaris |

More in [Connect by ID](connect-by-id.md).

## A computer of my server is offline

1. Is it turned on and awake? If its card has **Wake** or **Wake up**, try it: [Look after computers from afar](manage-computers.md).
2. On a Mac, and on Linux with a desktop, has someone signed in there? Lunaris starts with the user's desktop.
3. Open Lunaris at that computer and look at **This computer**: does it say which server it belongs to, and that it is connected?
4. Was Lunaris or the system installed again? An administrator then has to choose **Reset its key** for this computer.

## The picture stays black

- **The other computer is a Mac.** macOS must allow it first. On the Mac, open **This computer** in Lunaris. Press **Open System Settings** in each line and turn on Lunaris in the list.

   ![What macOS has not allowed yet](../images/troubleshooting-mac-en.webp)

- **The other computer runs Linux.** At the first connection it may ask which screen to share. Someone there has to answer once.
- **In the app.** Your graphics card may not decode the picture well. Press the three dots on the computer's card, then **Stream settings…**, then **Codec, chroma, decoder and more**. Set **Decoder** to **Software**, save, and connect again.

   ![The decoder in the stream settings](../images/troubleshooting-decoder-en.webp)

- **In a browser.** Choose another **Codec** in the stream settings, for example H.264. Or try another browser, or the app.

## The picture is slow or blurry

1. On the web page, press **⋯** on the computer, then **Check the connection**. It tells you what is wrong and what helps.

   ![Check the connection](../images/troubleshooting-check-en.webp)

2. In the session, open **Picture** in the bar. Choose **Smooth** when the movement stutters, **Sharp** when text is hard to read.
3. Use a network cable instead of Wi-Fi, on both sides if you can.
4. If **Path** shows that the connection goes through a relay, a direct one is faster: [Reach it from outside](remote-access.md).

All choices are explained in [Picture, sound and stream settings](stream-settings.md).

## There is no sound

1. Open **More** in the bar and check that **Sound** is on.
2. Check the volume of your own computer, and of the browser tab.
3. In the stream settings, under **Audio**, check **Play sound** and **Volume**.
4. If the other computer is a Mac, **Screen & System Audio Recording** must be allowed there (see the black picture above).

## The mouse or keyboard does nothing

- **You were invited with a link.** It may be for watching only. Ask for one with control: [Invite someone with a link](invites.md).
- **The other computer is a Mac.** Allow **Accessibility** for Lunaris: on the Mac, **This computer**, **Open System Settings**.
- **Only some windows of a Windows computer do not react,** such as Task Manager or a question from Windows. These belong to an administrator. Install Lunaris there with the installer: it then runs as a service and can use them.
- **The other computer runs Linux.** In **Computer settings**, **Capture**, look at **Remote keyboard and mouse**. If it is not ready, install Lunaris there from the package for your Linux and restart the computer.
- **A game ignores the mouse.** See [Keyboard, mouse and gamepad](keyboard-and-mouse.md).

## Files are refused

1. For a connection by ID: at the other computer, **This computer**, turn on **Send and get files**.
2. For a computer of a server: an administrator turns on **Allow file transfer** in the [computer settings](manage-computers.md).
3. In the settings of the session, **File transfer** must be on.
4. If only some folders are missing, **File access** is set to **Home folder**.
5. Guests with a link cannot use files.

More in [Files and clipboard](files.md).

## The server's page does not open

1. Is the computer with the server on? In the Lunaris app there, **This computer**, **Server on this computer** says whether it runs.
2. Try the page on that computer itself: `http://localhost:8090`. If it opens there but not elsewhere, a firewall blocks it, or the address is wrong.
3. Type the whole address with the port, for example `http://192.168.1.10:8090`.
4. With `https`, the browser may warn about the certificate. This is normal for a server with its own certificate: see [Server settings and updates](server-settings.md).
5. From outside your network it needs [remote access](remote-access.md).
6. Were the ports changed to ones that do not work? See the technical details below.

## I forgot my password

**You are a user.** Ask an administrator for a new one.

**You are the administrator.** Lunaris has no command that resets it. Try these:

1. Another administrator sets a new one: [Users, groups and rights](users-and-groups.md).
2. Is a browser or phone still signed in to your account? Open **Administration**, **Users** there, press the pencil next to your name and set a new password. The old one is not asked.
3. Restore a backup from a time when you knew the password: [Server settings and updates](server-settings.md).

**You lost the phone with the codes.** Use a recovery code: [Your account and two-step sign-in](account-security.md).

**"Too many failed sign-in attempts".** Wait a few minutes, then try again.

## An update does not work

- **Of the app:** open **This computer**, press **Check for updates**. If it fails, download Lunaris again and install it over the old one. Your settings stay: [Install, update, remove](install.md).
- **Of a computer on the server:** [Look after computers from afar](manage-computers.md).
- **Of the server:** [Server settings and updates](server-settings.md).

## Report a problem

1. Note what you did, what you saw, and when.
2. Note the version of Lunaris and the system of both computers.
3. Copy the part of the log from that time (see below).
4. Take out names, addresses, IDs and passwords.
5. Open an issue at [github.com/collyn/lunaris/issues](https://github.com/collyn/lunaris/issues).

> **Warning:** Everybody can read what you write there. Never include a password, a join code or an invitation link.

## Technical details

Where the logs are:

| Part | System | Log |
|---|---|---|
| Sharing (agent) | Windows | `%ProgramData%\Lunaris\agent-service.log` |
| Sharing (agent) | Mac | `~/Library/Logs/Lunaris/agent.log` |
| Sharing (agent) | Linux | `journalctl --user -u lunaris-agent` |
| App | Windows | `%LOCALAPPDATA%\Lunaris\client.log` |
| Server | Windows | `%ProgramData%\Lunaris\Server\server.log` |
| Server | Mac | `/Library/Logs/lunaris-server.log` |
| Server | Linux | `journalctl -u lunaris-server` |
| Server | Docker | `docker logs lunaris-server` |

On a Linux server, this shows its state, and sets the ports back to the standard ones:

```
lunaris-server status
sudo lunaris-server reset-ports
sudo systemctl restart lunaris-server
```

The standard ports are 8090 (http) and 8443 (https). More in [Command line](command-line.md) and in [docs/server.md](https://github.com/collyn/lunaris/blob/main/docs/server.md).
