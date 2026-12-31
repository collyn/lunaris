# Controlling a computer

While you are connected, a small bar over the picture holds everything you can do in the session. This page explains its buttons, in the app and on the web page.

## The bar

![The bar of a session in the app, with numbered buttons](../images/session-app-bar-en.webp)

At the left end are the computer's name and how the connection is: **Good**, **Fair** or **Slow**, and the delay in milliseconds (ms). A green dot means the picture is running.

1. **Chat**: write to the person at the computer. A red number means unread messages. See [Chat](chat.md).
2. **Send files**: send files to the computer. See [Files and clipboard](files.md).
3. **Special keys**: send keys such as Alt+Tab. See [Keyboard, mouse and gamepad](keyboard-and-mouse.md).
4. **Mouse**: lock the pointer for games, and other mouse settings.
5. **Screen**: choose which screen you see. In the app it is there only when the computer has something to choose from.
6. **Picture**: how sharp and how smooth the picture is. See [Picture, sound and stream settings](stream-settings.md).
7. **More** (three dots): sound, the bar itself, and all other settings.
8. **Full screen**: use the whole screen. Press it again to go back.
9. **End the session**: disconnect.

In a narrow window the bar shows only the icons. Point at an icon to read its name.

The bar hides itself a few seconds after the session starts, so that it does not cover the picture. To get it back, click the small tab at the edge where the bar was.

> **Tip:** In the app, Ctrl+Alt+Esc also brings the bar back, and gives the mouse and keyboard back to your computer.

## Move, keep or hide the bar

![The More menu in the app](../images/session-app-more-en.webp)

Press **More** (three dots):

| Choice | What it does |
|---|---|
| **Sound** | Turns the computer's sound on this device on or off. |
| **Keep this bar shown** | The bar stays instead of hiding itself. |
| **Bar position** | Puts the bar at the **Top**, **Left** or **Right**, or makes it a **Round button**. |
| **Session settings…** | Opens all other settings. |
| **Hide this bar** | Hides the bar now. |
| **Sessions** | Shows who is connected (app). |

At the left or right side the bar shows only icons. The round button can be dragged anywhere over the picture. Click it to open the menu as a list:

![The round button with its menu open](../images/session-app-round-en.webp)

### On the web page

The web page has the same bar. Its **More** menu differs a little:

![The More menu on the web page](../images/session-web-more-en.webp)

- **Cover the computer's screens** is there when the computer runs Windows. People at that computer then cannot see what you do.
- **Restart the computer** and **Restart only the agent** are for administrators. Restarting the computer closes every program on it, so save your work first.
- The list of connected people is in **Session settings…**, under **Sessions**.

## Choose a screen

![The Screen menu with two screens and the virtual screen](../images/session-app-screens-en.webp)

1. Press **Screen**. On the web page the button shows the number of the screen, for example **Screen 1 / 2**.
2. Choose the screen you want to see. The picture changes to it.

## Use a virtual screen

A **Virtual screen** is an extra screen made only for your session. It helps when the computer has no monitor, or when its monitor has another shape than yours. It is offered only when the computer can make one.

![The choices of a virtual screen](../images/session-app-virtual-en.webp)

In the app:

1. Press **Screen**, then **Virtual screen**.
2. Choose the **Frame rate**.
3. Under **The computer's monitors**, choose **As they are** or **Off**. With **Off**, windows open on the virtual screen, and the monitors come back when the session ends. A Mac does not have this choice.
4. Press **Open the virtual screen**.

On the web page, turn on **Virtual screen** in the same menu. **Frame rate and monitors** holds the other choices.

To go back, choose one of the real screens.

## Several people at once

Several people can be connected to one computer at the same time. Everyone can use the mouse and keyboard, so agree on who does what. Nobody is disconnected when another person joins.

People who watch the same screen share one picture. Its size and frame rate are those of the person who came first, and a slow connection of one person can lower the quality for all.

![The list of sessions](../images/session-app-sessions-en.webp)

To see who is connected, open **More** → **Sessions** in the app. On the web page open **More** → **Session settings…** → **Sessions**. The list shows each name, whether the person uses the app or a browser, the address, and since when.

Administrators, and the manager of the computer's group, can end another person's session with **End**. In the app press it twice. The web page asks you to confirm.

> **Note:** A computer reached through another type of connection, such as RDP or VNC, takes one person at a time. See [RustDesk, Sunshine, RDP and VNC](other-computers.md).

## See the connection details

Turn on **Connection details** in the **Picture** menu. A small list appears in the corner:

![The connection details over the picture](../images/session-app-details-en.webp)

| Line | What it means | What is good |
|---|---|---|
| **Ping** | How long a message takes to the computer and back. | Under 60 ms feels direct. Over 150 ms feels slow. |
| **FPS** | Pictures shown each second. | Close to the frame rate you chose. A still screen may show fewer. |
| **Bitrate** | How much data the picture uses now. | It rises when much moves. |
| **Codec** | How the picture is compressed. | Any. |
| **Encode** | The part of the remote computer that compresses the picture. | A graphics card is faster than software. |
| **Decode** | The part of your device that unpacks it, and the time it takes. | A few ms. |
| **Network** | The way the connection takes. | See below. |

**Network** shows one of these:

- **LAN**: both computers are on the same network. This is the fastest.
- **VPN**: through your VPN.
- **Internet**: straight between the two computers over the internet.
- **Relay**: through a server in between, because a direct way was not possible. It works, but can be slower.

The app adds **Packets lost**, **Late frames**, **Drawn by** or **Fallback** only when something is wrong. The web page also shows **Buffer**, and **Jitter** when the delay is uneven.

## What the person at the computer sees

The person sits in front of the same screen and sees all you do, unless you cover the screens.

- When you connect, a notification says **Someone is connected to this computer**.
- The Lunaris icon near the clock shows a dot. Its menu says who is connected, and has **Chat and send files…** and **Disconnect**.
- If you connected with an ID, a small window says **Being controlled**, with a **Disconnect** button. On the first visit it asks **Do you know this person?**. On Linux with Wayland this window does not appear; the icon and the notification do.
- If the computer is set to ask first, the person must accept before you see anything.

## End the session

Press **End the session** (the x at the end of the bar). Programs on the remote computer stay open. In the app you can also close the session's tab or window.

## If it does not work

| Problem | What to do |
|---|---|
| The bar is gone | Click the small tab at the edge of the picture where the bar was. |
| The picture is slow or unclear | Choose **Smooth** under **Picture** → **Picture quality**. More advice: [Picture, sound and stream settings](stream-settings.md). |
| There is no **Screen** button | The computer has only one screen and cannot make a virtual one. |
| **Sessions** has no **End** button | Only an administrator or the manager of the computer's group can end another session. |
| The connection is lost | The web page connects again by itself. If it does not, go back to the list and connect again. |

More help: [When something does not work](troubleshooting.md).
