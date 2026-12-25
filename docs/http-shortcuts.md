# Share to TV with HTTP Shortcuts

Needs the box's IP address and the token (`ssh root@<box-ip> cat /storage/.config/telly.toml`).
Option names come from the app's documentation where it gives them; not yet checked on a phone.

1. Main screen menu > **Global Variables** > add one, type **Static Variable**, name `shared`, value empty.
   In its advanced settings tick **Allow Receiving Value from Share Dialog** (use the shared *text*). Save.
2. Main screen **+** > **Regular HTTP Shortcut**. Name it `Telly`.
3. Method `POST`, URL `http://<box-ip>:8765/api/send`.
4. Request headers: `Authorization` = `Bearer <token>` (one space after Bearer).
5. **Request Body / Parameters** > **Request Body Type**: custom text. Content type `text/plain`.
   In the body, press **{ }** and insert `shared`. Nothing else, no quotes.
6. **Response Handling**: Display Type **Toast Popup**, On Success **Show the response**. Show errors too.
7. Save. In the YouTube app: Share > **HTTP Shortcuts** (or More) > the video plays.

Replies: `Sent to TV`; `Wrong or missing token`; `No YouTube video link found`;
`Kodi is not responding`; no connection at all means the box is off or its IP changed.
