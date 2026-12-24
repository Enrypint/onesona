//! `sona-half-life2`: puts Sona avatars into Half-Life 2 and its episodes.

fn main() -> anyhow::Result<()> {
    sona_source::program::run(&sona_half_life2::GAME)
}
