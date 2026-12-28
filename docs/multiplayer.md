# Multiplayer

If you and another player both have Onesona, you see each other's avatars when you meet in a game. The files travel through a
server, which is called the relay on this page. Unless you choose another one, that is [onesona.app](https://onesona.app).

What this means for your data is in the [privacy policy](https://onesona.app/en/privacy/).

## Playing

There is nothing to set up. Your avatar goes to the relay as soon as another player with Onesona is near you, and theirs come to
you. It does not matter which server you play on, or whether its owner knows about Onesona.

If you lose the connection, you keep seeing the others' avatars for up to 10 minutes. Onesona reconnects by itself, first after a
second and later every few minutes, and catches up on what changed.

You choose in the program who sees what:

| Where | What | What it does |
|---|---|---|
| Settings | **My avatar is visible to**: everybody, friends with a code, nobody | With a code, only players with the same one see each other. Nobody means that no game contacts the relay. |
| Settings | **Show the avatars of others** | Off: you see the game's own characters. |
| Settings | **Avatars of players you met** | Hides a single avatar on your computer, or reports it. |
| Avatars | **Show to other players** | Off makes the avatar private: it never leaves your computer, and others see the game's own character. |

**Show my avatar to others** in the menu of a game turns everything off and on again, and the menu says who sees you.

## What is sent and what is kept

While you play with others, your computer sends the relay

- a hash of your player id and of the ids of the players near you,
- what you wear, which toggles are on, its size and whether you burn, sleep, are hurt or dead, once another player with Onesona is near,
- your avatar's file, if the relay does not have it yet,
- what happens to you, such as being hit, while it happens.

It does not send your name, the game or the server. If you let the microphone move your avatar's mouth, your computer only measures
how loud it is. Nothing of your voice is kept or sent.

There are few enough Steam ids to try them all, so whoever runs a relay could find out from the hashes who meets whom, and in which
game. A code prevents that, because it becomes part of the hash and is never sent. Somebody who only gets hold of the relay's files
learns nothing about ids: the hashes there also depend on a secret that is kept elsewhere.

Your internet address is visible to the relay, as to every website. Onesona.app is behind Cloudflare, which sees it too.

The relay keeps

- an avatar for 7 days after somebody last wore or downloaded it, or shorter when its space is needed,
- for the same time a hash with which only you can delete that avatar,
- for up to 7 days after your last visit, which hashed id belongs to which secret (see below), and the day of that visit.

Everything else is gone when you disconnect. Internet addresses are used to limit how much one address can do. They stay in memory,
for a day at most, and are never written down. The relay keeps no log.

To delete an avatar from the relay, make it private or delete it in the program. That works for the file that your computer stored
itself, once nobody wears it any more. Copies that were converted for Garry's Mod go after 7 days.

Everyone who meets you receives your avatar's file and can keep a copy. The file names its author. If a model must not get around,
make it private.

## Garry's Mod is different

Its servers run their own code in the game of every player, and that code can read the converted models. Onesona converts a private
avatar only while you wear it, and hides your code and the name of your Windows account from servers. Still, wear a private avatar
only on servers that you trust.

A server there shows a model to everybody or to nobody. With **friends with a code**, others therefore see the default model.

## Other people's avatars

A relay only takes files that open as an avatar, and Onesona never runs anything in them. Your computer checks that it received what
it asked for, and deletes it 30 days later.

**To report an avatar**, find it in the program under **Settings**, **Avatars of players you met**. By hand, open the relay's address in a
browser. It says whom to write to. Send the name of the avatar's file from the folder `shared`, next to Onesona's avatars folder; the
one you just met is the newest.

## Who can play under your name

The first computer that comes to a relay with your player id owns the id there. The proof is a secret in the file `relay.key` in
Onesona's folder. Nobody else can wear an avatar in your name while you play at least once in 6 days. The same secret lets you
delete your avatars. Copy that file if you play on two computers. Without it, the second one says that another computer already
uses your name.

The relay cannot ask the game who you are, so somebody who comes first can take the id of a player who never used it. The person
who runs the relay can give it back.

## Who learns that you are online

The relay tells two players about each other only while the games of both show the other. As soon as one of them no longer does, the
other hears the same as if you had left. If your connection breaks off instead, they hear that, and see your avatar for another 30
seconds. Whoever just knows your id gets no answer from the relay, whether you are playing or not.

Two gaps remain. Somebody who tries to take your id is refused if you were on this relay in the last days, so that much can be
found out. And whoever runs a relay could change it to watch who is connected.

## Another relay

Friends can meet on a relay of their own. Each of them names it in the file `settings.json` in Onesona's folder, which is
`%APPDATA%\Sona` on Windows and `~/.local/share/Sona` on Linux:

```json
"relay": "https://relay.example.com"
```

Only players on the same relay see each other's avatars.

## Running a relay

### For a few friends

```sh
cargo run --release -p sona-net --features server --bin sona-relay -- --listen 0.0.0.0:7660
```

Everything it keeps is in the folder `relay`. `--help` lists the options. Without HTTPS, others in the same network can read what
you send.

### For everybody

[Running a relay](run-a-relay.md) sets one up on a rented server with HTTPS.
