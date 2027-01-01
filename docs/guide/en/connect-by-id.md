# Connect by ID

Every computer with Lunaris has an ID of 12 digits. With the ID and the password you control it from anywhere, without an account and without a server.

## Let a computer be controlled

On the computer you want to control:

1. Open Lunaris and turn on **Allow control** (1). It is off until you do.
2. Wait for **Ready for connections**.
3. Tell the other person the ID and the password.

![The ID, the password and their buttons](../images/connect-by-id-on-en.webp)

| | |
|---|---|
| 1 | Turns control by ID on and off. |
| 2 | Copies the ID. |
| 3 | Copies the password. |
| 4 | Shows the password for half a minute. |
| 5 | More: copy both at once, a new password, a password of your own, who can connect. |

![The menu with More](../images/connect-by-id-menu-en.webp)

**Copy the ID and the password** gives a short text that you can paste into a message.

While the switch is off, nobody can connect by ID. You can still control others.

![Allow control is off](../images/connect-by-id-off-en.webp)

## Connect from the app

1. Open the page **Connect**. Type the ID beside **Quick connect** (1) and press **Connect** (2). Spaces do not matter.

   ![The box for the ID and the computers used before](../images/connect-by-id-app-en.webp)

2. Type the password and press **Connect**.

   ![The question for the password](../images/connect-by-id-password-en.webp)

The computer opens in a tab. See [Controlling a computer](session.md) for everything you can do there.

The globe (3) opens Lunadesk's page in your browser instead, with the ID filled in.

## Connect from a browser

Nothing to install, on a phone or tablet too:

1. Open [lunadesk.net/remote](https://lunadesk.net/remote).
2. Type the ID (1) and the password (2) and press **Connect** (3).

![Quick remote on lunadesk.net](../images/connect-by-id-web-en.webp)

The browser remembers the IDs you used under **Recent**, never the passwords. **Forget** clears them.

The browser gives you the picture, the sound, the mouse, the keyboard and copied text. To send files, use the app.

## Remember and name computers

A computer you connected to stays in the list **Computers**. Press **Connect** on its card the next time.

- **Password:** tick **Remember the password on this computer** when you type it. It is kept in your system's own store of passwords. If it is changed on the other computer, Lunaris asks again.
- **Name:** open the menu **⋮** of the card, choose **Name…** and type a name.
- **Remove:** choose **Remove from the list** in the same menu. The name and the remembered password go too.

![The menu of a computer in the list](../images/connect-by-id-list-en.webp)

More about the list: [Your computers](computers.md).

## Change the password

Open the menu **⋮** beside **Allow control** on the computer that is controlled.

- **New password** makes a new one at once.
- **Choose the password** takes one of your own: at least 12 characters, hard to guess, without the ID, the computer's name or your name. Good for a computer nobody sits at.

![Choosing a password](../images/connect-by-id-choose-en.webp)

The old password stops working, and whoever is connected by ID is disconnected within seconds.

## Who may connect

Open **This computer** → **Control by ID**.

![Who may connect](../images/connect-by-id-who-en.webp)

**Anyone with the password** (1) is on at first: the password alone decides. Turn it off to let in only Lunadesk accounts that you allow. They need the password as well.

To allow an account:

1. Press **Allow an account** (2). A page of Lunadesk opens in your browser.
2. Sign in with the account that is to connect and press **Allow**. The link works once, for 10 minutes.

   ![Allowing an account on Lunadesk](../images/connect-by-id-allow-account-en.webp)

**Remove** (3) takes an account off again.

> **Note:** An account connects from the browser, signed in to Lunadesk. The app connects without an account, so a computer that lets in accounts only refuses it.

## Someone you do not know

When someone connects for the first time, the computer asks **Do you know this person?** The person is already in at that moment.

- **I know them** closes the question. It is not asked again about this person.
- **Disconnect and block** ends the session and never lets this app or browser in again.

To let someone in again, press **Unblock** (4) on the page **This computer**. If the wrong person has your password, also make a new one.

## How safe it is

- **The password never goes to Lunadesk.** The two computers check it between themselves in a way that Lunadesk cannot read or try out.
- **Everything is encrypted.** Lunadesk helps the two computers find each other and passes on sealed messages for that, and the lines of the chat. It cannot read them.
- **Picture, sound, mouse, keys and files go straight from one computer to the other,** not through Lunadesk. If the two cannot reach each other directly, no session comes about.
- **Guessing is stopped.** After a few wrong passwords, whoever tried must wait 15 minutes, and longer each time.
- **You see who is there.** While someone is connected, a bar on the screen says **Being controlled**, with a **Disconnect** button.
- **One person at a time** can connect by ID. A session ends by itself after 30 minutes in which the other person does nothing.

> **Warning:** A bank, the police or a phone company never asks to control your computer. If someone calls you and asks for your ID and password, hang up.

## If it does not work

| What you see | What to do |
|---|---|
| **That computer cannot be reached: it is off, or it does not accept connections now.** | Turn that computer on, check its internet connection, and that **Allow control** is on. A computer that sleeps cannot be reached. |
| **Wrong password.** | Look at the password on the other computer again. It may have been changed. |
| **Too many wrong passwords. Try again later.** | Wait 15 minutes. |
| **Someone else is connecting to that computer now. Try again in a moment.** | Someone else is connected by ID. Wait until they are done. |
| **That computer lets in Lunadesk accounts only, or its Lunaris is too old. Update Lunaris there.** | Turn on **Anyone with the password** there, or connect from the browser with an allowed account. Otherwise update Lunaris there. |
| **This ID shows another computer than before.** | If Lunaris was installed anew there, remove the computer from the list and connect again. If not, do not connect: ask the person there first. |
| **Lunadesk cannot be reached. Check the internet connection.** | Check the internet connection of the computer in front of you. |
| Connecting takes long and no picture comes | The two networks do not let the computers reach each other directly. This happens on mobile data and in some companies. Try another network on one side. |

In the browser, **Advanced network (a relay of your own)** (4) helps with the last one, if you have a TURN server. A [server of your own](server-setup.md) with [remote access](remote-access.md) is another way.

## Technical details

The same from a terminal, on the computer that is controlled: `lunaris-agent id --help`. More commands: [Installing the agent](https://github.com/collyn/lunaris/blob/main/docs/agent.md).
