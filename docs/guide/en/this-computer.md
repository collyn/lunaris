# This computer: who may connect

The page **This computer** of the app is about the computer you sit at: who is connected, who may connect, its server and its updates.

## The quick switch

The panel at the left has the most important things: the switch **Allow control**, the ID and the password. Its buttons are explained in [Connect by ID](connect-by-id.md#let-a-computer-be-controlled). In a small window it is on the page **Connect** instead.

If this computer is on a server, the panel also says that the server's people can connect. **Also let people in by ID** turns on the ID as well.

![The panel of a computer on a server](../images/this-computer-panel-server-en.webp)

## The page

![The page This computer](../images/this-computer-page-en.webp)

1. **Connected now**: who is here at the moment.
2. **Control by ID**: who may connect with the ID, and what they may do.
3. **Lunaris server**: the server this computer belongs to.
4. **Server on this computer**: a server that runs here.
5. **Lunaris**: version, updates, start.

> **Note:** On Windows, an administrator is asked for when you change something here.

## Connected now

![Two people are connected](../images/this-computer-people-en.webp)

Everyone who is connected, by ID or through a server, and for how long. **Disconnect** ends that person's session. They can connect again; to keep someone out, make a new password or [block them](connect-by-id.md#someone-you-do-not-know).

## Control by ID

![All switches of Control by ID](../images/this-computer-by-id-en.webp)

| | Setting | What it does | When to change it |
|---|---|---|---|
| 1 | The switch at the top | Lets people in by ID, or not. It does not change who gets in through a server. | Turn it off when you do not need it. |
| 2 | **Password**: **Choose…**, **New password** | A password of your own, or a new one made by Lunaris. The old one stops working. | When someone knows it who should not. |
| 3 | **Anyone with the password** | On: the password is enough. Off: only the Lunadesk accounts you allowed, with the password. | Turn it off for more safety, if you connect from a browser with an account. |
| 4 | **Clipboard text** | Text copied on one computer can be pasted on the other. | Turn it off if you copy secret things. Counts from the next session. |
| 5 | **Send and get files** | The other person can send files here and take files from here. | Turn it off if they only need to see and click. |
| 6 | **Ask about new people** | Shows **Do you know this person?** here when someone connects for the first time. | Turn it off if nobody sits at this computer. Counts from the next session. |
| 7 | **Lunadesk accounts** | **Allow an account** adds one, **Remove** takes it off: [how it works](connect-by-id.md#who-may-connect). | When **Anyone with the password** is off. |
| 8 | **Blocked** | People you blocked. **Unblock** lets them connect again. Shown only when there are some. | |

## Lunaris server

A server of your own keeps the list of several computers and the accounts of the people who may use them. You do not need one to connect by ID.

### Add this computer to a server

1. Press **Add to a server**.
2. Type the server's address, and the name and password of an administrator of the server. If the account has two-step sign-in, its code is asked for too.
3. Press **Connect**.

![Adding this computer to a server](../images/this-computer-join-en.webp)

Without an administrator's password: press **Use a join code** and paste the code that **Add computer** shows on the server's web page. See [Add computers](add-computers.md).

### When it is on a server

![A computer on a server, with its address at Lunadesk](../images/this-computer-server-en.webp)

- The card says whether the computer is **Connected** to the server. **Open web page** opens the server.
- **Address from anywhere (Lunadesk)** is the server's address from outside. You see it only if [remote access](remote-access.md) is on and you are signed in to this server in the app as an administrator. **Copy address** copies it, and a phone can open it with the QR code.
- **Use another server** moves this computer to another server.
- **Leave server** takes this computer off the server's list. Its people can no longer connect to it through the server. Your other settings stay.

## Server on this computer

Here you set up a server on this computer and turn it on and off.

![A server runs on this computer](../images/this-computer-own-server-en.webp)

- **Set up a server here** installs the server that came with the **Full** file. If there is no such button, **Get the server** leads to the download. The steps: [Set up a server](server-setup.md).
- **Open web page** opens the server's page.
- The switch turns the server off after a question. Everyone who is connected through it is cut off, and it stays off after a restart. Accounts, computers and settings are kept.

## Version, start and restart

![Version, start and restart](../images/this-computer-lunaris-en.webp)

1. **Check for updates** looks for a newer version. When there is one, the button is **Update now**: see [Update](install.md#update).
2. **Start with the computer**: this computer can be reached after a restart without opening Lunaris. Turn it off if you want to decide each time. On a Mac and on most Linux computers sharing starts when you log in; on Windows already before that.
3. **Restart sharing**: press **Restart** if this computer cannot be reached although all is turned on. Open sessions end. The computer itself does not restart.

## Turn everything off

The switch in **Control by ID** is about the ID only. To keep out everyone, the server's people too:

1. Turn off **Allow control** in the panel at the left.
2. If the computer can be reached in other ways too, Lunaris asks first. Press **Turn off**.

   ![The question before everything is turned off](../images/this-computer-turn-off-en.webp)

Open sessions end. The page now says **Control of this computer is off**. Your settings stay as they are.

![Control of this computer is off](../images/this-computer-all-off-en.webp)

> **Warning:** You cannot turn it on again from elsewhere. Only someone at this computer can, with **Turn on**.

## On a Mac: permissions

A Mac shows this card until macOS allows Lunaris to share it:

![What macOS does not allow yet](../images/this-computer-mac-en.webp)

Press **Open System Settings** and turn on **Lunaris** in the list. The steps: [Mac: allow the screen, the mouse and the keyboard](install.md#mac-allow-the-screen-the-mouse-and-the-keyboard).

## If it does not work

- **Nobody can connect to this computer now:** the part of Lunaris that shares this computer does not run. Press **Turn on sharing**.
- **Connecting to Lunadesk…** does not go away: check the internet connection, then press **Restart** beside **Restart sharing**.
- More: [When something does not work](troubleshooting.md).

## Technical details

All of this can be done from a terminal: `lunaris-agent status`, `lunaris-agent id --help`, `lunaris-agent set --help`. See [Command line](command-line.md).
