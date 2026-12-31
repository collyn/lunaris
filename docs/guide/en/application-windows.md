# One application in its own window

You can open a single program of a remote computer instead of its whole screen. Its windows then stand on your desktop among your own.

This works in the Lunaris app, with computers of a server. It does not work with a computer you reached by its ID, nor with RustDesk, Sunshine, RDP and VNC computers.

## Open an application

1. On the computer's card, press the arrow (1) beside **Connect**.
2. Choose **Open an application…** (2).
3. Choose the application.

![The menu beside Connect with Open an application](../images/application-windows-menu-en.webp)

![The list of applications of a computer](../images/application-windows-list-en.webp)

1. The applications that administrators have put on the list. Lunaris starts the one you choose.
2. **Open there now**: windows that are open on the remote computer at this moment. Choose one to bring it over. The arrow in a circle looks again.
3. **Add** puts another program on the list. Only administrators see it.
4. **Manage applications** changes the list. Only administrators can change it.

### From the web page

The web page has the same list: press the arrow beside **Connect** and choose **Open an application…**. In the **Simple** view, open the menu with the three dots and choose **Open an application**.

![The applications on the web page](../images/application-windows-web-en.webp)

The application itself always opens in the Lunaris app, so the app must be installed on your computer. See [Install, update, remove](install.md).

## Work with the window

- Move it, make it larger or smaller, or maximise it, like any other window. The window on the remote computer takes the same size.
- Dialogs and further windows of the program open as windows of their own.
- Closing the window closes the program's window on the remote computer. If the program asks whether to save, answer it. If it does not close, close the window a second time: it then goes away here in any case.
- F11 shows it full screen.
- There is no bar at the top as in a normal session.

When a game or a video in the program takes the whole screen, Lunaris shows that whole screen. Afterwards the window comes back.

Picture and sound settings you change for application windows are remembered separately from those of whole screens.

## Put a program on the list

You need to be an administrator.

1. Open the list of applications and press **Add**.
2. Choose a program under **Open now** or **Installed**. **Find a program…** searches in both.

![Adding a program of the remote computer](../images/application-windows-add-en.webp)

It is on the list at once, for everyone who may use this computer. A list can hold 100 applications.

If the program is not there, press **Not in the list? Type its path** and fill in the form below. On the web page it is **Type its path**, in the settings of the computer under **Applications**.

## Change or remove an application

1. Open the list and press **Manage applications**.
2. Press the pencil to change an application, or the bin to remove it from the list. The program itself stays installed.
3. After a change, press **Save**.

![The form of an application](../images/application-windows-edit-en.webp)

| Field | What to enter |
|---|---|
| **Name** | The name people see. |
| **Program** | Where the program is on the remote computer. |
| **Arguments** | Words given to the program when it starts, for example a file to open. Usually empty. |
| **Start in** | The folder the program starts in. Usually empty. |
| **Other programs** | Needed for launchers only: some programs start a second program and that one shows the window. Enter its file name here. Put commas between several. |

On the web page, **Manage applications** opens the settings of the computer. Nothing changes there until you press **Save applications**. **Undo changes** goes back.

## Which computers it works with

| The remote computer | What it needs |
|---|---|
| Windows | Nothing more. |
| Mac | Lunaris must have the permission **Accessibility** in the system settings of the Mac. |
| Linux with KDE Plasma | Nothing more. |
| Linux with GNOME | The Lunaris extension. It is installed with Lunaris. After the first installation it may be necessary to sign out and in again once. |
| Another Linux desktop | It must run on X11. |

## If it does not work

- **Open an application… is not in the menu.** The computer is offline, or it is of another type (RustDesk, Sunshine, RDP, VNC).
- **"Applications open on their own from Windows, macOS and Linux computers…"** The desktop of that computer cannot do it, or on a Mac the permission is missing. See the table above.
- **"No applications yet."** An administrator has not added any. You can still open what is under **Open there now**.
- **The program starts, but no window comes.** It is probably a launcher. Enter the program that shows the window under **Other programs**.
- **Nothing opens from the web page.** Install the Lunaris app, and allow the browser to open it when it asks.
