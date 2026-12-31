# Files and clipboard

You can send files to a remote computer, take files from it, and copy text on one computer and paste it on the other.

## Send a file while you control a computer

1. Drag the file from your computer onto the picture of the remote computer, and drop it there.
2. The chat opens and names the file. When it is there, it lies in the **Downloads** folder of the remote computer, in the folder **Lunaris**.

To choose the folder yourself, or to take files from the remote computer, press **Send files** (2) in the bar. The file manager opens.

![The bar at the top of a session, with Chat and Send files](../images/files-session-en.webp)

You can also send a file from the chat (1): see [Chat](chat.md).

## Open the files of a computer without its screen

You do not need to control a computer to reach its files. This works for the computers of a server.

![A computer's card with the Files button and the menu](../images/files-card-en.webp)

- Press **Files** (1) on the computer's card.
- Or open the menu with the three dots (2) and choose **Send and receive files**.

On the web page the **Files** button is there in the **Advanced** view. In the **Simple** view use the menu.

## The file manager in the app

![The file manager in the app: two computers side by side and the transfers below](../images/files-manager-en.webp)

| | Part | What it does |
|---|---|---|
| 1 | **This computer** | The files of the computer you sit at. |
| 2 | The other computer's name | The files of the remote computer. |
| 3 | **Upload** and **Download** | Send what you selected to the other side. It goes into the folder that is open there. |
| 4 | **New folder**, **Rename**, **Delete** | Work on this side. Each side has its own buttons. |
| 5 | **Transfers** | What is being sent, how fast, and what is waiting. The cross stops a file. |

- Double-click a folder to open it. The arrow goes one folder up. **Places** has the usual folders and drives.
- Hold Ctrl or Shift to select several files. Folders are sent with everything in them.
- **Rename** works when exactly one file or folder is selected.
- **Hidden files** also shows files that the system normally hides.

> **Warning:** Files deleted on the remote computer cannot be brought back. Lunaris asks before it deletes.

### Drag files across

Drag files from one side and drop them on the other. Drop them on a folder to put them inside it. Press Esc to stop dragging.

![A file dragged from this computer onto a folder of the remote computer](../images/files-drag-en.webp)

You can also drag files from your system's own file manager onto the remote side.

### While files are sent

Files are sent one after another. You can close the file manager and go on working: the transfers continue. **Clear finished** empties the list of what is done.

## The file manager on the web page

A browser may not look through your own files, so the web page shows only the remote computer.

![The file manager on the web page](../images/files-web-en.webp)

1. Usual folders of the remote computer.
2. The folder that is open. You can type a path here.
3. **Upload files** and **Upload folder** send from your computer. **Download** takes what you selected. You can also drop files and folders on the list.
4. **Transfers** shows what is being sent.

Chrome, Edge and similar browsers ask where to save a download. Other browsers put it in their downloads folder, each file by itself.

> **Note:** On the web page, keep the file manager open until everything is done. Closing it stops the transfers.

## When a file is already there

- The same file is skipped: **Already there (same file)**.
- A different file with the same name is kept. The new one gets another name.
- A transfer that was cut off goes on where it stopped when you send the file again. On the web page this is so for uploads.

There is no limit on the size of a file.

## Copy and paste text

Copy text on one computer and paste it on the other, as usual. It works in both directions. Only text is shared, up to 1 MB. To move a picture or a file, send it as a file.

On the web page, click the picture first, then paste with Ctrl+V.

To stop sharing the clipboard, turn off **Sync clipboard**:

- in the app: **Settings**, or the settings of the session,
- on the web page: the stream settings, under **Clipboard & files**.

The settings of a session also have **File transfer**. Turned off, nothing is sent by mistake when you drop a file on the picture. See [Picture, sound and stream settings](stream-settings.md).

## Files and clipboard by ID

In the Lunaris app, files and text also work with a computer you reached by its ID. Use the bar of the session. The web page does not send files by ID.

The person at the other computer decides. In the app there, on the page **This computer**:

![The switches Clipboard text and Send and get files on the page This computer](../images/files-switches-en.webp)

| Switch | What it does | It applies |
|---|---|---|
| **Clipboard text** | Text can be copied and pasted between the two computers. | from the next session |
| **Send and get files** | Someone who controls this computer can send files to it and take files from it. | at once |

Both are on at first. Turn them off if you only want to show or share your screen.

## What a computer of a server allows

Administrators decide for each computer, under **Computer settings**, **Clipboard & files**:

| Setting | What it does |
|---|---|
| **Allow clipboard** | Text can be copied between the computers. |
| **Allow file transfer** | Files can be sent and taken. |
| **File access** | **Home folder**: only the folder of the user there (this is the setting at first). **Whole disk**: everything that user may open. |

See [Look after computers from afar](manage-computers.md).

## If it does not work

- **There is no Send files button.** The computer does not allow files. By ID, ask the person there to turn on **Send and get files**. RDP, VNC and Sunshine computers have no file transfer: see [RustDesk, Sunshine, RDP and VNC](other-computers.md).
- **"File transfer is turned off in the session settings"** (app) or **"File transfer is turned off in Settings"** (web page). Turn on **File transfer** in the settings of the session.
- **You cannot leave the user's folder.** **File access** is set to **Home folder**.
- **Copied text does not arrive.** Check **Sync clipboard**, and that it is text of less than 1 MB. When the web page is opened with an address that starts with `http://`, text copied on the remote computer arrives at your next click or key press.
- **You are a guest with an invite link.** Guests cannot send or take files.
