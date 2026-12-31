# Add computers

Put a computer on your server's list, so that you and the people you choose can use it. Only administrators can add computers.

## Add a computer with a link

1. On the server's web page, under **Devices**, press **Add computer**.

   ![The window Add computer on the web page](../images/add-computers-web-private-en.webp)

2. Say where the computer is: **Private** (1) or **Public** (2), see below.
3. Press **Copy** (3). Open the link **on the computer you want to add**, or send it to the person there.
4. On that computer, follow the page the link opens.
5. Watch the line **Waiting for the new computer…** (4): it changes to **Added:** and the name of the computer.

The link adds one computer and works for 24 hours.

> **Warning:** whoever has the link can add a computer to your server. Send it only to the person it is for.

### Private or Public?

| Choice | When | What to know |
|---|---|---|
| **Private** | The computer is on the same network as the server: the same Wi-Fi, office or VPN. | The browser there may warn about the certificate, because the server made it itself. Choose **Advanced**, then continue. |
| **Public** | The computer is somewhere else. | Needs [remote access](remote-access.md). If it is off, the button **Turn on remote access** is shown here. |

![The link for a computer somewhere else](../images/add-computers-web-public-en.webp)

With several addresses to choose from, **Address of the server on that computer's network** picks the one that the other computer can reach.

## On the other computer

The page shows the steps for the system it is opened on. Open it on the computer itself, not on a phone.

![The page the link opens on Windows](../images/add-computers-link-windows-en.webp)

**Windows**

1. Press **Download Lunaris Agent** and open the downloaded file.
2. Answer **Yes** when Windows asks, then **Next** until **Finish**. If Windows says it protected your PC: **More info**, then **Run anyway**.

The computer joins by itself: the file already knows your server.

**Mac**

1. Download Lunaris: one button is for Macs with an Apple chip, the other for Intel.
2. Open the file and move Lunaris to Applications.
3. Copy the join code from the page, and [use it in Lunaris](#with-a-join-code).
4. macOS asks for permission to record the screen and to control the computer. Allow both, or nobody can see or use it.

**Linux**

1. Download the `.deb` file (Ubuntu, Mint, Debian) or the AppImage, and install it.
2. Copy the join code from the page, and [use it in Lunaris](#with-a-join-code).

## In the app

Signed in as an administrator, press **+** (**Add computer**) above the list. The window works like the one on the web page.

![Add computer in the app](../images/add-computers-app-form-en.webp)

1. **Private:** the same network or VPN as the server.
2. **Public:** anywhere else.
3. **Copy** the link.
4. **It has Lunaris already? Add it by its address**, see [below](#by-its-address).

Other kinds of computers are at the left: [RustDesk, Sunshine, RDP and VNC](other-computers.md).

## With a join code

For a computer that has Lunaris already.

1. On the web page: **Add computer → Other ways: several computers, install command, join code**. Copy the code under **The Lunaris agent is there already?** It starts with `LJ1.`
2. On the other computer open Lunaris → **This computer**, and press **Add to a server**.
3. Press **Use a join code**, paste it, and press **Connect**.

   ![Pasting the join code on the page This computer](../images/add-computers-app-join-code-en.webp)

Instead of a code you can also type the server's address and the name and password of an administrator there.

## Several computers, or a command

Open **Other ways: several computers, install command, join code**.

![The other ways to add a computer](../images/add-computers-web-other-ways-en.webp)

1. **Computers this link can add:** 1, 5, 10 or **No limit**. Another choice makes a new link.
2. **Run this on the computer to add:** one command for Linux, Windows or macOS that installs Lunaris and joins it. Useful for computers without a screen.
3. The join code.

The links and commands you gave out are listed under **Administration → Install tokens**. There you can **Extend** one, or **Revoke** it so that it no longer works. Computers that joined with it stay.

## By its address

The server can also call the computer, instead of the computer calling the server. This is for a computer the server reaches at a fixed address.

1. On that computer turn on direct access, and read its address and password:

   ```bash
   lunaris-agent set direct on
   lunaris-agent status --show-password
   ```

   Then start the agent again, see [Command line](command-line.md#start-the-agent-again).
2. In **Add computer** press **It has Lunaris already? Add it by its address**.
3. Fill in **Address** and **Password**, and press **Add**.

   ![Adding a computer by its address in the app](../images/add-computers-app-address-en.webp)

Without the password the person at that computer is asked to accept each connection. The computer then says **Accepted at the computer** in the list on the web page.

To change the address later: the **⋯** menu of the computer → **Edit address and password**.

## Ask before someone connects

A computer on your server lets in, without asking, everyone who may use it. If someone sits at it and should be asked first:

1. On the web page, open the **⋯** menu of the computer → **Computer settings**.
2. Set **Sessions through this server** to **Ask on the computer**.

Who may use which computer is set with groups: [Users, groups and rights](users-and-groups.md).

## Remove a computer

![The menu of a computer on the web page](../images/add-computers-web-menu-en.webp)

- **On the web page:** the **⋯** menu of the computer → **Delete** → **Remove**.
- **In the app:** the menu of the computer → **Remove from the server…**
- **At the computer itself:** Lunaris → **This computer → Leave server**.

Open sessions with it end. Lunaris stays installed there; to remove that too, see [Install, update, remove](install.md).

## If it does not work

- **This link no longer works.** It is older than 24 hours, was used already or was revoked. Make a new one with **Add computer**.
- **The link does not open on the other computer.** With **Private**, both must be on the same network. Otherwise use **Public**.
- **The link starts with localhost.** You opened the page on the server itself. Open it by the server's network address and make the link there.
- **The computer was reinstalled and stays offline.** Open its **⋯** menu → **Reset its key**: the server then accepts it again.
