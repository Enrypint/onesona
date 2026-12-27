//! Chooses faces for what happens in games, by what the faces are called.

use sona::manifest::{Look, Manifest, Reaction, Tier, Trigger};

/// What games report, how long a face stays after it, and words in the names of faces that suit it, the best ones first. A word
/// of up to three letters has to stand alone, and longer ones may be a part of another. Later entries win over earlier ones
/// that last at the same time.
const MOODS: [(Trigger, Option<Tier>, f32, &[&str]); 9] = [
    (
        Trigger::LowHealth,
        None,
        0.5,
        &[
            "weak",
            "tired",
            "exhaust",
            "sad",
            "sorrow",
            "worried",
            "troubled",
            "cry",
            "tear",
            "уста",
            "груст",
            "печал",
            "слез",
            "слёз",
            "рыдан",
            "плач",
            "kanashi",
            "komari",
            "naki",
            "悲",
            "困",
            "泣",
            "涙",
            "슬픔",
            "哭",
            "sweat",
            "pout",
        ],
    ),
    (
        Trigger::Burning,
        None,
        0.5,
        &[
            "panic",
            "паник",
            "scream",
            "awawa",
            "sweat",
            "scared",
            "fear",
            "страх",
            "испуг",
            "kowai",
            "怖",
            "焦",
            "汗",
            "shock",
            "шок",
            "surpris",
            "bikkuri",
            "удивл",
            "驚",
            "びっくり",
        ],
    ),
    (
        Trigger::Attacking,
        None,
        0.8,
        &[
            "anger",
            "angry",
            "rage",
            "furious",
            "mad",
            "irritat",
            "злост",
            "злая",
            "злой",
            "гнев",
            "ярост",
            "ikari",
            "okori",
            "怒",
            "おこ",
            "화남",
            "生气",
            "snarl",
            "growl",
            "garuru",
            "рычан",
            "серди",
            "serious",
            "determin",
            "решим",
            "真剣",
            "smirk",
            "grin",
            "evil",
            "озорн",
            "muu",
            "pout",
            "обид",
        ],
    ),
    (
        Trigger::Killing,
        None,
        1.6,
        &[
            "bigsmile",
            "laugh",
            "excit",
            "joy",
            "happy",
            "восторг",
            "смех",
            "радост",
            "ликов",
            "笑",
            "喜",
            "嬉",
            "warai",
            "開心",
            "기쁨",
            "proud",
            "doya",
            "гордост",
            "ドヤ",
            "smile",
            "улыб",
            "にこ",
            "ニコ",
            "niko",
            "kirakira",
            "sparkl",
            "grin",
        ],
    ),
    (
        Trigger::Damaged,
        Some(Tier::Small),
        0.5,
        &[
            "ouch",
            "wince",
            "pain",
            "hurt",
            "itai",
            "боль",
            "ой",
            "痛",
            "いた",
            "hau",
            "はう",
            "はぅ",
            "><",
            "＞＜",
            "surpris",
            "bikkuri",
            "удивл",
            "驚",
            "びっくり",
            "놀람",
            "hoo",
            "oh",
            "confus",
            "hatena",
            "недоум",
            "sweat",
        ],
    ),
    (
        Trigger::Damaged,
        Some(Tier::Big),
        0.9,
        &[
            "shock",
            "шок",
            "pain",
            "hurt",
            "боль",
            "痛",
            "scream",
            "panic",
            "паник",
            "sweat",
            "汗",
            "surpris",
            "bikkuri",
            "удивл",
            "驚",
            "びっくり",
            "놀람",
            "dizzy",
            "guruguru",
            "ぐるぐる",
            "спирал",
            "cry",
            "泣",
            "слез",
            "слёз",
        ],
    ),
    (
        Trigger::Dying,
        None,
        1.2,
        &[
            "faint",
            "обморок",
            "dizzy",
            "guruguru",
            "ぐるぐる",
            "спирал",
            "ko",
            "dead",
            "die",
            "死",
            "shock",
            "шок",
            "pain",
            "боль",
            "痛",
            "sweat",
            "cry",
        ],
    ),
    (
        Trigger::Sleeping,
        None,
        0.5,
        &["asleep", "sleep", "nap", "сон", "спит", "сонн", "寝", "眠", "ねむ", "すや", "nemu", "suya", "睡"],
    ),
    (
        Trigger::Dead,
        None,
        0.5,
        &[
            "dead",
            "death",
            "ko",
            "die",
            "мертв",
            "мёртв",
            "死",
            "faint",
            "dizzy",
            "guruguru",
            "ぐるぐる",
            "спирал",
            "asleep",
            "сон",
            "спит",
        ],
    ),
];
/// How far shapes of one mood have to outweigh those of others.
const PLAIN: f32 = 0.4;
/// Closed eyes suit those who sleep and those who are dead, if there is nothing better.
const CLOSED: [Trigger; 2] = [Trigger::Sleeping, Trigger::Dead];

/// Adds reactions with the `faces` that suit them. Without any faces nothing is added.
pub fn write(faces: &[(String, Look)], manifest: &mut Manifest) {
    if faces.is_empty() {
        return;
    }
    let group = faces.iter().map(|(_, look)| &look.group).find(|group| !group.is_empty()).cloned().unwrap_or_default();
    let mut hit = None;
    for (on, tier, seconds, words) in MOODS {
        // A hard hit looks different from a light one if there are enough faces.
        let others: Vec<&(String, Look)> =
            faces.iter().filter(|(name, _)| tier != Some(Tier::Big) || Some(name) != hit).collect();
        let (name, look) = match best(&others, words) {
            Some((name, look)) => (name.clone(), look.clone()),
            None if CLOSED.contains(&on) => {
                let shapes = [("blink".to_owned(), 1.0)].into_iter().collect();
                ("Eyes closed".to_owned(), Look { shapes, group: group.clone(), ..Look::default() })
            }
            None => continue,
        };
        if tier == Some(Tier::Small) {
            hit = faces.iter().map(|(name, _)| name).find(|known| **known == name);
        }
        let mut free = (1..).map(|i| if i == 1 { name.clone() } else { format!("{name} {i}") });
        let free = free.find(|name| !manifest.reactions.contains_key(name)).expect("numbers do not end");
        manifest.reactions.insert(free, Reaction { on, tier, seconds, play: Vec::new(), look });
    }
    // With a single face for hits, it is for all of them.
    let hits = manifest.reactions.values_mut().filter(|reaction| reaction.on == Trigger::Damaged);
    if let [only] = &mut hits.collect::<Vec<_>>()[..] {
        only.tier = None;
    }
}

/// The face that has the earliest of the words in its name. Of several, the one with the shortest name says it most plainly.
fn best<'a>(faces: &[&'a (String, Look)], words: &[&str]) -> Option<&'a (String, Look)> {
    let rank = |name: &str| Some((words.iter().position(|word| says(name, word))?, name.chars().count()));
    let named = faces.iter().filter_map(|face| Some((rank(&face.0)?, *face))).min_by_key(|(rank, _)| *rank);
    named.map(|(_, face)| face).or_else(|| moved(faces, words))
}

/// Faces with names such as `EMOTE 8` are known by the shapes that they move, such as `Mouth_Sad`.
fn moved<'a>(faces: &[&'a (String, Look)], words: &[&str]) -> Option<&'a (String, Look)> {
    let is_one_of = |shape: &str, words: &[&str]| words.iter().any(|word| says(shape, word));
    let score = |look: &Look, word: &str| -> f32 {
        // Shapes that undo others and those for speech say nothing.
        let shapes = look.shapes.iter().filter(|(shape, _)| !shape.starts_with('−') && !shape.starts_with("vrc."));
        let telling = shapes.map(|(shape, weight)| match shape {
            shape if says(shape, word) => *weight,
            shape if is_one_of(shape, words) => 0.0,
            shape if MOODS.iter().any(|(.., others)| is_one_of(shape, others)) => -weight,
            _ => 0.0,
        });
        telling.sum()
    };
    words.iter().find_map(|word| {
        let scores = faces.iter().map(|face| (score(&face.1, word), *face)).filter(|(score, _)| *score >= PLAIN);
        scores.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, face)| face)
    })
}

fn says(name: &str, word: &str) -> bool {
    let name = name.to_lowercase();
    // Two signs of Japanese say as much as a word.
    let is_short = word.chars().count() <= 3 && word.chars().all(|letter| letter.is_alphanumeric() && letter < '\u{2000}');
    if is_short { name.split(|letter: char| !letter.is_alphanumeric()).any(|own| own == word) } else { name.contains(word) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moods(names: &[&str]) -> Vec<(Trigger, Option<Tier>, String)> {
        let faces: Vec<(String, Look)> = names.iter().map(|name| (name.to_string(), Look::default())).collect();
        let mut manifest = Manifest::default();
        write(&faces, &mut manifest);
        manifest.reactions.into_iter().map(|(name, reaction)| (reaction.on, reaction.tier, name)).collect()
    }

    #[test]
    fn faces_find_their_events() {
        use Trigger::*;
        let (small, big) = (Some(Tier::Small), Some(Tier::Big));
        let own = |list: &[(Trigger, Option<Tier>, &str)]| -> Vec<(Trigger, Option<Tier>, String)> {
            list.iter().map(|(on, tier, name)| (*on, *tier, name.to_string())).collect()
        };
        assert_eq!(moods(&[]), []);
        // Every face once, and closed eyes where nothing fits.
        assert_eq!(
            moods(&["Smile", "Anger", "Sad", "Surprise", "Madeleine"]),
            own(&[
                (LowHealth, None, "Sad"),
                (Burning, None, "Surprise"),
                (Attacking, None, "Anger"),
                (Killing, None, "Smile"),
                (Damaged, None, "Surprise 2"),
                (Sleeping, None, "Eyes closed"),
                (Dead, None, "Eyes closed 2"),
            ])
        );
        let russian = moods(&["Улыбка", "Радость", "Грусть", "Злость", "Удивление", "Боль", "Сонная", "Сон"]);
        let expected = [
            (LowHealth, None, "Грусть"),
            (Burning, None, "Удивление"),
            (Attacking, None, "Злость"),
            (Killing, None, "Радость"),
            (Damaged, small, "Боль"),
            (Damaged, big, "Удивление 2"),
            (Dying, None, "Боль 2"),
            (Sleeping, None, "Сон"),
            (Dead, None, "Сон 2"),
        ];
        assert_eq!(russian, own(&expected));
    }
    #[test]
    fn faces_without_names_are_known_by_their_shapes() {
        let face = |name: &str, shapes: &[(&str, f32)]| {
            let shapes = shapes.iter().map(|(shape, weight)| (shape.to_string(), *weight)).collect();
            (name.to_owned(), Look { shapes, ..Look::default() })
        };
        let faces = [
            face("EMOTE 1", &[("Mouth_Sad", 0.6), ("Brow_Pos_Down", 1.0)]),
            face("EMOTE 2", &[("Mouth_Sad", 1.0), ("Eye_Sad", 0.5)]),
            // One eye smiles and the other cries.
            face("EMOTE 3", &[("Mouth_Smile", 0.8), ("Exp_Tear", 1.0)]),
            face("EMOTE 4", &[("Mouth_Smile", 0.7), ("\u{2212}Brow_Angry", 1.0), ("vrc.v_oh", 1.0)]),
        ];
        let mut manifest = Manifest::default();
        write(&faces, &mut manifest);
        let found: Vec<_> = manifest.reactions.iter().map(|(name, reaction)| (reaction.on, name.as_str())).collect();
        use Trigger::*;
        assert_eq!(found, [(LowHealth, "EMOTE 2"), (Killing, "EMOTE 4"), (Sleeping, "Eyes closed"), (Dead, "Eyes closed 2")]);
    }
}
