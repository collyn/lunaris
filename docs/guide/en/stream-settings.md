# Picture, sound and stream settings

Lunaris chooses good settings by itself, so most people never need this page. Use it when the picture is slow or unclear, or when you want more from a fast network.

## Change the picture during a session

![The Picture menu of a session](../images/stream-settings-app-picture-en.webp)

1. In the session's bar, press **Picture**.
2. Press **Picture quality**.
3. Choose one:

| Choice | What it does | When to use it |
|---|---|---|
| **Automatic (recommended)** | Fits the picture to both screens, up to 120 pictures a second. | Almost always. |
| **Smooth** | At most 1080p, lighter for the network. | Slow network, games, video. |
| **Sharp** | Full size, 60 pictures a second, more data. | Reading text, office work, design. |

The change counts at once and is kept for this computer. If you change a single line of the menu yourself, the quality becomes **Custom**.

## Ready advice

| You want | Choose |
|---|---|
| A slow network or mobile data | **Smooth**. Still slow: **Resolution** 720p, **Frame rate** 30. In the app also **Bitrate** → **Auto (data saver)**. |
| Office work, small text | **Sharp**. If coloured text looks unclear, set **Chroma** to 4:4:4. |
| Games | **Smooth**, or **Resolution** 1080p with the highest **Frame rate** both screens can show. Use a cable, not Wi-Fi. Then see [Keyboard, mouse and gamepad](keyboard-and-mouse.md). |
| Video | **Automatic (recommended)**. |

## Set it before you connect

### One computer

- In the app: open the three-dot menu of the computer and choose **Stream settings…**.
- On the web page: open the three-dot menu of the computer and choose **Stream settings**.

![Stream settings of one computer in the app](../images/stream-settings-app-dialog-en.webp)

Press **Save** when you are done. The settings count from the next connection. **Use defaults** takes the computer's own settings away again.

### Every computer

- In the app: open **Settings** and look under **Picture**. See [App settings](app-settings.md).
- On the web page: press **Default stream settings** above the list of computers.

![Default stream settings on the web page](../images/stream-settings-web-dialog-en.webp)

These count for every computer that has no settings of its own.

> **Note:** The app and the web page each keep their own settings. When the web page opens a computer in the app, it sends its settings along.

## All other settings of a session

In a session press **More** (three dots) → **Session settings…**.

![Session settings in the app](../images/stream-settings-app-session-en.webp)

In the app most changes count at once. The web page opens the full settings window; press **Apply** there.

## Picture

These are in the section **Video**. In the app, some are under **Codec, chroma, decoder and more**.

| Setting | What it does | Default | When to change it |
|---|---|---|---|
| **Resolution** | The size of the picture that is sent. **Native** is the remote screen's own size. The app also has **This screen**: as many points as your screen has. | App: 1080p. Web: **Native** | Lower it on a slow network. |
| **Frame rate** | Pictures each second. **Match display** follows your screen. | **Match display** in the app; the web page picks one that suits your screen | 30 for a slow network; higher for games. |
| **Bitrate** | How much data the picture may use. | App: **Auto (balanced)**. Web: 15 Mbps | Lower it when the picture stutters. |
| **Codec** | How the picture is compressed. H.265 and AV1 look better with the same data, but not every device can use them. | App: H.264. Web: **Auto** | Try H.265 or AV1 on a slow network. Go back to H.264 if the picture breaks up. |
| **Chroma** | 4:4:4 keeps every colour point, for clear coloured text. It needs H.264, and an NVIDIA card or a Linux computer at the other end. | 4:2:0 | Small coloured text, design. |
| **Decoder** (app) | The part of your computer that unpacks the picture. | **Auto (GPU)** | Choose **Software** if the picture stays black or breaks up. |
| **V-Sync** (app on Linux) | Waits for your screen's next refresh. | Off | Turn it on if the picture tears. |
| **Canvas renderer** (web) | Another way to draw the picture. | Off | Only if the picture does not appear well in your browser. |

In the app **Bitrate** has three automatic choices that follow the network: **Auto (data saver)**, **Auto (balanced)** and **Auto (sharpest)**. A fixed number is better only when the network can carry it all the time.

## Display

| Setting | What it does | Default |
|---|---|---|
| **Display mode** | **Fit window** shows the whole picture. **Fill window** leaves no black edges but cuts some off. **Stretch** changes the shape. **Original size** shows each point as it is. | **Fit window** |
| **Statistics overlay** | Shows the connection details over the picture. See [Controlling a computer](session.md#see-the-connection-details). | Off |

## Sound

| Setting | What it does | Default |
|---|---|---|
| **Play sound** | The remote computer's sound plays on your device. | On |
| **Volume** | How loud it is here. | 100% |
| **Mute the remote computer** | Its speakers stay silent while you are connected; you still hear the sound. | Off |
| **Remote computer's microphone** | Also sends what its microphone hears. Counts from the next connection. Only for Linux computers. | Off |

> **Note:** Tell the people near the remote computer before you turn on its microphone.

## Clipboard and files

| Setting | What it does | Default |
|---|---|---|
| **Sync clipboard** | Text you copy on one computer can be pasted on the other. | On |
| **File transfer** | Lets you send and receive files. See [Files and clipboard](files.md). | On |

## Remote computer

| Setting | What it does | Default |
|---|---|---|
| **Cover the computer's screens** | People at the computer cannot see what you do. Windows 10 version 2004 or later. | Off |
| **Encoder** | The part of the remote computer that compresses the picture. | **Auto (recommended)** |

Leave **Encoder** as it is unless the picture is black or broken; then try **Software**.

## Network

![The ways a connection can take](../images/stream-settings-app-advanced-en.webp)

In the app this is under **Advanced** → **Network**.

| **Connection path** | What it does |
|---|---|
| **Automatic** | Finds the best way by itself. This is the default. |
| **LAN / VPN only** | Never goes over the internet. From elsewhere it does not connect. |
| **Direct only** | Straight between the two computers, never through a relay. |
| **Relay only** | Always through a relay. For when a direct way is blocked. |

The app keeps this for each computer. The web page keeps it for the whole browser. It is not there when you connect with an ID.

The settings of the mouse, keyboard and controllers are explained in [Keyboard, mouse and gamepad](keyboard-and-mouse.md), those of single programs in [One application in its own window](application-windows.md).

## If it does not work

| Problem | What to do |
|---|---|
| The picture stutters | Choose **Smooth**. Move closer to the Wi-Fi, or use a cable. |
| Black or broken picture | Set **Codec** to H.264. In the app also set **Decoder** to **Software**. |
| Text is unclear | Choose **Sharp**, and check that **Display mode** is **Fit window**. |
| No sound | Check **Sound** in the **More** menu and the **Volume**. |
| It does not connect any more after a change | Set **Connection path** back to **Automatic**. |
| You no longer know what you changed | In the app choose **Stream settings…** → **Use defaults**. |
