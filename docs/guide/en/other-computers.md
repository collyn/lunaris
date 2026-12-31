# RustDesk, Sunshine, RDP and VNC

Lunaris can also show computers on which Lunaris is not installed, if they run RustDesk, Sunshine, Remote Desktop (RDP), VNC or the Screen Sharing of a Mac. They stand in your list beside the others.

![Three computers of other types on the web page](../images/other-computers-cards-en.webp)

## What you need

- A Lunaris server, and an administrator account on it. Once a computer is added, everyone who may use the Lunaris computer it is reached through can connect to it.
- One computer with Lunaris that is on, in the same network as the computer you want to add. The connection goes through it.

No such computer? The server can do this itself: see **Server gateway** in [Server settings and updates](server-settings.md).

On the other computer, prepare this:

| Type | What must be ready there |
|---|---|
| **RustDesk** | RustDesk runs, direct access by IP address is turned on in its settings, and it has a permanent password. Connecting by a RustDesk ID is not possible. |
| **Sunshine** | Sunshine is installed and running, and you can open its web page to enter a PIN. |
| **RDP** | Remote Desktop is turned on (Windows: Settings, System, Remote Desktop). |
| **VNC** | A VNC server runs, with a VNC password or without one. |
| **Apple Remote** | On the Mac, Screen Sharing is turned on (System Settings, General, Sharing). |

> **Warning:** RustDesk by IP address and VNC send the picture and what you type without encryption, between that computer and the Lunaris computer it is reached through. With **Apple Remote** only the sign-in is encrypted. Use them in a network you trust, or through a VPN.

## Add the computer

1. In the app, press the plus above the list of computers. On the web page, press **Add computer**. In the **Simple** view of the web page, then press the line that begins with **Other ways: RustDesk, Sunshine**.
2. Choose the type (1).
3. Enter a **Name** (2). Under **Through which Lunaris computer** (3), choose one in the same network.
4. Enter the address (4) and the other fields. The port is filled in already: change it only when that computer uses another one.
5. Press **Add** (5).

![The form for a Remote Desktop computer in the app](../images/other-computers-form-en.webp)

On the web page the form has the same fields:

![The form for a RustDesk computer on the web page](../images/other-computers-web-en.webp)

### RustDesk

Enter the **IP address** and the **Password** of RustDesk on that computer.

### Sunshine: enter the PIN

After you press **Add**, a PIN appears. Open the web page of Sunshine on the other computer, choose PIN there, and enter it. You have 5 minutes. If Sunshine asks for a name, choose any. Lunaris then finishes by itself.

![The PIN to enter in Sunshine](../images/other-computers-pin-en.webp)

| Field | What it does | When to change it |
|---|---|---|
| **Application** | What Sunshine starts. **Desktop** is the whole screen. | To start a game directly: enter its name as it is in Sunshine. |
| **Resolution** | The largest picture size. | For a screen larger than 1920x1080. |
| **Bitrate (Mbit/s)** | The most data the picture may use. | Higher for a sharper picture in a fast network. |
| **Pointer** | **In the picture (host's pointer)** shows the real pointer of that computer. **Drawn here (no lag; arrow only)** follows your hand at once, but is always an arrow. | When the pointer feels slow. |

### RDP

| Field | What it does | When to change it |
|---|---|---|
| **User name**, **Password** | The Windows account to sign in with. | |
| **Domain** | The domain of a company network. | Only when your account has one. |
| **Security** | How the sign-in works. **NLA (recommended)** signs in before the screen opens. **TLS (sign in on the computer's screen)** shows the sign-in screen. **Either** takes what the computer offers. | When the computer refuses NLA. |
| **Resolution** | **auto** fits your window. You can enter a fixed size, such as 1920x1080. | When a program needs a fixed size. |

When you press **Add**, Lunaris remembers the certificate of that computer. If it changes later, Lunaris refuses to connect. This protects you from a computer that pretends to be yours.

### VNC and Mac

For VNC, enter the VNC password if there is one. For **Apple Remote**, enter the name and password of an account on the Mac that may use Screen Sharing.

**Mode** is **Control**, or **View only** if nobody should use mouse and keyboard there.

## Connect

Press **Connect** on the card, as with any other computer. This is what works:

| | Picture, mouse, keyboard | Sound | Copy and paste text | Files |
|---|---|---|---|---|
| **RustDesk** | Yes | Yes | Yes | Yes |
| **Sunshine** | Yes | Yes | No | No |
| **RDP** | Yes | No | Yes | No |
| **VNC** | Yes | No | Yes, Latin letters only | No |
| **Apple Remote** | Yes | No | Yes, Latin letters only | No |

Not possible with these types: waking the computer, restarting it from Lunaris, chat, and [opening one application](application-windows.md). For all of that, install Lunaris on the computer: see [Add computers](add-computers.md).

> **Note:** A Lunaris computer shows one such computer at a time. A new session through it, or a session of another kind on it, ends the one that is open.

## Change or delete a computer

- **In the app:** open the menu with the three dots on the card. Choose **Edit computer…** or **Delete from the list…**.
- **On the web page:** open the menu of the card and choose **Edit** or **Delete**.

The saved password is not shown. Leave the field empty to keep it. While the Lunaris computer in between is offline, you can change only the name.

## One computer, several ways

A computer may have Lunaris and also RDP, for example. On the web page you can put both on one card:

- Choose **Add a connection method** in the list beside **Connect**.
- Or edit the computer and choose the other card under **Same computer as**.

The arrow beside **Connect** then lists every way.

## If it does not work

- **The types are not in the form.** No Lunaris computer is online that could connect to them. Start one, or turn on the server gateway.
- **It cannot be reached.** Check that the computer is on, that the address is right, and that it is in the same network as the Lunaris computer in between. A firewall there may block the port.
- **RustDesk does not answer.** Turn on direct IP access in the security settings of RustDesk on that computer.
- **The PIN has expired.** Press **Back** and then **Add** again to get a new one.
- **RDP refuses after Windows was installed again.** Its certificate is a new one. If you know the reason, delete the computer from the list and add it again.
- **A Mac refuses the VNC type.** Choose **Apple Remote** for a Mac.

## Ports

| Type | Port at first |
|---|---|
| RustDesk | 21118 |
| Sunshine | 47989 (Sunshine uses further ports next to it) |
| RDP | 3389 |
| VNC, Apple Remote | 5900 |

Only the Lunaris computer in between must reach these ports. They do not have to be open to the internet. More about the gateway is in the [server documentation](https://github.com/collyn/lunaris/blob/main/docs/server.md).
