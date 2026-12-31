# Keyboard, mouse and gamepad

Click the picture and type: keys and mouse go to the remote computer. This page is about what needs more: special keys, games and controllers.

## Send special keys

Some keys are caught by your own computer or browser. Send them from the bar instead.

![The Special keys menu in the app](../images/keyboard-and-mouse-app-keys-en.webp)

1. In the session's bar, press **Special keys**.
2. Choose the keys.

| Keys | What they do on most computers |
|---|---|
| **Alt+Tab** | Change to another window |
| **Windows key (Super)** | Open the start menu |
| **Alt+F4** | Close the window |
| **Ctrl+Shift+Esc** | Open the Task Manager on Windows |
| **Print Screen** | Take a picture of the screen |
| **Ctrl+Alt+Del** | On Linux computers. It is not in the list for Windows, where programs cannot press it. |

The web page has a few more, because browsers use these keys for themselves: **Ctrl+W**, **Ctrl+T**, **Ctrl+N** and **F11**.

![The Special keys menu on the web page](../images/keyboard-and-mouse-web-keys-en.webp)

## Let all shortcuts go to the remote computer

With **System shortcuts**, keys such as Alt+Tab and the Windows key go to the remote computer when you press them on your keyboard.

| Where you are | How it works |
|---|---|
| App on Linux | On **While the pointer is over the picture**. You can change it in **Session settings…** to **In full screen only** or **Never**. |
| App on Windows and Mac | There is no such setting. Use **Special keys**. |
| Web page | In full screen only, in Chrome or Edge, and only when the address starts with https. |

To get your own shortcuts back in the app, press Ctrl+Alt+Esc. Click the picture to give them to the remote computer again. In the browser, leave full screen.

## Keyboard layouts

Lunaris sends which key you pressed, not which letter is on it. The remote computer decides the letter from its own keyboard layout.

- If you get wrong letters, choose the same layout on the remote computer as on yours.
- To type with accents, such as Vietnamese, turn on the input method on the remote computer.
- The keyboard of a phone is different: it sends the finished text. See [On a phone or tablet](phone-and-tablet.md).

## Mouse settings

![The Mouse menu in the app](../images/keyboard-and-mouse-app-mouse-en.webp)

Press **Mouse** in the bar:

| Setting | What it does | When to change it |
|---|---|---|
| **Lock the pointer** | The pointer stays in the picture and turns without end. | 3D games. |
| **Game mouse** | The remote computer sees a real USB mouse. Windows only. | Games that ignore the ordinary mouse. |
| **Local cursor** | Shows your own computer's pointer instead of the remote computer's shape. | If the pointer is hard to see. |
| **Mouse queue limit** | How many mouse moves may wait on a slow network. Default 256 B. | Leave it. |
| **Pointer speed in games** | From 10% to 300%. Only while the pointer is locked. | If you turn too fast or too slowly in a game. |
| **Input protocol** | How keys and mouse travel. Not there when you connect with an ID. | Leave it. |

## Play a game with the mouse

1. Start the game on the remote computer.
2. Press **Mouse** → **Lock the pointer**.
3. Play. A short press of Esc goes to the game.
4. To get the pointer back, hold Esc for about a second and a half.

> **Note:** In Safari and Firefox, or when the address does not start with https, the first press of Esc already releases the pointer.

### If the game ignores the mouse

Some games with an anti-cheat, such as League of Legends and Valorant, ignore the ordinary remote mouse. The **Game mouse** helps on Windows computers:

1. Press **Mouse** → **Game mouse**.
2. The first time, a driver named usbip-win2 is needed on the remote computer. An administrator can install it here: click the line and press **Install driver**. It takes about a minute.
3. Turn **Game mouse** on. The pointer is locked at the same time.

Lunaris remembers this for each computer.

> **Warning:** Each game has its own rules about remote control. Check them before you play online.

## Use a game controller

Connect the controller to the device in front of you, by USB or Bluetooth. Games on the remote computer see it as an Xbox controller, whatever make it is. Vibration comes back to your controller if it can do that.

- **Use controllers in sessions** must be on. It is on from the start.
- A Windows computer needs the ViGEmBus driver. If it is missing, Lunaris tells you.
- In a browser, controllers work only when the address starts with https. Press any button on the controller first, so that the browser sees it.

### Test the controller

![The controller test](../images/keyboard-and-mouse-app-pad-en.webp)

1. Open **Stream settings…** of a computer and choose **Controllers**. In a session of the app: **Session settings…** → **Test controllers**.
2. Press the buttons and move the sticks. Each one lights up in the drawing.
3. Press **Test vibration** to feel whether the controller vibrates.

## Touch screens

On a phone or tablet you move the pointer with your fingers. See [On a phone or tablet](phone-and-tablet.md).

## If it does not work

| Problem | What to do |
|---|---|
| Alt+Tab changes windows on my own computer | Use **Special keys**, or see **System shortcuts** above. |
| Wrong letters | Choose the same keyboard layout on both computers. |
| The pointer is gone | It is locked. Hold Esc until it is back. |
| The game does not turn with the mouse | Turn on **Lock the pointer**. Still nothing: use **Game mouse**. |
| **No controller found** | Press a button on the controller. Try another cable. In a browser, check that the address starts with https. |
| The controller test works but the game does not react | Install ViGEmBus on the Windows computer, then connect again. |
