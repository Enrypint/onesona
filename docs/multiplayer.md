# Multiplayer

Players see each other's avatars when they meet in a game and use the same relay.

## Playing

Set the relay's address in Sona's settings inside any game. All games share it. Leave it empty to stay offline.

Both games have to show the other player. In Minecraft and Project Zomboid that begins when somebody comes into view, so a player
whom you approach from behind looks normal until they have seen you.

When the relay is away, the game goes on as if you were alone, and Sona looks for it again every few minutes.

To see the game's own characters instead, turn off other players' avatars in the settings.

## What is sent and what is kept

Your computer sends the relay

- your avatar's file, once,
- what you wear: which avatar, which toggles, its size,
- what happens to you, such as being hit, while it happens,
- a scrambled form of your player id and of the ids of the players near you.

It does not send your name, the game or the server. The scrambling cannot be undone, but someone who already knows a player's id
can scramble it too and compare. Your internet address is visible to the relay, as to every website.

The relay keeps

- avatars, until their space is needed for others; those that nobody has worn for longest go first,
- for 7 days after your last visit, which scrambled id belongs to which secret (see below).

Everything else is gone when you disconnect. Internet addresses are used to limit how much one address can do. They stay in memory,
for a day at most, and are never written down. The relay keeps no log.

Everyone who meets you receives your avatar's file and may keep it. Do not wear what you do not want to give away.

## Other people's avatars

A relay only takes files that open as an avatar, and Sona never runs anything in them. Your computer checks that it received what
it asked for, and deletes it 30 days later.

**To report an avatar**, open the relay's address in a browser. It says whom to write to. Attach the avatar's file from the folder
`shared`, next to Sona's avatars folder; the one you just met is the newest.

## Your name

The first computer that comes to a relay with a player id keeps it, with a secret in the file `relay.key` in Sona's folder. Nobody
else can wear an avatar in your name while you play at least once in 7 days. Copy that file if you play on two computers.

This has limits. The relay cannot ask the game who you are, so somebody who comes first can take the id of a player who never
used it. The person who runs the relay can give it back.

## Who hears about you

The relay tells two players about each other only while the games of both show the other. As soon as one of them no longer does, the
other hears the same as if you had left. Whoever just knows your id gets no answer from the relay, whether you are playing or not.

Two things remain. Somebody who tries to take your id is refused if you were on this relay in the last 7 days, so that much can be
found out. And whoever runs a relay could change it to watch who is connected.

## Running a relay

### For a few friends

```sh
cargo run --release -p sona-net --features server --bin sona-relay -- --listen 0.0.0.0:7660
```

Everything it keeps is in the folder `relay`. `--help` lists the options. Without HTTPS, others in the same network can read what
you send.

### For everybody

[Running a relay](run-a-relay.md) sets one up on a rented server with HTTPS.
