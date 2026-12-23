# Multiplayer

Players see each other's avatars when they meet in a game and use the same relay.

## Playing

Set the relay's address in Sona's settings inside any game. All games share it. Leave it empty to stay offline.

Others receive your avatar's package, its toggles, its size and its reactions. The relay is not told the game, the
server or your player name. It sees your IP address, which it keeps in memory only, and a hash of the game and your
player id. Someone who already knows that id can check whether a hash belongs to it.

To see the game's own characters instead, turn off other players' avatars in the settings. Downloaded packages are
checked against their hash, limited to 32 MiB, and deleted after 30 days.

## Running a relay

```sh
docker build -f crates/sona-net/Dockerfile -t sona-relay .
docker run -p 7660:7660 -v sona-packages:/packages sona-relay
```

Or without Docker:

```sh
cargo run --release -p sona-net --features server --bin sona-relay -- --listen 0.0.0.0:7660
```

Put it behind a reverse proxy for TLS and use an `https://` address in the game. The proxy has to pass WebSocket
upgrades, allow request bodies of 32 MiB and append the client's address to `X-Forwarded-For`; without that, all players
share the limits of one address. `--budget-mb` sets how much space packages may take before the least recently used ones
are deleted.

## Limits

The relay cannot check who somebody is in the game. Anyone who knows a player's id can watch what that player wears, or
take the id while the player is offline. Use a relay among people you trust, or run one for your own server.
