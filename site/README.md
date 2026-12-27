# onesona.app

The page and the guides of Onesona, on the same address as the usual avatar server. Games ask for `/play` and `/packages`, and
everybody else gets the site.

```sh
npm install
npm run build       # writes dist
```

`pages` has the main page and the one about privacy. English is at `/en/`, Russian at `/ru/`, and `/` sends everybody on to the
language of their browser. The documentation comes from [`docs`](../docs) and from the README of each game in [`games`](../games),
without its parts for programmers. A new game also needs a place in `pages/games.json`, or the build stops.

`images` has the pictures of Pip and Rusk. In `images/stage` every piece of clothing is a picture of its own, all of the same size, and
`style.css` lays them on top of each other as the switches say. The films have no sound and stand still for those who
turned animations off in their system. The site has no scripts, no cookies, and loads nothing from elsewhere.

## Put it on a server

Onesona.app runs in a small Linux container without any open port. A [Cloudflare tunnel](https://developers.cloudflare.com/tunnel/)
from the inside is the only way in, so nobody learns the server's address, and Cloudflare meets the floods first.

```
games and browsers → Cloudflare → cloudflared → Caddy → sona-relay
```

1. Install [Caddy](https://caddyserver.com/docs/install) and [cloudflared](https://pkg.cloudflare.com) on a system with systemd. Switch off
   the service that comes with Caddy.
2. Build the relay with `cargo build --release -p sona-net --features server`, and put these into `/opt/onesona`: `sona-relay`, the
   `Caddyfile`, and `dist` as `site`.
3. Make the tunnel on your own computer, and copy only the last file to the server, as `/etc/onesona/tunnel.json`. The certificate
   that you log in with can change the whole domain, so it stays with you.

   ```sh
   cloudflared tunnel login
   cloudflared tunnel create --credentials-file tunnel.json onesona
   cloudflared tunnel route dns onesona onesona.app
   ```

4. Write the budget in gigabytes, the address for reports and the tunnel's id, which step 3 shows, into `/etc/onesona/settings`:

   ```sh
   BUDGET=40
   CONTACT=reports@onesona.app
   TUNNEL=6ff42ae2-765d-4adf-8112-31c55c1551ef
   ```

5. Make the secret that hides whose the player ids on the disk are. Leave it out of every backup of `/var/lib/onesona-relay`:

   ```sh
   (umask 077; openssl rand -hex 32 > /etc/onesona/relay.secret)
   ```

6. Copy the services from [`server`](server) to `/etc/systemd/system` and start them:

   ```sh
   systemctl enable --now onesona-relay onesona-site onesona-tunnel
   ```

The services can reach nothing but their own folder, and none of them writes down who was there. Let the firewall in front of the
server allow only what cloudflared needs: port 7844 at Cloudflare, and DNS.

To remove an avatar for good, run `/opt/onesona/sona-relay --folder /var/lib/onesona-relay block 0f3c…e1` there. Everything else is as in
[Running a relay](../docs/run-a-relay.md).

With Docker and open ports instead, add the site to that guide's `.env`: `COMPOSE_FILE=compose.yaml:../../site/compose.yaml`.
