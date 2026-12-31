# Invite someone with a link

Let someone without an account see or control one computer for a short time. They only need the link and a browser. Only administrators can make links, on the server's web page.

## Make a link

1. In the list of computers, press the **⋯** button of the computer (1), then **Invite someone (a link)** (2).

   ![The menu of a computer: 1 the button, 2 invite someone](../images/invites-menu-en.webp)

2. Choose how the link works (see the table below) and press **Make the link**.

   ![The choices for a link](../images/invites-dialog-en.webp)

3. Press **Copy** (1) and send the link to the person.

   ![The new link: 1 copy, 2 revoke](../images/invites-link-en.webp)

> **Warning:** Whoever has the link can use it. Send it only to the person you invite. It is shown once: if it is lost, make another.

| Choice | What it does |
|---|---|
| **For whom (optional)** (1) | A note for you, so that you recognise the link later |
| **Works for** (2) | 15 minutes, 1 hour, 8 hours or 24 hours. The guest is cut off when the time is over |
| **How many people** (3) | How many people may open the link, from 1 to 20 |
| **They may control it (mouse and keyboard); otherwise they only watch** (4) | Off: the guest only looks. Turn it on when they should work on the computer |
| **The person at the computer accepts them first** (5) | On: someone at the computer has to say yes. Turn it off only when nobody is there and you trust the guest |

## What the guest does

1. They open the link in a browser, on a computer, a phone or a tablet. Nothing is installed.
2. They type their name and press **Join**.

   ![The guest types a name](../images/invites-guest-name-en.webp)

3. They wait until the person at the computer accepts, if you left that on.
4. They see the computer. With control allowed, they can use the mouse and keyboard and the chat.

   ![What the guest sees](../images/invites-guest-en.webp)

A guest cannot send or get files and cannot restart the computer. They see no other computer of yours.

## What the person at the computer sees

A question appears with the name the guest typed. It says whether the guest may control the computer or only watch, and who made the link. They press **Accept** or **Decline**. Without an answer in 30 seconds, the guest is refused.

![The question at the computer](../images/invites-question-en.webp)

## End it

A link stops by itself when its time is over. To stop it earlier:

1. Open **Invite someone (a link)** for the same computer again.
2. Under **Running links**, press **Revoke**.

The guest's session ends at once and the link no longer works. The guest then reads **The session has ended**.

Links that were made, opened and revoked are written in the [access log](sessions-and-log.md).

## If it does not work

- **Invite someone (a link) is not in the menu.** You are not an administrator, Lunaris on that computer is too old, or the computer was added by its address. Links work only for computers that joined the server.
- **The guest cannot open the page.** The link leads to your server's address. From outside your network, the server must be reachable: see [Reach it from outside](remote-access.md).
- **The guest is always refused.** Nobody answered at the computer. Someone must be signed in there with Lunaris running. Or make a link with the question turned off.
- **You want to help someone who has no server.** Use the ID instead: [Connect by ID](connect-by-id.md).
