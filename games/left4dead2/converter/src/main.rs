//! `sona-left4dead2`: puts Sona avatars on the survivors of Left 4 Dead 2.

fn main() -> anyhow::Result<()> {
    sona_source::program::run(&sona_left4dead2::GAME)
}
