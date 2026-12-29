# BloodCord 0.6.2

[![Built with Blood](https://img.shields.io/badge/Built_with-Blood-cf1020)](https://blood-lang.org/) ![Windows x64](https://img.shields.io/badge/Windows-x64-2563eb) ![Electron free](https://img.shields.io/badge/Electron-free-238636)

An unofficial Discord client. Powered by Blood.

**Account safety**  A user reported an account restriction after a DM and a disablement after a server message. The specific cause is unknown. Avoid direct sign-in and older builds. Use Discord's official app or website for messaging, account checks and verification. Do not retry the flagged send. [Discord's policy on account automation](https://support.discord.com/hc/en-us/articles/115002192352-Automated-User-Accounts-Self-Bots) explains the account risk. A successful connection does not establish approval.

**Start here**  Open `BloodCord-0.6.2.exe`. The earlier executables stay separate. **Discord web login** launches the official browser login, where Discord may offer QR or passkey sign-in. Browser sessions remain in the browser. OAuth profile access needs an application ID and cannot authorize personal chat. The native experimental sign-in uses a masked Windows edit control in a BloodCord dialog, with a separate six-digit prompt if offered. It cannot solve CAPTCHA or transfer a browser session.

## Using the interface

- The crimson diamond opens direct messages. Click your name or avatar at the bottom left for your profile card. The microphone, headphones and settings gear sit beside it. During a call the first two control mute and deafen.

- Type in the top bar to filter loaded messages by author, content or attachment name. Press Enter on `#channel`, `/dm`, `/chat`, `/pins`, `/media` or `/settings` to navigate.
- Chat, Pins and Media cover loaded history. Reaction totals and reply excerpts are snapshots. Attachment and game invitation links open the source message on Discord. BloodCord does not launch games or download private files.
- Live shows recent authors and available voice and presence events. It does not represent a complete member directory. The status bar shows an approximate Gateway heartbeat round trip, including UI polling delay.
- Chat is read-only. BloodCord blocks personal message posts and opening new DM channels. Use the Discord link to open the corresponding conversation in your browser.

A Windows x64 native client prototype written in Blood 0.0.26. The app uses Blood UI, Direct3D 12, DirectWrite, WinHTTP, Windows CNG, Winsock and Windows multimedia APIs. The executable has no WebView2, Electron or Node.js dependency.

Messaging is live only. This version does not load sample rooms, local message history or exported messages. Existing files are left untouched.

## Personal account preview

**Experimental and unverified with a real account.** This is an independent third-party client. [Phoenix warns that using an unofficial client may lead to account restrictions or termination](https://github.com/RoxasYTB/project-phoenix#readme). Discord may refuse the connection or require a challenge this build cannot complete.

Direct sign-in is separate from the optional developer application below. It does not require Discord Desktop, an Application ID, a bot, WebView2, Node.js or Electron.

1. Review the risk notice on the welcome screen before choosing the experimental sign-in.
2. The native dialog belongs to BloodCord. The app receives the entered Discord email and password in memory and submits them over HTTPS to Discord. This is not a Discord-hosted OAuth page. Never enter a Windows password or share credentials or authenticator codes in chat. The app supports a second prompt for a six-digit authenticator code. It does not implement CAPTCHA, device verification, QR sign-in, passkeys, backup codes or SMS verification.
3. Select the diamond and type a name to filter friends and conversations. Press Enter or **Search** to request up to 25 matches from the indicated server. Open another server and return to the diamond to switch the search. Choose an explicit result to open the conversation. Numeric user IDs also work.
4. **Discord · Live** means the Gateway confirmed a session. **Manual refresh** means to use **Refresh** for history and **Reconnect** in Account & audio for updates. Server and DM lists can be incomplete. Each selected conversation loads up to 50 recent messages, with up to 200 held in memory as new events arrive. History search and paging apply to loaded messages. There is no send control.
5. Use **Sign out** before exiting to request logout on Discord and discard local session state. Closing the process drops its in-memory state but does not guarantee remote revocation. Live message text and credentials are excluded from local history. The session is not restored after restarting. The app cannot guarantee that all temporary copies are erased from RAM.

The live flow uses private, undocumented interfaces. Synchronous REST calls may temporarily pause the UI. The test suite uses synthetic inbox data and never signs into a personal account or posts a message. The public Gateway tests exercise transport only. Treat the live path as a development preview.

## Optional read-only OAuth profile

1. Open **BloodCord-0.6.2.exe** and select **Set up Discord sign-in** on the sign-in screen.
2. Select **Developer Portal** and create an application in the [Discord Developer Portal](https://discord.com/developers/applications). Choose a recognizable application name. It also labels your Rich Presence activity.
3. In the application's OAuth2 settings, add the exact redirect URI `http://127.0.0.1:53134/callback` and save it.
4. Copy the public **Application ID** from General Information into the app. Select **Sign in with Discord**. Only use the public numeric ID in this field. Never paste passwords, access tokens or client secrets.
5. Your system browser will ask you to authorize read access to your profile and basic server list. Return to the app within three minutes. The account panel displays the username and up to 200 servers. Select **Clear profile** to clear that local snapshot. You can revoke the grant in Discord's Authorized Apps settings.

For this OAuth option only the public ID is saved in `application-id.txt`. You can also create this single-line file yourself. The app creates a fresh PKCE verifier and state for each attempt, binds the callback to IPv4 loopback, and uses the resulting OAuth token for two HTTPS reads. Tokens are neither logged nor saved. The snapshot disappears when the app exits. During the three synchronous HTTPS requests the UI may briefly pause.

## What works

- **Game activity** uses [Discord's local RPC](https://docs.discord.com/developers/topics/rpc) with the public Application ID and the account open in Discord Desktop. This can be a different account from the browser login. Enter a game name and click **Share activity**. For **Share until window closes**, enter an exact open game window title. The app checks that window every two seconds after Discord acknowledges the activity. It does not scan your processes. The text appears as activity details under the application name, subject to Discord privacy settings. **Stop sharing** clears the activity. No sharing starts automatically.
- **Windows audio** lists input and output device names without starting recording. Windows' legacy multimedia API may shorten device names. **Sound settings** opens the Windows system panel. **Play test sound** plays a system sound at the existing system volume if enabled.



## Phoenix port status

[Project Phoenix](https://github.com/RoxasYTB/project-phoenix/tree/d66f199e9be48ab05d9f03b7df5ba48de6e7343f/crates/phoenix-api/src) uses its own personal-session login, message REST requests and authenticated Gateway. The Blood implementation adapts its interactive sign-in, text REST and Gateway flows under the [MIT license](PHOENIX-LICENSE.txt). The relevant files are `client/signin.blood`, `client/live.blood`, `client/inbox.blood` and `client/reader.blood`.

- `client/account.blood` uses [Discord OAuth2 with S256 PKCE](https://docs.discord.com/developers/topics/oauth2) for `identify` and `guilds`. These scopes do not authorize a full personal-account messaging session.
- `client/windows.blood` implements Windows networking, credential-free audio queries and local IPC bindings. HTTPS requests have a fixed Discord origin and reject redirects.
- `client/gateway.blood` supports public Gateway discovery, a native secure WebSocket diagnostic, heartbeat acknowledgments, sequence tracking, reconnect and invalid-session signals, and classification of message, voice-state and stream events. The diagnostic disconnects before identification. The separate interactive session uses a background reader with bounded queues and manual reconnection.
- `client/activity.blood` implements local IPC framing and Rich Presence. Only this optional feature needs Discord Desktop.
- `client/voice.blood` handles voice states, server updates and Go Live signaling. `client/calls.blood` draws the controls. The native Rust adapter in `media/src/lib.rs` links [Phoenix Voice](https://github.com/RoxasYTB/project-phoenix/tree/d66f199e9be48ab05d9f03b7df5ba48de6e7343f/crates/phoenix-voice) for the separate [Discord media connection and DAVE encryption](https://docs.discord.com/developers/topics/voice-connections). The media library is required at startup.

## Native avatars

The client fetches static PNGs from Discord's CDN for message authors, the signed-in profile, server icons and DM channels. It uses a separate worker, sends no account credentials to the CDN and stores up to 256 image entries in memory per session. Failed or missing images fall back to initials or channel symbols. Animated avatars use a still frame. Server text channels keep their # symbol.

## Voice and Go Live preview

**Verified with synthetic media only.** Voice uses the direct personal session. Discord Desktop and an Application ID are unnecessary for this path. The profile-only OAuth option cannot join calls.

1. With the Gateway connected, select a server and scroll down to **Voice channels**. Choose **Join** to listen on the Windows default output. In a live DM, **Join DM call muted** requests a call connection without ringing the recipient.
2. The microphone defaults to muted. If you enable it before joining, input starts once encryption is ready. Headphones mute audio and the microphone. Turning sound back on leaves the microphone muted. Leaving a call resets the mic to muted.
3. In a server voice channel, select **Share primary screen** and then **Go Live**. This shares the whole primary display, including notifications and any stream viewer on it. The target is 720p at 20 fps. System audio is excluded. Your microphone can still transmit through the voice call if unmuted. Cancel a pending share or use **Stop sharing screen** to end it.
4. **Watch** appears in the channel list when Discord reports another streamer in your current channel. One native viewer can open at a time. Close it or choose **Stop watching**. Missing stream announcements can leave this list empty.
5. **Leave** stops all local media. Logout, detected disconnects and app exit also stop media. Rejoin manually after a disconnect. Avoid slow REST actions during sharing because they can delay the UI controls.

Live interoperability, audio hardware, monitor capture and viewer rendering still need a real session test. There is no outgoing DM ring, webcam, Stage support, per-window picker or desktop audio sharing. The app does not intentionally record media to disk.

## Build and verification

Run `pwsh -NoProfile -File .\build.ps1` from this folder. This workspace has the Blood and LLVM tools, pinned Blood packages, Phoenix source, and Cargo cache under `.tools`. The build also uses the existing Rust, Visual Studio and Windows SDK installations. `build-media.ps1` applies the local changes from `media/prepare.ps1` and builds the locked native library offline. The -SideBySide switch reuses an existing native library and is only suitable for Blood-only changes. The media build checks that rustls has a TLS provider. The main script checks, lints, runs the Blood tests and standalone checks, builds the executable and runs the synthetic codec check.

Keep `bloodcord_native_062.dll` beside `BloodCord-0.6.2.exe` and retain `media/bin/ffmpeg.exe` and its [license](media/bin/LICENSE). FFmpeg runs as a hidden native process for video. The project-local FFmpeg essentials archive has SHA-256 `b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd`.

Optional diagnostics run without displaying a window. From PowerShell, use `(Start-Process .\BloodCord-0.6.2.exe -ArgumentList '--verify-native' -WindowStyle Hidden -Wait -PassThru).ExitCode`. Use `--check-gateway` in place of `--verify-native` for the network check.

- `--check-avatar` fetches and decodes a public Discord default avatar. Exit 71 means a download or decode failure. Exit 72 means an unexpected alpha mask.
- `--check-media` tests Opus and H.264 with generated input, including a test pattern through the screen-share encoder and decoder. It uses no account, capture device or live display. Exit 0 means success. Codes 1–4 cover audio, 5–7 cover decoding and 8–10 cover the video round trip.
- `--verify-native` checks the standard PKCE vector, randomness, a loopback-only simulated denial and audio enumeration. Exit 0 means success. Codes 11–12 indicate cryptographic API errors, 13–16 indicate a callback test failure. Do not run during a real sign-in.
- `--check-gateway` contacts only Discord's public API and Gateway. Exit 0 means discovery, secure WebSocket, HELLO and heartbeat ACK succeeded. Codes 21–22 indicate discovery problems, 23–29 indicate connection or upgrade problems, and 30–32 indicate protocol failures. It does not send account credentials.
- `--check-reader` exercises the background reader using a public WebSocket connection. Exit 0 means the reader returned HELLO and heartbeat ACK and shut down. Exit 61 or 62 indicates an upgrade or reader failure.

## About the code

The [Blood client](client/) implements the desktop interface and application logic. [Rust](media/src/) provides native media and sign-in components. PowerShell handles the build. GitHub’s language chart currently omits Blood files. Follow [Linguist #8427](https://github.com/github-linguist/linguist/pull/8427) for progress on recognition.
