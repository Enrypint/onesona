//! Builds the sample avatar with the real compiler. Garry's Mod contains Half-Life 2 and will do as well.

use std::path::{Path, PathBuf};

use sona_half_life2::GAME;
use sona_source::game::Tools;
use sona_source::mdl::Mdl;
use sona_source::read;
use sona_source::vpk::{Archive, Files};

/// `SONA_HALF_LIFE2` is the folder of Half-Life 2, or `sourceengine` in that of Garry's Mod. `SONA_STUDIOMDL` is a compiler.
#[test]
#[ignore = "needs a copy of the game and a compiler"]
fn everything_but_the_look_stays_the_same() {
    let place = |name| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")));
    let folder = tempfile::tempdir().unwrap();
    // A game that only consists of a list of archives.
    let content = place("SONA_HALF_LIFE2");
    let archives = ["ep2/ep2_pak", "episodic/ep1_pak", "hl2/hl2_misc", "hl2/hl2_pak", "hl2_misc"].map(|name| content.join(name));
    let paths = archives.iter().map(|path| format!("game \"{}.vpk\"\n", path.display().to_string().replace('\\', "/")));
    std::fs::create_dir(folder.path().join("hl2")).unwrap();
    std::fs::write(folder.path().join("hl2/gameinfo.txt"), format!("SearchPaths\n{{\n{}}}\n", paths.collect::<String>()))
        .unwrap();
    let tools = Tools { game: Some(folder.path().into()), compiler: Some(place("SONA_STUDIOMDL")) };
    let files = tools.files(&GAME).unwrap();

    let pip = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../avatars/pip")).unwrap();
    for (character, models) in
        [("alyx", vec!["alyx"]), ("gordon", vec!["weapons/v_pistol", "weapons/v_smg1", "weapons/v_crowbar"])]
    {
        let output = folder.path().join(character).with_extension("vpk");
        GAME.build(&tools, &pip, &GAME.character(character).unwrap(), None, &output, &mut |_| {}).unwrap();
        let built = Files::open([output.clone()]).unwrap();
        for model in models {
            let path = |end: &str| format!("models/{model}.{end}");
            let [old, new] = [&files, &built].map(|files| Mdl::read(files.read(&path("mdl")).unwrap().expect(model)).unwrap());
            for (bone, own) in old.biped.bones.iter().zip(&old.bodies) {
                let i = new.biped.bones.iter().position(|known| known.name == bone.name).expect(&bone.name);
                assert!(new.biped.bones[i].world.abs_diff_eq(bone.world, 0.01), "{} moved", bone.name);
                assert_eq!(new.bodies[i], *own);
            }
            let attachments = |mdl: &Mdl| mdl.attachments.iter().map(|attachment| attachment.name.clone()).collect::<Vec<_>>();
            assert_eq!(attachments(&new), attachments(&old));
            assert!(new.sequences.starts_with(&old.sequences) && new.sequences.len() > old.sequences.len());
            assert_eq!(new.sliders.len(), old.sliders.len());
            assert_eq!(new.includes, [format!("models/sona/original/{model}.mdl")]);
            assert_eq!(built.read(&path("phy")).unwrap().is_some(), files.read(&path("phy")).unwrap().is_some());
        }
        let names: Vec<String> = Archive::open(&output).unwrap().names().map(str::to_owned).collect();
        assert!(names.iter().any(|name| name.starts_with("materials/models/sona/")), "{names:?}");
    }
}
