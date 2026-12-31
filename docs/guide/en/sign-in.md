# Sign in to a server

Sign in when you or your company have a Lunaris server. Its computers then appear in your list, and you connect to them without typing their passwords. To [connect by ID](connect-by-id.md) you do not need to sign in.

## Sign in from the app

1. On the **Connect** page, press **Sign in to a server**.

   ![The button that signs in to a server](../images/sign-in-app-start-en.webp)

2. Fill in the form (the numbers are in the picture).

   ![The sign-in form of the app](../images/sign-in-app-form-en.webp)

3. The computers of the server appear under **Computers**.

The parts of the form:

1. **Server:** the address of your Lunaris web page, for example `192.168.1.10:8090`.
2. Your user name and your password.
3. **Sign in**.
4. **Use the browser:** sign in without typing your password here.
5. **Use a code:** approve the sign-in on another device.

The app stays signed in after you close it. A sign-in lasts 7 days, then you sign in again.

## The two-step code

If your account has two-step sign-in, the app asks for a code after the password. Type the 6-digit code from your authenticator app, or one of your recovery codes, and press **Verify**. To turn two-step sign-in on, see [Your account and two-step sign-in](account-security.md).

![The app asks for the two-step code](../images/sign-in-app-two-step-en.webp)

## Sign in with the browser

This is the quickest way when your browser is already signed in to the server.

1. Type the server's address and press **Use the browser**.
2. Your browser opens the server's page. If you are not signed in there, sign in.
3. Check that the page shows the same code as the app, then press **Approve** there.

![The app waits for the approval in the browser](../images/sign-in-app-browser-en.webp)

If the page did not open, press **Open the browser again**.

## Sign in with another device

**Use a code** shows a QR code and a code of 8 letters in the app. Approve it on a phone or computer that is signed in to the same server: see [Approve another device](#approve-another-device). A code is good for 5 minutes.

## Questions about the server

### Is this your server?

A server without a domain name usually has a certificate it made itself. The app cannot check such a certificate, so it asks you before it sends anything.

![The app asks whether to trust the server's certificate](../images/sign-in-app-certificate-en.webp)

1. Compare the fingerprint with the one your browser shows for the certificate of the server's web page, or ask the administrator.
2. If they are the same, press **Trust this server**. If not, press **Cancel**.

The app remembers this certificate. If the server shows another one later, you are asked again.

### This connection is not encrypted

You see this when the app found the server over plain HTTP only. Anyone on the network could then read your password and the session.

![The app warns that the connection is not encrypted](../images/sign-in-app-not-encrypted-en.webp)

Press **Sign in without encryption** only on a network you trust, such as your home. Otherwise press **Cancel** and type the server's `https://` address.

> **Warning:** if you type an address that starts with `http://` yourself, the app does not ask this question.

## Sign in on the web page

Open the server's address in a browser, type your user name and password, and press **Sign in**.

![The sign-in form of the web page](../images/sign-in-web-form-en.webp)

If your account has two-step sign-in, type the code from your authenticator app. Without your phone, press **Use a recovery code**.

### Sign in with a QR code

This helps on a device where typing a password is hard, or that is not yours.

1. On the sign-in page, press **Sign in with a QR code or a code**.
2. Scan the QR code with a phone that is signed in to the same server. Or type the code there, as described below.
3. Approve it on the phone. The page signs in by itself.

![The QR code on the sign-in page](../images/sign-in-web-code-en.webp)

### Approve another device

1. On the web page where you are signed in, press **Sign in another device** (1).

   ![The buttons at the top of the web page](../images/sign-in-web-top-en.webp)

2. Type the code the other device shows and press **Continue**. After scanning a QR code you do not need these two steps.
3. Check the code and the device, then press **Approve**. If you did not ask for this, press **Refuse**.

   ![The question before another device is signed in](../images/sign-in-web-approve-en.webp)

> **Warning:** the other device is then signed in as you. Approve only a device you are in front of, never a code someone sent you.

### New sign-in to your account

The web page tells you when someone signed in to your account from a browser and network it has not seen before. Press **It was me**, or **Not me: sign it out**.

## Sign out

- **In the app:** press **Sign out**, the last button in the row of **Computers**. The list then only has the computers you reach by ID.
- **On the web page:** press **Sign out** at the top right (2 in the picture above).

## If it does not work

| Message | What to do |
|---|---|
| **The server cannot be reached. Check the address and the network.** | Open the same address in a browser. If that fails too, the server is off or you are outside its network. See [Reach it from outside](remote-access.md) |
| **No Lunaris server answers at this address.** | Something else answers there. Check the address and the port |
| **This server has no account yet…** | Open its web page and [set it up](server-setup.md) first |
| **Wrong username or password.** | Check both. An administrator can give you a new password |
| **Wrong code.** | Wait for the next code, and check that the clock of your phone is right |
| **Too many attempts. Try again in a few minutes.** | Wait, then try again |
| **The code has expired.** | Press **Get a new code** |
| **Session ended. Sign in again.** | Your sign-in ended or was ended. Sign in again |

## Technical details

When you type an address without `https://`, the app tries HTTPS first and plain HTTP only after that. Without a port it tries the usual HTTPS port, then 8443 (HTTPS), 8090 (HTTP) and the usual HTTP port. More about the ports and certificates is in [docs/server.md](https://github.com/collyn/lunaris/blob/main/docs/server.md).
