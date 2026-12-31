# Open sessions and the log

See who is connected to a computer, end a session, and look up later who did what. Sign-ins and the log are for administrators, on the server's web page.

## See who is connected to a computer

On the web page, during a session on that computer:

1. Open **More** in the bar, then **Session settings…**.
2. Choose **Sessions**.

![The sessions on a computer, on the web page](../images/sessions-and-log-sessions-en.webp)

In the app, open the **More** menu of the bar and choose **Sessions**.

![The sessions on a computer, in the app](../images/sessions-and-log-app-sessions-en.webp)

Everyone connected to the computer sees the names. Only administrators and the manager of the computer's group see the addresses and can end the session of someone else.

## End a session

- On the web page, press **End** next to the person and confirm.
- In the app, press **End** twice.

The person reads **The computer's manager or an administrator ended this session.** They can connect again. To keep them out, take them out of the group or disable the account: see [Users, groups and rights](users-and-groups.md).

At the computer itself, open the Lunaris app there: **This computer**, **Connected now**, **Disconnect**. See [This computer: who may connect](this-computer.md).

## See where people are signed in

1. Open **Administration**, then **Users**.
2. Scroll down to **Sign-in sessions**.
3. To see one person only, choose the account instead of **All accounts**.

![Where each account is signed in](../images/sessions-and-log-sign-ins-en.webp)

**New device** marks a browser or place that was new for the account. **Sign out** signs that device out at once and ends its sessions.

## Look something up in the log

1. Open **Administration**, then **Access log**.
2. Narrow the list with the filters.
3. Press **Show older** at the end of the list for more.

![The access log: 1 what, 2 who, 3 which computer, 4 when, 5 export](../images/sessions-and-log-log-en.webp)

| Filter | What you choose |
|---|---|
| **Show** (1) | **Everything**, **Sessions and files**, **Sign-ins**, **Failed sign-ins** or **Changes by administrators** |
| **User** (2) | One person or everyone |
| **Computer** (3) | One computer or all |
| **Period** (4) | **Last 24 hours**, **Last 7 days**, **Last 30 days** or **All kept** |

**Export CSV** (5) saves the list as a file that Excel and similar programs open.

Many failed sign-ins in a row from an address you do not know mean that somebody is guessing passwords. [Two-step sign-in](account-security.md) protects against that.

## What is in the log and what is not

- In it: sign-ins, sessions and how long they lasted, file transfers, invitation links, and what administrators changed.
- Never in it: chat messages and the clipboard.
- Not in it: connections that do not go through this server, that is direct connections on the local network and connections by ID.

## How long the log is kept

At the end of the page, set the number of days at **Keep the log for** and press **Save**. The default is 180 days; 1 to 3650 are possible. Older entries are removed automatically.

![How long the log is kept](../images/sessions-and-log-keep-en.webp)
