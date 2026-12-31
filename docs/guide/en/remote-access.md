# Reach it from outside

At first your server opens only on its own network. Turn on remote access, and it gets a web address of its own that opens on your phone or any computer, anywhere.

## Turn on remote access

It takes about two minutes. There is nothing to install and nothing to change on the router. You need to be an administrator of the server, and you need an account at Lunadesk, the service that gives the address. You can make one on the way.

1. On the server's web page press **Turn on remote access**. If the box is not there: **Administration → Remote access → Turn on remote access, step by step**.

   ![The offer on the page with the computers](../images/remote-access-offer-en.webp)

2. Press **Start**.
3. Press **Open the Lunadesk page** (1). On a phone you can scan the square code shown beside it instead. Sign in there, or make an account.

   ![The code to compare](../images/remote-access-code-en.webp)

4. Lunadesk shows a code. Approve only if it is the same as the code on your server's page (2).
5. Go back to your server's page. It moves on by itself and shows your address.

   ![Remote access is on](../images/remote-access-done-en.webp)

6. Press **Turn on two-step sign-in** and follow the steps: at the new address your account needs it. See [Your account and two-step sign-in](account-security.md).

Now open the address anywhere, and sign in with your Lunaris account as usual. In the app, use it as the server's address: [Sign in to a server](sign-in.md).

## Your address and its settings

**Administration → Remote access** shows the state and the address.

![The page Remote access](../images/remote-access-page-en.webp)

| Part | What it does |
|---|---|
| **Show the address and the phone code** | Shows the address again, with a square code to open it on a phone. |
| **State** | **Connected** when the address works. **Connecting again…** needs nothing from you: the server keeps trying. |
| **Two-step sign-in** | Accounts without two-step sign-in cannot sign in at the public address. They turn it on from the server's own network first. **Do not require** switches this off; it is not recommended. |
| **Unlink** | Turns the address off at once. Computers and people on the server's network notice nothing. |

> **Note:** what goes through Lunadesk is the page and the messages that start a connection. The picture goes directly between the two computers.

## Other ways

| Way | Good for | What you do |
|---|---|---|
| Your own Cloudflare Tunnel | You have a domain at Cloudflare. | **Administration → Remote access → Your own Cloudflare Tunnel**, see below. |
| A VPN | Only your own devices need to get in. | Put both devices in the VPN and open the server by its address there. Nothing to set in Lunaris. |
| Opening ports on the router | You have a public address and know your router. | Forward the [ports](#ports-to-open), and use a real certificate: [HTTPS and certificates](server-settings.md#https-and-certificates). |

### Your own Cloudflare Tunnel

1. Install `cloudflared` on the server.
2. At Cloudflare make a tunnel, copy its token, and add a public hostname that points to `http://localhost:8090`.
3. On the page choose **My Cloudflare tunnel (token)**, paste the token and press **Save**.

**Quick tunnel** gives a random address for a try.

> **Warning:** anyone on the internet can then reach your sign-in page. Use strong passwords and two-step sign-in.

## Direct connections and relays

Lunaris always tries to connect the two computers directly: that is the fastest. Some networks do not allow it, for example mobile data or a strict office. The picture then needs a relay, a server in the middle that both can reach.

**Administration → TURN/STUN servers** lists the helpers for this:

![The page TURN/STUN servers](../images/remote-access-relays-en.webp)

- **Public STUN** tells a computer its public address, so that the two can find each other. Cloudflare's is on. It never carries the picture.
- **Built-in** is the relay in your own server. **Details** shows its ports and who is using it now.

The built-in relay helps from outside only when the outside can reach its ports. Remote access through Lunadesk does not open them. If people cannot connect from some networks, do one of these:

- open the relay's [ports](#ports-to-open) on your router and firewall;
- add a relay you rent or run elsewhere: **Add server**, fill in its address (it starts with `turn:` or `turns:`), the name and the password. Then press **Test**.

## Check the connection

Is it slow, or does it not connect? Let Lunaris measure it, on the web page, from the device you are using.

1. Open the **⋯** menu of the computer.
2. Choose **Check the connection**.

![The result of a connection check](../images/remote-access-check-en.webp)

| Line | Good to know |
|---|---|
| **Path** | Directly over the local network, a VPN or the internet, or through a relay. A relay is slower. |
| **Round trip** | Up to 40 ms is good. Over 100 ms the mouse feels slow. |
| **Lost** | Should be 0. Weak Wi-Fi is the usual reason for more. |
| **Video in this browser** | The kinds of video this browser can show. |

Nothing is shown or changed on the other computer. Below the lines the page says what you can do.

## If it does not work

- **The code expired.** Press **Try again** for a new one.
- **You cannot sign in at the new address, but at home you can.** Your account has no two-step sign-in yet. Turn it on at home.
- **The page opens, but the picture does not come.** Run **Check the connection** from there. If the two find no way to each other, a [relay](#direct-connections-and-relays) is missing.
- **Lunadesk no longer accepts this server.** The link was removed there, or another server took the address. Press **Link again**.

## Ports to open

Only needed when you open ports yourself.

| Port | Used for |
|---|---|
| TCP 8443 | the web page with HTTPS, and the computers |
| TCP 8090 | the web page without HTTPS; better not opened to the internet |
| UDP 3478 | the built-in relay |
| UDP 49160–49260 | the pictures it passes on |

On a cloud server that does not know its public address, set `LUNARIS_TURN_PUBLIC_IP`: see [the server's settings](https://github.com/collyn/lunaris/blob/main/docs/server.md#environment-variables).
