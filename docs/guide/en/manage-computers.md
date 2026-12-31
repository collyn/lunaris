# Look after computers from afar

Change the settings of a computer on your server, update Lunaris on it, restart it or wake it, without going there. Everything here is for administrators, except waking: anyone who may use a computer may also wake it.

## Change the settings of a computer

The computer must be on and online.

1. In the Lunaris app, press the three dots on the card of the computer (1), then **Computer settings…** (2). On the web page, press **⋯**, then **Computer settings**.

   ![The menu of a computer in the app: 1 more, 2 settings, 3 agent and updates, 4 restart, 5 remove](../images/manage-computers-menu-en.webp)

2. Choose a part at the top and make your changes.
3. Press **Save**.

![Computer settings in the app](../images/manage-computers-settings-en.webp)

> **Note:** Saving restarts the sharing on that computer, so the sessions on it end. They can be opened again a moment later.

On the web page the same settings look like this. There you also find **Applications**: see [One application in its own window](application-windows.md).

![Computer settings on the web page](../images/manage-computers-web-settings-en.webp)

### Security

| Setting | What it does |
|---|---|
| **Password** | The access password for direct connections and for RustDesk. Press **Show** to read it (in the app: the eye). It is not the password that goes with the ID |
| **New random password** | **Generate** makes a new one. Everyone who used the old one needs the new one |
| **Set a password** | Your own password, 12 to 128 characters |
| **Direct connections** | How someone who connects straight to the computer gets in: with the password, by a yes at the computer, or either |
| **Sessions through this server** | **Trusted**: people with access get in at once. **Ask on the computer**: someone there has to accept each time |
| **Ask about new people** | Asks at the computer when somebody connects by ID for the first time |
| **Allow clipboard** | Copy here, paste there |
| **Allow file transfer** | Sending and getting files |
| **File access** | **Home folder**: only the user's own files. **Whole disk**: everything |

> **Warning:** Do not choose **Ask on the computer** for a computer where nobody sits. Nobody could let you in.

### Network, Capture

- **Network**: direct connections on or off, and connections from RustDesk. See [RustDesk, Sunshine, RDP and VNC](other-computers.md).
- **Capture**: how a Linux computer with Wayland records its screen, and whether **Remote keyboard and mouse** is ready there.

### Covered screens

A viewer can cover the screens of a Windows computer (Windows 10 version 2004 or later), so that people there do not see the work. Here you choose the **Words** they see instead. The **Picture** can be chosen on the web page only. Saving these does not end sessions.

![Covered screens on the web page](../images/manage-computers-web-cover-en.webp)

## Rename a computer

In the app: the three dots, **Rename…**. On the web page: the **⋯** menu, or with **Advanced** on, the pencil next to the name. The computer does not have to be online.

## Update Lunaris on a computer

The part of Lunaris that shares a computer is called the *agent*. The server can tell it to update.

1. In the app: the three dots, then **Agent and updates…** or **Update the agent…**. On the web page: **⋯**, then **Agent and updates**.
2. Compare the version of the computer with the version of the server.
3. Press **Update now**.

![An update is available, on the web page](../images/manage-computers-web-update-en.webp)

It takes about a minute. The sessions on that computer end, and it comes back by itself.

If there is no **Update now**, the window says how to update at that computer, often with a command to copy. The server itself is updated separately, and best first: see [Server settings and updates](server-settings.md).

## Restart a computer

In the app:

1. Press the three dots on the card, then **Restart…**.
2. Choose **The computer**, or **Only the agent** when just Lunaris is stuck.
3. Press **Restart**. If other people are connected, you are told so first.

![Restart in the app](../images/manage-computers-restart-en.webp)

On the web page you do this inside a session: open **More** in the bar, then **Restart the computer** or **Restart only the agent**. The page connects again when the computer is back.

> **Warning:** Programs on the computer are closed and unsaved work there is lost.

## Wake a computer that is off

Press **Wake** in the app, or **Wake up** on the web page, on the card of a computer that is offline.

![Wake up on the web page](../images/manage-computers-web-wake-en.webp)

It may take a minute until the computer is online. This needs:

- The computer was online on this server at least once, so that the server knows its network card.
- *Wake-on-LAN* is turned on in the computer's firmware (BIOS) and for its network card.
- A network cable. Over Wi-Fi it seldom works.
- The server, or another computer of the server that is on, is in the same local network.

## When a computer is refused after Lunaris was installed again

The server recognises each computer by a key. After a fresh installation the key is new, and the server refuses it. Choose **Reset its key…** in the app, or **Reset its key** on the web page. The computer can then sign in again. Do this only when you know why the key changed.

## Remove a computer

1. In the app: the three dots, **Remove from the server…**. On the web page: **⋯**, **Delete**, then **Remove**.
2. Confirm.

Its sessions stop and it can no longer sign in to the server. Lunaris stays installed on the computer. To remove it there too, see [Install, update, remove](install.md).

## If it does not work

- **The settings cannot be read.** The computer is off or offline. Wake it, or see [When something does not work](troubleshooting.md).
- **The settings can be read but not changed.** The agent there is older than 0.9.6. Update it.
- **The password and direct connections are missing.** The computer was added by its address: change these at the computer itself.
- **Wake up is missing.** The server does not know its network card yet. Turn the computer on once and let it connect.
- **The computer refuses a restart or an update.** This was turned off at that computer.

## Technical details

Someone at the computer can forbid restarts and updates from the server:

```
lunaris-agent set server-restart deny
lunaris-agent set server-update deny
```

An update is installed only when its signature is right. More in [Command line](command-line.md) and in [docs/agent.md](https://github.com/collyn/lunaris/blob/main/docs/agent.md).
