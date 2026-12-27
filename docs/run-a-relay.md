# Running a relay

A relay is the server through which players of Onesona get each other's avatars. The usual one is onesona.app, and you only need
your own if you would rather not use it. This page sets one up for the public, on a small rented server. For a few friends,
[one command](multiplayer.md#for-a-few-friends) is enough.

You need

- a server with Linux and at least one processor and 1 GB of memory, where you can log in with `ssh`
  ([what it costs](#what-it-costs)),
- a domain name, such as `relay.example.com`, that points to the server's address,
- an address where people can report avatars.

## Start

Install [Docker](https://docs.docker.com/engine/install/) on the server and get the repository:

```sh
git clone https://github.com/Enrypint/onesona && cd onesona/crates/sona-net
```

Write down your choices in a file named `.env` in that folder:

```sh
DOMAIN=relay.example.com
CONTACT=reports@example.com
BUDGET=10
```

`BUDGET` is how many gigabytes of avatars the relay keeps at most. Those that nobody used for 7 days go anyway. Leave a few
gigabytes of the disk free. Then start:

```sh
docker compose up -d
```

[Caddy](https://caddyserver.com) stands in front of the relay and gets a certificate by itself. Open the ports 80 and 443 if the
server has a firewall, and no others. Open `https://relay.example.com` in a browser: it says what the relay is and where to report
an avatar. Players [enter the same address](multiplayer.md#another-relay) in Onesona's settings file.

The finished image is for Intel and AMD processors. Without one, Docker builds the relay from source, which needs about 4 GB of
memory. Build it on your own computer then, and copy it:

```sh
docker compose build relay
docker save ghcr.io/enrypint/onesona-relay | ssh you@relay.example.com docker load
```

## Watch

`https://relay.example.com/health` shows a few numbers. All but `players`, `packages` and `stored_bytes` count from the last
start.

| Number | Meaning |
|---|---|
| `players` | Connected now. The relay takes 10,000. |
| `messages` | Sent to players. |
| `uploads` | Avatars received. |
| `packages`, `stored_bytes` | Avatars kept, and their size, up to a minute ago. |
| `downloaded_bytes` | Avatars sent. This is nearly all of the traffic that you pay for. |
| `refused` | Answers that asked somebody to wait. If it grows quickly, somebody is trying too hard, or the relay is full. |

Let a free monitor open that page every few minutes and write to you when it fails. The relay keeps no log.

## Remove an avatar

Sooner or later somebody uploads something that you have to delete. An avatar's name on the relay is the name of its file in the `shared` folder of
everyone who met it. Delete it and never take it again:

```sh
docker compose run --rm relay block 0f3c…e1
```

Within a minute it is taken off everyone who wears it. Computers that downloaded it keep their copy for up to 30 days.

To give a name back to its owner when somebody else took it, or when they lost their secret:

```sh
docker compose run --rm relay release minecraft 069a79f4-44e9-4726-a5be-fca90e38aaf5
```

## Update, move and save

```sh
git pull && docker compose pull && docker compose up -d
```

Players return by themselves within seconds, or minutes after a long break. Update when a new version of Onesona comes out: the
relay checks avatars with the same code as the games, and an old one may refuse what new ones can do.

Everything is in the folders `relay` and `secret` next to `compose.yaml`. To move, copy both to the new server and start there.

- In `relay`, only `blocked` and `claims` matter for a backup. Avatars come back with their owners.
- `secret` hides whose the player ids in `claims` are. Keep it apart from the backup, because with both of them, somebody could find
  out by trying all Steam ids. Without it, the relay forgets who had which id, and the next one who comes with an id gets it.

## What it costs

Nearly all of the bill is traffic, and nearly all of the traffic is avatars. Choose a host that includes a lot of it.

**Measured** on 24 December 2026, with the relay on one core of an Intel i7-12700KF and players in groups of ten, each with a
reaction every 10 seconds and a changed toggle every 30:

| Players | Processor | Memory of the relay | Delay of a reaction, half of them / 99 % |
|---|---|---|---|
| 500 | 1 % of one core | 31 MB | 0.5 ms / 2 ms |
| 2,000 | 7 % of one core | 56 MB | 0.7 ms / 170 ms, on a busy computer |

This was without Caddy and without the internet between them. Checking an uploaded avatar takes a second process for a moment:
0.3 seconds and 15 MB for the sample avatar, and never more than 10 seconds and 512 MB. That leaves little room on a server with
1 GB, so take 2 GB or more if the price allows it. With more memory, `--checks 2` checks two at the same time.

**Computed** from that:

- A player receives about 1 MB an hour, plus every avatar they have not met in the last 30 days.
- With five new avatars an hour of 8 MB each, that is 41 MB an hour. With two of 3 MB, it is 7 MB.
- Over a month, on average half as many play as at the busiest time.

| Players at the busiest time | Traffic a month | At the busiest time | Host with 20 TB included | Host that charges by the gigabyte |
|---|---|---|---|---|
| 100 | 1.5 TB (0.3) | 9 Mbit/s | 6 € | 130 $ |
| 1,000 | 15 TB (2.6) | 90 Mbit/s | 6 to 10 € | 1,300 $ |
| 10,000 | 150 TB (26) | 910 Mbit/s | 150 € | 11,000 $ |

The traffic in brackets is for the smaller avatars. The prices are from 24 December 2026 and without tax. The first host is
[Hetzner](https://www.hetzner.com/cloud) in Europe, from 5.49 € a month with 1 GB of memory, plus 1 € for every terabyte above 20.
The second is 0.09 $ a gigabyte and less for large amounts, as at Amazon. A domain name comes on top, about 10 to 15 € a year.

Nobody has tried 10,000 players. One server would send as much as its connection carries, and the relay takes no more than that.

## Limits

Built in, for each internet address:

| What | Limit |
|---|---|
| Connections | 64 at once, 200 new ones in 10 minutes |
| Uploads | 60 and 512 MB in an hour, with 5 minutes for checking them |
| Downloads | 4 GB in an hour |
| New player ids | 40 in a day |
| Messages to others | 60,000 in 10 seconds |

A network of long addresses (IPv6, a /48) may use eight times as much as one address, however many of its addresses take part. And
for each player: 256 watched players and 20 messages a second. Who hits a limit is told how long to wait, and Onesona does so.

The relay reads addresses from `X-Forwarded-For`, whose last entry has to come from the proxy next to it. With another service in
front of Caddy, such as Cloudflare, all players would share the limits of that service. [`site/Caddyfile`](../site/Caddyfile) shows how
to tell them apart behind a Cloudflare tunnel.
