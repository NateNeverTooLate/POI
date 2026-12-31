# Multiplayer in POI

POI can install the FasterMP multiplayer client, run a FasterMP server for your friends, and help you pick a way for them to reach you. Everything is in the **Multiplayer** tab (Join, Host, Network). It works on Windows and Linux.

> The multiplayer client and server are a separate open-source project (GPL-3.0-or-later). POI does not modify them. It downloads the exact builds listed below and checks them before use.

## What POI installs

| What | Where it goes | Checked against |
|---|---|---|
| Client mod: `sixm.dll` and `sixm_host.dll` | The `mods` folder beside the POI core | The project's published SHA-256 list, for the archive and for each file |
| Server: `sixm-server` (Windows `.exe` or Linux x86-64) | `multiplayer/server` inside POI's folder | The same list |

Pinned build: FasterMP 214, protocol 11. Downloads come only from `https://fastermp.app/downloads/`, over HTTPS, with redirects turned off. A file that does not match is deleted and never used. Later builds need a POI update, because the checksums are fixed on purpose.

The server folder holds your server's identity (`sixm-server.key`, `sixm-server.cert`), settings and resources. POI updates never touch it. Back it up if you want to keep the same server identity.

## Privacy

- POI sets `FASTERMP_NO_ANALYTICS=1` for the game, which turns off the client's usage counting.
- **People on my network only** contacts nothing on the internet.
- **Friends** and **Everyone** make the server contact FasterMP's public service so players can find it. **Everyone** also lists it on the public server list.
- **Open the port on my router automatically** talks to your router (UPnP). Turn it off if you forward the port yourself.
- **Help friends behind strict routers connect** uses FasterMP's public introduction service.
- The client updates itself from the project's signed releases and can switch to the build a server uses. That is the project's design; POI cannot change it.

## How friends reach you

POI never scans ports and never probes other computers. It reads only this PC's own network settings (its local address and, if installed, the local Tailscale status).

1. **Same home network.** Choose "People on my network only". The server shows up by itself under F8 in the game.
2. **Port forwarding.** Choose "Friends". Keep the automatic router option on, or forward **UDP port 30120** (or your chosen port) to this PC in the router settings. Press **Invite code** in the console and send the `connect …` line to your friends.
   Port forwarding cannot work behind **CGNAT**, where your internet provider shares one public address between customers. Signs: the internet address shown in your router is in the range 100.64.0.0 to 100.127.255.255, or it differs from the address a "what is my IP" website shows. Use option 3.
3. **Tailscale** (free for personal use; works behind CGNAT). Everyone installs Tailscale and signs in. Share your machine with your friends (Tailscale admin console → your machine → Share) or invite them to your tailnet. When Tailscale is connected, the Network tab shows your address, for example `connect 100.64.0.5:30120`. Friends paste that into the game console (F9).
4. **Your own tailnet with Headscale.** Headscale is an open-source control server that the normal Tailscale program can use instead of Tailscale's service.
   - Run Headscale on a small VPS with a public address and a domain name, following the project's documentation for your version.
   - Create a user and a reusable pre-auth key (recent Headscale versions take a numeric user ID; check `headscale --help`).
   - Each player installs Tailscale and runs `tailscale up --login-server https://your.domain --authkey <key>`.
   - From there, step 3 works the same way: share `connect <tailscale-ip>:30120`.

### What POI does not provide

POI does not run any relay or VPN service of its own. A relay would have to be hosted and moderated by someone, and an open relay is easy to abuse, so POI uses services that already exist (UPnP, Tailscale, Headscale) and the connection help built into the server. A POI-run relay could be added later; it would need a host agent that connects out to the relay (so it works behind CGNAT), per-server keys, rate limits and a clear abuse policy.

## Using the Host tab

1. **Install the server** (one time).
2. Set the name, who can join, players and the port, then press **Start server**.
3. Use **Invite code**, **Who can join**, **Players** and **World** to read the server's answers, or type any server command in the box.
4. **Stop server** closes it gracefully on Linux. On Windows it ends the program, so a router port opened automatically closes when its lease runs out.

The server restarts by itself when you type `restart` in its console.

## Known limits

- The multiplayer client was written for the project's own game runner. POI's runner is built from the same family, but I could not test them together. If the game does not show the multiplayer menu (F8), look for `sixm-host.log` in the mods folder and in the game folder. It says whether the game build is recognised and what failed.
- Only Windows and Linux x86-64 servers exist. There is no Linux ARM server.
- On Linux the game client must run through the same compatibility setup POI already uses for the game.
