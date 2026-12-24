//! `sona-portal2`: puts Sona avatars on the characters of Portal 2.

fn main() -> anyhow::Result<()> {
    sona_source::program::run(&sona_portal2::GAME)
}
