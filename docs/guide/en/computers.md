# Your computers

The list of computers is where you start a session. The app shows it on its **Connect** page, and a server's web page shows it as soon as you sign in.

## Connect to a computer

1. Open the app. The computers are under **Computers**. Those of your company or your own server appear after you [sign in to it](sign-in.md).
2. Find the computer. A green dot and **Online** mean that it can be reached now.
3. Press **Connect**, or double-click its card.

![The list of computers in the app](../images/computers-app-list-en.webp)

1. Search by name, address or ID.
2. All computers, your favourites, or the ones you used last.
3. **Filter and sort**.
4. Cards (**Grid**) or lines (**List**).
5. **Add computer** (administrators only). See [Add computers](add-computers.md).
6. **Refresh**. While you look at it, the list also refreshes by itself every 10 seconds.
7. **Sign out** of the server.

Computers you reached [by their ID](connect-by-id.md) are in the same list, without any sign-in. The app does not know beforehand whether they are on, so they show no **Online** or **Offline**.

## What is on a card

![The cards of two computers, one of them off](../images/computers-app-card-en.webp)

1. The last picture you saw of its screen. Rest the pointer on it to see it larger. A computer you have not opened yet shows the logo of its system.
2. The star makes it a favourite.
3. **More**: everything else you can do with it.
4. **Connect**. While the computer is open, the button says **Show window** and brings its window or tab forward.
5. **Other ways to connect**.
6. **Files**: send and receive files without opening the screen. See [Files and clipboard](files.md).
7. **Wake**: turn on a computer that is off.

The pictures are in the app only. They are kept on your computer, and you can turn them off in the [app settings](app-settings.md). Signing out deletes those of the server's computers.

## Find a computer

- **Search:** type a part of the name, address or ID. Accents do not matter. When one computer is left, Enter opens it. In the app you can start typing anywhere on the list.
- **Favourites:** press the star of a computer, then **Favourites**. The usual order puts favourites first.
- **Recent:** the computers you connected to, the last one first.
- **Type:** when the list has several types (Lunaris, by ID, RustDesk, Sunshine, RDP, VNC), a row of buttons shows one type at a time.
- **State and order:** in the app, press **Filter and sort**. On the web page, use the two lists beside the search.

![Lines instead of cards, with the filter menu open](../images/computers-app-lines-en.webp)

| Option | What it does |
|---|---|
| **Online and offline**, **Online only**, **Offline only** | Which computers are shown |
| **Favourites first** | The usual order |
| **Name** (web page: **By name**) | By name |
| **Status** (web page: **By status**) | Those that are on come first |
| **Last connected** | The one used last comes first |

> **Note:** favourites and recent computers are kept on the device you use, for each account. The app and each browser have their own.

## Other ways to connect

Press the arrow beside **Connect**.

![The menu of the arrow beside Connect](../images/computers-app-ways-en.webp)

| In the app | What it does |
|---|---|
| **Open in the browser** | Opens the computer on the web page. You may have to sign in there |
| **Open an application…** | One program of that computer, in windows of its own. See [One application in its own window](application-windows.md) |
| **Connect by ID** | Goes through Lunadesk with the computer's password. Shown when you used this computer by its ID before |

On the web page, the arrow offers **Open in the Lunaris app**, **Open an application…** and, when there are several, each way to reach the computer. To choose between tabs and windows in the app, see [Tabs and windows](tabs-and-windows.md).

## The menu of a computer

In the app, press the three dots on the card.

![The menu of a computer, as an administrator sees it](../images/computers-app-menu-en.webp)

| Item | What it does | Who sees it |
|---|---|---|
| **Send and receive files** | Opens the files of both computers | Everyone |
| **Stream settings…** | Picture and sound for this computer only. See [Picture, sound and stream settings](stream-settings.md) | Everyone |
| **Computer settings…** | Settings kept on that computer | Administrators |
| **Rename…** | Another name in the list | Administrators |
| **Edit address and password…** | For a computer added by its address | Administrators |
| **Agent and updates…** or **Update the agent…** | The version of Lunaris there, and its update | Administrators |
| **Install the game mouse…** | For games that refuse an ordinary remote mouse. Windows only | Administrators |
| **Restart…** | Restarts it. See [Look after computers from afar](manage-computers.md) | Administrators |
| **Reset its key…** | After the computer was reinstalled and is refused | Administrators |
| **Remove from the server…** | Takes it off the list | Administrators |

A menu only has the items that fit the computer. One you reach by its ID has **Open in the browser**, **Stream settings…**, **Name…** and **Remove from the list**.

The menu on the web page also has **Check the connection** and, for administrators, **Invite someone (a link)**. See [Invite someone with a link](invites.md).

## Wake a computer that is off

1. Press **Wake** on its card. On the web page the button is **Wake up**.
2. Wait. It can take a minute until it is **Online**.
3. Press **Connect**.

The button is there when the server knows the computer's network card, which it learns when the computer connects. Wake-on-LAN must also be turned on in that computer: in its firmware (BIOS) and for its network card. A computer on Wi-Fi seldom wakes.

## Rename a computer

Only an administrator can rename a computer of a server. Everyone who uses the server then sees the new name.

1. Choose **Rename…** in the computer's menu. On the web page it is **Rename**, or the pencil beside the name.
2. Type the name and press **Save**. Leave it empty to go back to the name the computer has itself.

For a computer reached by its ID, choose **Name…**. Only you see that name.

## The list on the web page

![The list of computers on the web page](../images/computers-web-list-en.webp)

1. Search.
2. The types of computer.
3. All, favourites or recent.
4. Online, offline or both.
5. The order.
6. Cards or lines.
7. **Simple** or **Advanced**.

### One card, several ways to connect

A computer can be reachable in several ways, for example with Lunaris and with RustDesk. The web page shows it as one card with a button for each way. Press a way to choose it, then **Connect**. The page remembers your choice.

![One computer with three ways to connect](../images/computers-web-ways-en.webp)

The app shows each way as a computer of its own. An administrator decides on the web page which entries are one computer. See [RustDesk, Sunshine, RDP and VNC](other-computers.md).

### Simple and Advanced

The switch at the top of the page changes how much you see. **Simple** leaves only **Connect** on a card, and everything else moves into the menu with the three dots. **Advanced** shows addresses, ways to connect, the arrow and **Files** on the card.

![A card and its menu in the Simple view](../images/computers-web-simple-en.webp)

Administrators start with **Advanced**, everyone else with **Simple**. Your choice is kept in this browser.

## If it does not work

| What you see | What to do |
|---|---|
| The list is empty after signing in | Ask an administrator to give you access to the computers. See [Users, groups and rights](users-and-groups.md) |
| **No computer matches** | Clear the search, and check the type and **Online only** or **Offline only** |
| A computer stays **Offline** | It is off, asleep, without a network, or Lunaris is not running on it |
| No **Wake** on a computer that is off | Its network card is not known yet. Turn it on once so that it connects to the server |
