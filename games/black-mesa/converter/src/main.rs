//! `sona-black-mesa`: puts Sona avatars into Black Mesa.

fn main() -> anyhow::Result<()> {
    sona_source::program::run(&sona_black_mesa::GAME)
}
