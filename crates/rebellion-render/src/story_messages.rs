//! Story events as messages in the Message window.
//!
//! The original shows a story event as a message: R2-D2 files it, its
//! category lights on the alert bar, and the Message window's
//! single-message mode (`FUN_00469de0`) draws its picture above its text
//! (`FUN_0046a320`). Each message class builds its own picture in its
//! vtable slot `+0x14` (`ghidra/notes/message-index-rows.md`).

use std::collections::HashMap;

use rebellion_core::events::{EventAction, EVT_CHARACTER_FORCE, EVT_LUKE_DAGOBAH};
use rebellion_core::ids::{CharacterKey, DatId};
use rebellion_core::world::GameWorld;

use crate::cockpit::CockpitFaction;
use crate::message_log::{
    GameMessage, MessageCategory, MessagePicture, MessageRail, RailAudience, StoryMovie,
};
use crate::message_sound::{Bounty, MessageSounds};
use crate::system_window::character_mini_resource_id;

/// The category story messages are filed under: the Mission rail, bit
/// `0x10`, which the story classes' constructors take from `FUN_0048af30`
/// (Luke Goes to Dagobah `FUN_0048d070`, Force Growth `FUN_0048ed00`,
/// Future Jedi `FUN_0048f0e0`, Jabba `FUN_00490250`).
///
/// port: story events without a recovered message class use the same bit.
pub const STORY_RAIL: MessageRail = MessageRail::Mission;

/// The original message class a port story event is posted as, where the
/// class is recovered and the port's event means the same thing
/// (`ghidra/notes/message-index-rows.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoryClass {
    /// Notification `0x221`, `FUN_0048d190`.
    LukeGoesToDagobah,
    /// Notification `0x1e1`, `FUN_0048ed80`.
    ForceGrowth,
    /// Notification `0x362` for Leia, `FUN_0048f1e0`'s `0x71d8` branch.
    LeiaUsesForce,
    /// Notification `0x1e0` case 5, `FUN_00490340`: a character taken at
    /// Jabba's palace.
    JabbaCaptures,
}

impl StoryClass {
    /// The title and body, TEXTSTRA `RT_RCDATA` ids.
    #[must_use]
    pub const fn text_ids(self) -> (u16, u16) {
        match self {
            Self::LukeGoesToDagobah => (0x71b8, 0x71b9),
            Self::ForceGrowth => (0x7180, 0x7181),
            Self::LeiaUsesForce => (0x71d8, 0x71d9),
            Self::JabbaCaptures => (0x7156, 0x7157),
        }
    }

    /// The STRATEGY picture: the class's background, and the subject's
    /// portrait where the class shows one.
    #[must_use]
    pub fn picture(self, side: CockpitFaction, subject: Option<(DatId, bool)>) -> MessagePicture {
        let portrait = subject.and_then(|(dat_id, major)| character_portrait(dat_id, major));
        match self {
            Self::LukeGoesToDagobah => MessagePicture {
                background: 0x421,
                foreground: None,
            },
            Self::ForceGrowth | Self::LeiaUsesForce => MessagePicture {
                background: side_background(side),
                foreground: portrait,
            },
            Self::JabbaCaptures => MessagePicture {
                background: 0x429,
                foreground: None,
            },
        }
    }
}

/// The message class a fired port story event is posted as.
///
/// `0x221` and `0x1e1` share the original's ids. Leia's Force discovery is
/// the trainer's `0x362` (`force_user_discovered`). Jabba's
/// capture is posted by [`jabba_captures_message`] since the port's own
/// `0x387` went (save v77). The port's Final Battle
/// (`0x220`) fires as the battle begins and the original's message
/// (`FUN_0048e3c0`) reports its outcome, so it has no class.
#[must_use]
pub fn story_class(event_id: u32) -> Option<StoryClass> {
    match event_id {
        EVT_LUKE_DAGOBAH => Some(StoryClass::LukeGoesToDagobah),
        EVT_CHARACTER_FORCE => Some(StoryClass::ForceGrowth),
        _ => None,
    }
}

/// The character a story message is about: the first one its event's
/// actions name. The port's Force Growth milestone names none and is
/// Luke's (`story_events::define_story_events`).
#[must_use]
pub fn story_subject(
    world: &GameWorld,
    class: StoryClass,
    actions: &[EventAction],
) -> Option<CharacterKey> {
    actions
        .iter()
        .find_map(|action| match action {
            EventAction::CaptureCharacter { character, .. } => Some(*character),
            _ => None,
        })
        .or_else(|| {
            (class == StoryClass::ForceGrowth)
                .then(|| {
                    world
                        .characters
                        .iter()
                        .find(|(_, character)| character.name.to_lowercase().contains("luke"))
                        .map(|(key, _)| key)
                })
                .flatten()
        })
}

/// The message a fired story event posts: filed under [`STORY_RAIL`] for
/// both sides and, where its class is recovered, titled, worded and
/// pictured as the original's (`port_text` stays otherwise).
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "The event, the world it names, the player's side and the text table are all inputs."
)]
pub fn story_message(
    world: &GameWorld,
    event_id: u32,
    actions: &[EventAction],
    port_text: String,
    tick: u64,
    side: CockpitFaction,
    texts: &HashMap<u16, String>,
    category: MessageCategory,
) -> GameMessage {
    let message =
        GameMessage::new(tick, port_text, category).on_rail(STORY_RAIL, RailAudience::Both);
    let Some(class) = story_class(event_id) else {
        return message;
    };
    let subject = story_subject(world, class, actions).and_then(|key| world.characters.get(key));
    class_message(message, class, subject, side, texts)
}

/// A story message of `class` about `subject`: its TEXTSTRA title and body,
/// its picture, its advisor event and its sounds.
fn class_message(
    mut message: GameMessage,
    class: StoryClass,
    subject: Option<&rebellion_core::world::Character>,
    side: CockpitFaction,
    texts: &HashMap<u16, String>,
) -> GameMessage {
    let parameters: Vec<MessageParameter<'_>> = subject
        .map(|character| MessageParameter::Character {
            name: &character.name,
            // The Force ranking reads the Force level +0x8c (FUN_004eee40).
            force_ranking: crate::status_window::force_ranking(character.force_level()),
        })
        .into_iter()
        .collect();
    if let Some((title, body)) = story_text(class, texts, &parameters) {
        message.text = body;
        message = message.with_title(title);
    }
    // The classes' +0x28 (advisor-briefing.md, "The events"): Luke's
    // Dagobah 0x16 (FUN_0048d190), the speaker map for Force Growth and
    // Leia (FUN_0048ed80, FUN_0048f1e0), the capture's for Jabba's
    // (FUN_00490340).
    let event = match class {
        StoryClass::LukeGoesToDagobah => 0x16,
        StoryClass::ForceGrowth | StoryClass::LeiaUsesForce => character_speaker_event(subject),
        StoryClass::JabbaCaptures => subject.map_or(0x15, captured_event),
    };
    let mut picture = class.picture(
        side,
        subject.map(|character| (character.dat_id, character.is_major)),
    );
    // FUN_004c5000 asks the subject's own picture (vtable +0x30): Luke
    // after Dagobah is the Jedi Knight's (FUN_0056f550), as A0
    // alliance-game2/luke-force-growth shows.
    if picture.foreground.is_some() {
        picture.foreground = subject.and_then(character_portrait_of);
    }
    let alliance = side == CockpitFaction::Alliance;
    let sounds = match class {
        StoryClass::LukeGoesToDagobah => MessageSounds::luke_to_dagobah(),
        StoryClass::ForceGrowth => MessageSounds::force_growth(
            alliance,
            subject.map_or(0, |character| character.dat_id.index()),
            subject.is_some_and(|character| character.dagobah_completed),
        ),
        // FUN_0048f1e0 voices the trainer, whom the event does not name.
        StoryClass::LeiaUsesForce => MessageSounds::future_jedi(alliance, 0),
        StoryClass::JabbaCaptures => MessageSounds::jabba_captures(),
    };
    message
        .with_picture(picture)
        .with_advisor_event(event)
        .with_sounds(sounds)
}

/// Notification `0x1e1`, Force Growth (`FUN_0048ed80`), as the player reads
/// it: a character's Force (`+0x8c`) changed from `old` to `new`. Every
/// change of the Force goes through `FUN_004ee0d0`, which syncs the side
/// views (`FUN_004f0220`) and so posts `0x1e1` (`FUN_004f1e00`, slot
/// `+0x394`) with both values. `FUN_0048ed80` builds the message only for a
/// character (family `0x30..=0x3b`) whose old and new Force are both above
/// 0, and only for the reader of the character's own side (`+0x20` against
/// `FUN_004edc80`), so it is filed for that side alone. A minor character (family above `0x37`) speaks as
/// advisor event `0x15`. A0 2026-11-16-edited-saves/x-58, x-60: "Jan
/// Dodonna Force Growth" after a Jedi Training ("My ranking is Trainee.").
#[must_use]
pub fn force_growth_message(
    world: &GameWorld,
    character: CharacterKey,
    old: u32,
    new: u32,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let subject = world.characters.get(character)?;
    if old == 0 || new == 0 || old == new {
        return None;
    }
    let alliance = subject.is_alliance;
    let side = if alliance {
        CockpitFaction::Alliance
    } else {
        CockpitFaction::Empire
    };
    let message = class_message(
        GameMessage::new(tick, String::new(), MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::side(alliance)),
        StoryClass::ForceGrowth,
        Some(subject),
        side,
        texts,
    );
    // FUN_0048ed80's +0x28: 0x15 for a minor character.
    let message = if subject.is_major {
        message
    } else {
        message.with_advisor_event(0x15)
    };
    Some(message)
}

/// Notification `0x221`, Luke Goes to Dagobah (`FUN_0048d190`): built for
/// the Alliance view (`+0x20` == 1) once Luke's mission is the Dagobah one
/// (family `0x71`), titled and worded from TEXTSTRA `0x71b8`/`0x71b9` on
/// picture `0x421`.
#[must_use]
pub fn luke_goes_to_dagobah(tick: u64, texts: &HashMap<u16, String>) -> Option<GameMessage> {
    let (title, body) = story_text(StoryClass::LukeGoesToDagobah, texts, &[])?;
    Some(
        GameMessage::new(tick, body, MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::Alliance)
            // Kind 8 (vtable +0x10 0x48ad30): Display grey.
            .plain()
            .with_title(title)
            .with_picture(StoryClass::LukeGoesToDagobah.picture(CockpitFaction::Alliance, None))
            // FUN_0048d190 writes 0x16.
            .with_advisor_event(0x16)
            .with_sounds(MessageSounds::luke_to_dagobah()),
    )
}

/// Notification `0x210`, Luke Leaves Dagobah (`FUN_0048d0f0`): when Luke's
/// `DagobahCompleted` is set, for the Alliance view only, TEXTSTRA
/// `0x71ba`/`0x71bb` on background `0x412` with Luke's portrait
/// (`FUN_004f3e50(1)`, `FUN_004c5000`).
#[must_use]
pub fn luke_leaves_dagobah(
    world: &GameWorld,
    luke: CharacterKey,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let luke = world.characters.get(luke)?;
    let title = fill_message_text(texts.get(&0x71ba)?, &[]);
    let body = fill_message_text(texts.get(&0x71bb)?, &[]);
    Some(
        GameMessage::new(tick, body, MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::Alliance)
            // Kind 8 (vtable +0x10 0x48ad30): Display grey.
            .plain()
            .with_title(title)
            .with_picture(MessagePicture {
                background: 0x412,
                foreground: character_portrait_of(luke),
            })
            // FUN_0048d0f0 writes 0x16.
            .with_advisor_event(0x16)
            .with_sounds(MessageSounds::luke_leaves_dagobah()),
    )
}

/// GNPRTB 2581 (`DAT_006b90dc`) = 100: the Force level at which a trainer
/// may train others (`FUN_004ed310` -> `FUN_0053eb90`), the rank of Jedi
/// Knight.
const GNPRTB_TRAINING_FORCE: u16 = 2581;

/// Leia's record (`0x31000241`), tested by `FUN_0048f1e0`.
const LEIA: u32 = 0x241;

/// Notification `0x362`, `CharacterForceUserDiscoveredKeyNotif`, which the
/// discoverer field `+0xa4` sends when a trainer finds `found`'s Force
/// (timer `0x389`, `FUN_004f0940`). Its builder `FUN_0048f1e0`:
///
/// - shows only to the trainer's side (`FUN_004edc80`), on the side's
///   background (`(side != 1) + 0x412`);
/// - for Leia (`0x31000241`), "Leia Uses Force" (TEXTSTRA `0x71d8` /
///   `0x71d9`) with her portrait;
/// - for anyone else, "Future Jedi Discovered" (`0x7178`) with the
///   trainer's portrait (`FUN_004c5000`), the trainer telling of `found`
///   (`{1:1}`): `0x7179` (train now) when the trainer trains Jedi at Force
///   GNPRTB 2581 (100) or more (`FUN_004ed310`), else `0x717a` (once a
///   Jedi Knight).
///
/// Its sounds are `0x47c + (side != 1)` and the trainer's voice
/// ([`MessageSounds::future_jedi`]). port: the message keeps the Mission
/// rail of the story classes (`FUN_0048f0e0`).
#[must_use]
pub fn force_user_discovered(
    world: &GameWorld,
    trainer: CharacterKey,
    found: CharacterKey,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let teacher = world.characters.get(trainer)?;
    let pupil = world.characters.get(found)?;
    let (side, audience) = if teacher.is_alliance {
        (CockpitFaction::Alliance, RailAudience::Alliance)
    } else if teacher.is_empire {
        (CockpitFaction::Empire, RailAudience::Empire)
    } else {
        return None;
    };
    let (title, body, speaker) = if pupil.dat_id.index() == LEIA {
        (0x71d8, 0x71d9, pupil)
    } else {
        let knight = i64::from(teacher.force_level())
            >= i64::from(
                world
                    .gnprtb
                    .value(GNPRTB_TRAINING_FORCE, world.difficulty_index),
            );
        let body = if teacher.is_jedi_trainer && knight {
            0x7179
        } else {
            0x717a
        };
        (0x7178, body, teacher)
    };
    let parameters = [
        MessageParameter::Character {
            name: &pupil.name,
            force_ranking: crate::status_window::force_ranking(pupil.force_level()),
        },
        MessageParameter::Character {
            name: &teacher.name,
            force_ranking: crate::status_window::force_ranking(teacher.force_level()),
        },
    ];
    let title = fill_message_text(texts.get(&title)?, &parameters);
    let body = fill_message_text(texts.get(&body)?, &parameters);
    Some(
        GameMessage::new(tick, body, MessageCategory::Event)
            .on_rail(STORY_RAIL, audience)
            .with_title(title)
            .with_picture(MessagePicture {
                background: side_background(side),
                foreground: character_portrait_of(speaker),
            })
            // FUN_0048f1e0's speaker map on the same character.
            .with_advisor_event(character_speaker_event(Some(speaker)))
            // Its +0x32 switches on the trainer in both branches.
            .with_sounds(MessageSounds::future_jedi(
                teacher.is_alliance,
                teacher.dat_id.index(),
            ))
            // Class 0x0065b520's slot +0x30 is FUN_006158b0: it never
            // expires.
            .with_lifetime(crate::message_log::MessageLifetime::Kept)
            // Its slot +0x10 is the generic 0x5a6730 (kind 3), so
            // FUN_004697b0 lights Display; FUN_0048f1e0 sets no object
            // (+0x5c), so FUN_00467f10's press goes nowhere. A0
            // research-display/08-future-jedi shows it lit.
            .with_unplaced_target(),
    )
}

/// Luke's (`0x32000242`), Vader's (`0x35000281`) and the Emperor's
/// (`0x34000280`) records, which `FUN_0048d7f0` tests with Leia's.
const LUKE: u32 = 0x242;
const VADER: u32 = 0x281;
const EMPEROR: u32 = 0x280;

/// What the encounter class (vtable `0x65b408`) gathered over a day: each
/// notification `0x360` (`CharacterEncounterKeyNotif`, an `Encounter` key
/// set or cleared) files its character by side, the Alliance's at `+0x68`
/// and the Empire's at `+0x6c` (`FUN_0048d9a0`), the last one winning; and
/// `0x211` (`LukeKnowsHeritageNotif`) sets bit 0 (`FUN_0048d7f0`).
///
/// port: the class builds on notification 2, once a day; the port builds
/// once per mission advance, which runs the day's tick events together.
/// The Final Battle bit (`0x220`, `FUN_0048e3c0`) is not gathered: the
/// port's own `0x220` story event is not the original's notification.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EncounterNotes {
    alliance: Option<CharacterKey>,
    empire: Option<CharacterKey>,
    /// `+0x64` bit `0x10000000`: a notified object was no character of
    /// either side, so the class shows nothing.
    suppressed: bool,
    /// `+0x64` bit 0.
    heritage: bool,
}

impl EncounterNotes {
    /// Gather a mission advance's encounter notifications: the member's
    /// key, then the defender's (`FUN_0055ff60`), or the partner's
    /// (`FUN_00560200`), and Luke's `KnowsHeritage` (`FUN_0056f650`).
    #[must_use]
    pub fn gather(world: &GameWorld, effects: &[rebellion_core::missions::MissionEffect]) -> Self {
        use rebellion_core::missions::MissionEffect;
        let mut notes = Self::default();
        for effect in effects {
            match effect {
                MissionEffect::EncounterBegan {
                    member, defender, ..
                } => {
                    notes.file(world, *member);
                    notes.file(world, *defender);
                }
                MissionEffect::EncounterEnded { member, partner } => {
                    notes.file(world, *member);
                    notes.file(world, *partner);
                }
                MissionEffect::HeritageLearned { .. } => notes.heritage = true,
                _ => {}
            }
        }
        notes
    }

    /// `FUN_0048d9a0`: side 1 at `+0x68`, side 2 at `+0x6c`
    /// (`FUN_004edc80`); anything else suppresses the message.
    fn file(&mut self, world: &GameWorld, character: CharacterKey) {
        match world.characters.get(character) {
            Some(c) if c.is_alliance => self.alliance = Some(character),
            Some(c) if c.is_empire => self.empire = Some(character),
            _ => self.suppressed = true,
        }
    }

    /// `FUN_0048d7f0` on notification 2: for an Alliance Luke or Leia and
    /// an Empire Vader or Emperor, Luke Discovers His Heritage
    /// (`FUN_0048dc50`) when bit 0 is set, else Character Confronts
    /// character (`FUN_0048df20`); for any other pair, Force user Detects
    /// Enemy (`FUN_0048e1d0`), one per side. Each side's view builds its
    /// own message (`+0x40` = 1).
    #[must_use]
    pub fn messages(
        &self,
        world: &GameWorld,
        missions: &rebellion_core::missions::MissionState,
        tick: u64,
        texts: &HashMap<u16, String>,
    ) -> Vec<GameMessage> {
        if self.suppressed {
            return Vec::new();
        }
        let (Some(alliance), Some(empire)) = (self.alliance, self.empire) else {
            return Vec::new();
        };
        let (Some(a), Some(e)) = (world.characters.get(alliance), world.characters.get(empire))
        else {
            return Vec::new();
        };
        let jedi_pair =
            matches!(a.dat_id.index(), LUKE | LEIA) && matches!(e.dat_id.index(), VADER | EMPEROR);
        if jedi_pair {
            let built = if self.heritage {
                heritage_message(
                    a,
                    e,
                    taken_to_emperor(world, missions, alliance, empire),
                    tick,
                    texts,
                )
            } else {
                confrontation_message(a, e, tick, texts)
            };
            return built.into_iter().collect();
        }
        [
            (CockpitFaction::Alliance, RailAudience::Alliance, a, e),
            (CockpitFaction::Empire, RailAudience::Empire, e, a),
        ]
        .into_iter()
        .filter_map(|(side, audience, own, enemy)| {
            detects_enemy_message(side, audience, own, enemy, tick, texts)
        })
        .collect()
    }
}

/// The Final Battle (`FUN_0048e3c0`), which the encounter class builds
/// when `0x220` (`MissionMgrFinalBattleNotif`) set its bit `0x10`, for each
/// side: title `0x71e0`, body `0x71e1` with Luke free (he overcame the
/// Emperor) or `0x71e2` with him captured, on background `0x428` once
/// Luke's `DagobahCompleted` (`+0xb0` bit 8) is set, else `0x427`, with
/// its sounds ([`MessageSounds::final_battle`]).
#[must_use]
pub fn final_battle_message(
    world: &GameWorld,
    luke: CharacterKey,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let luke = world.characters.get(luke)?;
    let title = fill_message_text(texts.get(&0x71e0)?, &[]);
    let body_id = if luke.is_captive { 0x71e2 } else { 0x71e1 };
    let body = fill_message_text(texts.get(&body_id)?, &[]);
    Some(
        GameMessage::new(tick, body, MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::Both)
            .with_title(title)
            .with_picture(MessagePicture {
                background: if luke.dagobah_completed { 0x428 } else { 0x427 },
                foreground: None,
            })
            .with_sounds(MessageSounds::final_battle(luke.dagobah_completed)),
    )
}

/// Jabba Captures (`FUN_00490340` case 5): notification `0x1e0` for a
/// character captured with Jabba's Palace (`0x98000481`) as its captor,
/// the Palace mission's failed rescuer (`FUN_0056e870`). TEXTSTRA
/// `0x7156` / `0x7157` name it (`+0x30`) on background `0x429`.
///
/// Its sound is `0x478`. Posted to both sides, as the class's case 5
/// reads no side: A0 2026-11-18-edited-saves-9 c-08, c-09 (457ba1e94604,
/// c4cd5029694e) show the Empire reading the Alliance's text.
#[must_use]
pub fn jabba_captures_message(
    character: &rebellion_core::world::Character,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let class = StoryClass::JabbaCaptures;
    let (title, body) = class.text_ids();
    let parameters = [MessageParameter::Named {
        name: &character.name,
    }];
    Some(
        GameMessage::new(
            tick,
            fill_message_text(texts.get(&body)?, &parameters),
            MessageCategory::Event,
        )
        .on_rail(STORY_RAIL, RailAudience::Both)
        .with_title(fill_message_text(texts.get(&title)?, &parameters))
        .with_picture(class.picture(CockpitFaction::Alliance, None))
        .with_advisor_event(captured_event(character))
        .with_sounds(MessageSounds::jabba_captures()),
    )
}

/// Character Captured (`FUN_00490340` cases 3 and 4): notification `0x1e0`
/// for a character a side takes captive at `system`. The class tests the
/// captive's side (`FUN_004edc80`) against the reader (`+0x20`): the
/// reader's own captive is case 3, TEXTSTRA `0x7158` "{1} Captured" /
/// `0x7159` "{1} was captured by the {3} at {2}." with the captor's side;
/// the enemy's captive is case 4, `0x715a` / `0x715b` "{1} was captured at
/// {2}.". The background is `0x418` for a captive of side 1, else `0x419`,
/// and the speaker is the captive's ([`captured_event`]).
///
/// A0 empire-clean/31-needa-captured (a new Easy Empire game): the Empire
/// reads "Needa was captured by the Alliance at Umgul." over `0x419`.
/// messages-day633/capture-palpatine reads the same case for the Emperor;
/// that save builds its messages for the Empire behind an Alliance
/// cockpit. port: the Jabba case 5 is [`jabba_captures_message`]. Han with
/// `+0xb0` bit 2 ([`Character::bounty_captured`]) gets no message.
///
/// [`Character::bounty_captured`]: rebellion_core::world::Character::bounty_captured
#[must_use]
pub fn captured_message(
    at: Option<rebellion_core::ids::SystemKey>,
    character: &rebellion_core::world::Character,
    captor_is_alliance: bool,
    system: &str,
    reader: CockpitFaction,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    // FUN_00490340 (0x490690): Han Solo (0x33000243) taken by the bounty
    // hunters (+0xb0 bit 2) gets no message; FUN_0048fa00 reports him.
    if character.dat_id.index() == 0x243 && character.bounty_captured {
        return None;
    }
    let reader_is_alliance = reader == CockpitFaction::Alliance;
    let (title, body) = if character.is_alliance == reader_is_alliance {
        (0x7158, 0x7159)
    } else {
        (0x715a, 0x715b)
    };
    let parameters = [
        MessageParameter::Named {
            name: &character.name,
        },
        MessageParameter::Named { name: system },
        side_parameter(captor_is_alliance, texts),
    ];
    let audience = if reader_is_alliance {
        RailAudience::Alliance
    } else {
        RailAudience::Empire
    };
    let mut message = GameMessage::new(
        tick,
        fill_message_text(texts.get(&body)?, &parameters),
        MessageCategory::Event,
    )
    .on_rail(STORY_RAIL, audience)
    .with_title(fill_message_text(texts.get(&title)?, &parameters))
    .with_picture(MessagePicture {
        background: if character.is_alliance { 0x418 } else { 0x419 },
        foreground: None,
    })
    .with_advisor_event(captured_event(character))
    .with_sounds(MessageSounds::captured());
    // The message has a target, so the index's Display is lit (A0
    // messages-day633/capture-palpatine). port: it goes to the system the
    // capture took place at.
    message.system = at;
    Some(message)
}

/// A character's health as Character Health reports it (`FUN_0048fdf0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterHealth {
    Injured,
    Healed,
    Killed,
}

/// Character Health (`FUN_0048fdf0`, notification `0x106`): TEXTSTRA
/// `0x7160` "{1} Injured" / `0x7161` "{1} has been injured.", `0x7162`
/// "{1} Healed" / `0x7163` "{1} has been healed of all injuries.", or for
/// a destroyed character `0x7164` "{1} Killed" / `0x7365` "{1} has been
/// killed.". Returns the title and body.
#[must_use]
pub fn character_health_texts(
    name: &str,
    health: CharacterHealth,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let (title, body) = match health {
        CharacterHealth::Injured => (0x7160, 0x7161),
        CharacterHealth::Healed => (0x7162, 0x7163),
        CharacterHealth::Killed => (0x7164, 0x7365),
    };
    let parameters = [MessageParameter::Named { name }];
    Some((
        fill_message_text(texts.get(&title)?, &parameters),
        fill_message_text(texts.get(&body)?, &parameters),
    ))
}

/// Character Escaped (`FUN_00490340` cases 1 and 2): notification `0x1e0`
/// with the character's escape flag (`+0x98`) set, for a captive leaving
/// its captor at `system`. The class makes the same side test as for a
/// capture: the escapee's own side reads case 1, TEXTSTRA `0x715c` "{1}
/// Escaped" / `0x715d` "{1} escaped from the {3} at {2}." with the captor's
/// side; the captor's side reads case 2, `0x715e` / `0x715f` "{1} has
/// escaped from imprisonment at {2}.". Both stand on background `0x405`. A
/// major escapee speaks: Mon Mothma `0x26`, Leia `0x18`, Luke `0x25`, Han
/// `0x19`, the Emperor `0x27`, Vader `0x28`; any other `0x24` on its own
/// side.
///
/// hyp: the side test reads the escapee's side before it changes hands
/// (A0 empire-clean/31 settles it for a capture); no escape is captured
/// in A0. A minor escapee's case 2 sets no event (port: none).
#[must_use]
pub fn escaped_message(
    character: &rebellion_core::world::Character,
    captor_is_alliance: bool,
    system: &str,
    reader: CockpitFaction,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let reader_is_alliance = reader == CockpitFaction::Alliance;
    let captors = reader_is_alliance == captor_is_alliance;
    let (title, body) = if captors {
        (0x715e, 0x715f)
    } else {
        (0x715c, 0x715d)
    };
    let parameters = [
        MessageParameter::Named {
            name: &character.name,
        },
        MessageParameter::Named { name: system },
        side_parameter(captor_is_alliance, texts),
    ];
    let audience = if reader_is_alliance {
        RailAudience::Alliance
    } else {
        RailAudience::Empire
    };
    let event = match (character.is_major, character.dat_id.index()) {
        (true, 0x240) => 0x26,
        (true, 0x241) => 0x18,
        (true, 0x242) => 0x25,
        (true, 0x243) => 0x19,
        (true, 0x280) => 0x27,
        (true, 0x281) => 0x28,
        _ if captors => 0,
        _ => 0x24,
    };
    Some(
        GameMessage::new(
            tick,
            fill_message_text(texts.get(&body)?, &parameters),
            MessageCategory::Event,
        )
        .on_rail(STORY_RAIL, audience)
        .with_title(fill_message_text(texts.get(&title)?, &parameters))
        .with_picture(crate::message_pictures::escaped())
        .with_advisor_event(event)
        .with_sounds(MessageSounds::escaped(
            !captors,
            character.dat_id.index(),
            character.dagobah_completed,
        )),
    )
}

/// Character Discovers Traitor (`FUN_0048c9c0`): notification `0x361`,
/// a character's TraitorDiscovered key set to a traitor (`FUN_00588e80`).
/// The discoverer's side reads TEXTSTRA `0x71e8` "{1:1} Discovers Traitor"
/// / `0x71e9` with the traitor (2) and the other side's name (3,
/// `FUN_004f3dd0`), on its side background with the discoverer's portrait.
///
/// port: the side names are "Alliance" and "Empire" (the side records'
/// `+0x30` names are not loaded). Its sounds: `0x47c + (side != 1)` and the
/// discoverer's voice ([`MessageSounds::discovers_traitor`]).
#[must_use]
pub fn discovers_traitor_message(
    discoverer: &rebellion_core::world::Character,
    traitor: &rebellion_core::world::Character,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let (side, audience, other) = if discoverer.is_alliance {
        (CockpitFaction::Alliance, RailAudience::Alliance, "Empire")
    } else {
        (CockpitFaction::Empire, RailAudience::Empire, "Alliance")
    };
    let parameters = [
        MessageParameter::Named {
            name: &discoverer.name,
        },
        MessageParameter::Named {
            name: &traitor.name,
        },
        MessageParameter::Named { name: other },
    ];
    Some(
        GameMessage::new(
            tick,
            fill_message_text(texts.get(&0x71e9)?, &parameters),
            MessageCategory::Event,
        )
        .on_rail(STORY_RAIL, audience)
        .with_title(fill_message_text(texts.get(&0x71e8)?, &parameters))
        .with_picture(MessagePicture {
            background: side_background(side),
            foreground: character_portrait_of(discoverer),
        })
        // FUN_0048c9c0's speaker map on the discoverer.
        .with_advisor_event(character_speaker_event(Some(discoverer)))
        .with_sounds(MessageSounds::discovers_traitor(
            discoverer.is_alliance,
            discoverer.dat_id.index(),
            discoverer.dagobah_completed,
        )),
    )
}

/// Rescue Attempt (`FUN_0048c4c0`): notification `0x200`
/// (`RoleEnrouteActiveNotif`), a character setting out (EnrouteActive)
/// whose second key, at record `+0x2c`, is a Palace mission (family
/// `0x64`, checked at `0x48c5d9`). The Alliance alone reads TEXTSTRA
/// `0x71ea` / `0x71eb` with the rescuer's name, on its side background
/// (`0x412`) with the rescuer's portrait (`FUN_004c5000`).
///
/// Its sounds: `0x47c` and the rescuer's voice
/// ([`MessageSounds::rescue_attempt`]).
#[must_use]
pub fn rescue_attempt_message(
    rescuer: &rebellion_core::world::Character,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let parameters = [MessageParameter::Named {
        name: &rescuer.name,
    }];
    Some(
        GameMessage::new(
            tick,
            fill_message_text(texts.get(&0x71eb)?, &parameters),
            MessageCategory::Event,
        )
        // FUN_0048c3a0 sets no category (+0x34 stays 0, FUN_004c4d90): no
        // row icon, listed under All Messages alone. A0 2026-11-18-edited-
        // saves-7 b-03/b-11: the Rescue Attempt rows have no icon, the
        // Jabba and Injured rows the Mission one; b-06 has none left of
        // its title.
        .on_rail(MessageRail::Unfiled, RailAudience::Alliance)
        // Kind 8 (vtable +0x10 0x48ad30): Display grey.
        .plain()
        .with_title(fill_message_text(texts.get(&0x71ea)?, &parameters))
        .with_picture(MessagePicture {
            background: side_background(CockpitFaction::Alliance),
            foreground: character_portrait_of(rescuer),
        })
        // FUN_0048c4c0's speaker map on the rescuer (+0x68).
        .with_advisor_event(character_speaker_event(Some(rescuer)))
        .with_sounds(MessageSounds::rescue_attempt(
            true,
            rescuer.dat_id.index(),
            rescuer.dagobah_completed,
        )),
    )
}

/// Notification `0x128`, a change of the victory conditions word
/// (`ghidra/notes/victory-conditions.md`), for the player whichever side:
///
/// - Alliance Headquarters Destroyed (`FUN_0048e5a0`) when the new word
///   has bit `0x1`: MDATA.102 (`+0x5c` = `0x73`) under TEXTSTRA `0x7189`;
/// - Coruscant Captured (`FUN_0048f790`) while Coruscant is the
///   Alliance's (bit `0x100`): MDATA.103 (`0x74`) under `0x7171`.
///
/// Neither builder has a once flag, yet the original shows each film only
/// as its bit turns on: A0 2026-11-23 (edited saves part 13, c-05, c-16
/// .. c-19) took Coruscant on day 75 with MDATA.103, then captured Vader
/// for real on day 181, a change that ended the game with bit `0x100`
/// still set, and went from the capture straight to MDATA.105 with no
/// 103. The HQ film too: part 13d (f-11..f-17) played MDATA.102 when the
/// Empire destroyed the HQ on day 1144, the game ran on, and the change
/// that ended it on day 1166 went to MDATA.107 with no second 102. Where
/// the repeat is dropped is not traced. Both are
/// story movies, not messages ([`StoryMovie`]); their titles `0x7188` /
/// `0x7170` show nowhere.
#[must_use]
pub fn victory_conditions_movies(
    old: u32,
    new: u32,
    texts: &HashMap<u16, String>,
) -> Vec<StoryMovie> {
    let word = new & !old;
    let movie = |movie: u32, body: u16| {
        Some(StoryMovie {
            movie,
            caption: texts.get(&body)?.clone(),
        })
    };
    let mut out = Vec::new();
    if word & rebellion_core::victory::WORD_HQ_LOST != 0 {
        out.extend(movie(102, 0x7189));
    }
    if word & rebellion_core::victory::WORD_CORUSCANT_ALLIANCE != 0 {
        out.extend(movie(103, 0x7171));
    }
    out
}

/// Emperor Arrives at Coruscant (`FUN_0048ce80`): notification `0x230`
/// with its argument set, as `SeatOfPower` is set. The Empire alone reads
/// TEXTSTRA `0x71c8` / `0x71c9` on background `0x42c`.
///
/// It speaks `0x1a` and plays `0x47b` with the voice list `0x130`.
#[must_use]
pub fn emperor_arrives_message(tick: u64, texts: &HashMap<u16, String>) -> Option<GameMessage> {
    Some(
        GameMessage::new(tick, texts.get(&0x71c9)?.clone(), MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::Empire)
            .with_title(texts.get(&0x71c8)?.clone())
            .with_picture(MessagePicture {
                background: 0x42c,
                foreground: None,
            })
            // FUN_0048ce80 writes 0x1a.
            .with_advisor_event(0x1a)
            .with_sounds(MessageSounds::emperor_arrives()),
    )
}

/// Killed by Imperial Assassins (`FUN_0048b050`): notification `0x306`,
/// which `FUN_004fc080` posts for an object destroyed with reason 7 (the
/// assassination's injury), with the object and its location. TEXTSTRA
/// `0x7208` / `0x7209` name the character (1) and the system around its
/// location (3), on background `0x42e`, for the Alliance only.
///
/// Its sound is `0x474`, its speaker `0x15`. port: the location is the
/// character's system.
#[must_use]
pub fn assassins_message(
    character: &rebellion_core::world::Character,
    system: &str,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let parameters = [
        MessageParameter::Named {
            name: &character.name,
        },
        MessageParameter::Named { name: system },
        MessageParameter::Named { name: system },
    ];
    Some(
        GameMessage::new(
            tick,
            fill_message_text(texts.get(&0x7209)?, &parameters),
            MessageCategory::Event,
        )
        .on_rail(STORY_RAIL, RailAudience::Alliance)
        // Kind 8 (vtable +0x10 0x48ad30): Display grey.
        .plain()
        .with_title(fill_message_text(texts.get(&0x7208)?, &parameters))
        .with_picture(MessagePicture {
            background: 0x42e,
            foreground: None,
        })
        // FUN_0048b050 writes 0x15.
        .with_advisor_event(0x15)
        .with_sounds(MessageSounds::assassins()),
    )
}

/// Death Star Sabotaged (`FUN_0048d470`): notification `0x305`, which
/// `FUN_004fc080` posts for an object destroyed with reason 6 (sabotage),
/// when the object is of family `0x18`..`0x1b` (the Death Star) and its
/// location stands at a system. A story movie, MDATA.104 (`+0x5c` =
/// `0x72`), under TEXTSTRA `0x71be`, which names the system (1); the title
/// `0x71bd` shows nowhere.
#[must_use]
pub fn death_star_sabotaged_movie(
    system: &str,
    texts: &HashMap<u16, String>,
) -> Option<StoryMovie> {
    let parameters = [MessageParameter::Named { name: system }];
    Some(StoryMovie {
        movie: 104,
        caption: fill_message_text(texts.get(&0x71be)?, &parameters),
    })
}

/// Smuggling (`FUN_00499130`): notification `0x145`, the system's smuggling
/// percent going from `previous` to `percent`, for the viewer's side. It
/// speaks only when one of them is 0: smuggling begins (`percent` not 0) or
/// ends. The system must be held by a side (`+0x24` bits 6..7): on the
/// viewer's own system it reports losses (TEXTSTRA `0x7060`/`0x7064` on
/// beginning, `0x7061`/`0x7065` on ending), on the other side's benefits
/// (`0x7062`/`0x7066`, `0x7063`/`0x7067`). An Alliance system speaks when
/// `previous` is at least 0, an Empire system when it is below 1. Its
/// category mask is `0x001`, Popular Support (`FUN_00499030`,
/// `FUN_0040f340`); its background is `0x3ec` (STRATEGY 1004, A0
/// alliance-game2/smuggling-benefits shows it under "Smuggling
/// Benefits"). Its `+0x30` is `0x44f` as smuggling begins.
#[must_use]
pub fn smuggling_message(
    system: &str,
    holder: Option<rebellion_core::dat::Faction>,
    viewer_is_alliance: bool,
    previous: i32,
    percent: i32,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    use rebellion_core::dat::Faction;
    if previous != 0 && percent != 0 {
        return None;
    }
    let (own, speaks) = match holder? {
        Faction::Alliance => (viewer_is_alliance, previous >= 0),
        Faction::Empire => (!viewer_is_alliance, previous < 1),
        Faction::Neutral => return None,
    };
    if !speaks {
        return None;
    }
    let (title, body) = match (percent != 0, own) {
        (true, true) => (0x7060, 0x7064),
        (true, false) => (0x7062, 0x7066),
        (false, true) => (0x7061, 0x7065),
        (false, false) => (0x7063, 0x7067),
    };
    let parameters = [MessageParameter::Named { name: system }];
    Some(
        GameMessage::new(
            tick,
            fill_message_text(texts.get(&body)?, &parameters),
            MessageCategory::Event,
        )
        .on_rail(
            crate::message_log::MessageRail::PopularSupport,
            RailAudience::side(viewer_is_alliance),
        )
        .with_title(fill_message_text(texts.get(&title)?, &parameters))
        .with_picture(MessagePicture {
            background: 0x3ec,
            foreground: None,
        })
        .with_sounds(MessageSounds::smuggling(percent != 0)),
    )
}

/// A side as a substitution: the Side's text provider (`FUN_0052d920`)
/// reads TEXTSTRA strings `0x4d50` / `0x4d51` (kind 1), `0x4d60` /
/// `0x4d61` (kind 2) and `0x4d70` / `0x4d71` (kind 4), Alliance then Empire.
#[must_use]
pub fn side_parameter(alliance: bool, texts: &HashMap<u16, String>) -> MessageParameter<'_> {
    let text = |alliance_id: u16| {
        texts
            .get(&if alliance {
                alliance_id
            } else {
                alliance_id + 1
            })
            .map_or("", String::as_str)
    };
    MessageParameter::Side {
        name: text(0x4d50),
        full_name: text(0x4d60),
        adjective: text(0x4d70),
    }
}

/// Uprising Begins / Ends (`FUN_00499460`): notification `0x14b` with the
/// system's uprising bit (`+0x88` bit 2). Both sides' classes speak for a
/// system a side holds (`+0x24` bits 6..7), none for a neutral one. A
/// beginning takes TEXTSTRA `0x7030` / `0x7033` ("An uprising has begun on
/// the {1:4} controlled system {2:1}."), an end `0x7031` / `0x7032`; the
/// body's first substitution is the holder. Returns the title and body.
#[must_use]
pub fn uprising_texts(
    system: &str,
    holder: Option<rebellion_core::dat::Faction>,
    begins: bool,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::dat::Faction;
    let alliance = match holder? {
        Faction::Alliance => true,
        Faction::Empire => false,
        Faction::Neutral => return None,
    };
    let (title, body) = if begins {
        (0x7030, 0x7033)
    } else {
        (0x7031, 0x7032)
    };
    let named = MessageParameter::Named { name: system };
    let side = side_parameter(alliance, texts);
    Some((
        fill_message_text(texts.get(&title)?, &[named]),
        fill_message_text(texts.get(&body)?, &[side, named]),
    ))
}

/// Natural Disaster (`FUN_0048e940`): notification `0x154`, then `2`, for
/// the side holding the system only. The title is TEXTSTRA `0x7190`. The
/// body names what was lost: `0x7191` resources only, `0x7192` units only,
/// `0x7193` both; each unit destroyed (a `0x302` of family `0x20`..`0x2f`,
/// `FUN_0048e890`) adds a line `0x719b`. With nothing lost there is no
/// message. Returns the title and body.
///
/// `resources` stands for the class's bits 2 and 4 (`+0x64`): its slot
/// `+0x24` (`FUN_0048e840`) sets bit 4 on `SystemSystemEnergyNotif`
/// (`0x141`) and bit 2 on `SystemSystemRawMaterialNotif` (`0x143`), and bit
/// 1 when the value rose. A disaster only lowers them.
#[must_use]
pub fn disaster_texts(
    system: &str,
    resources: bool,
    units: &[String],
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let body = match (units.is_empty(), resources) {
        (true, false) => return None,
        (true, true) => 0x7191,
        (false, false) => 0x7192,
        (false, true) => 0x7193,
    };
    let named = [MessageParameter::Named { name: system }];
    let mut text = fill_message_text(texts.get(&body)?, &named);
    let line = texts.get(&0x719b)?;
    for unit in units {
        text.push_str(&fill_message_text(
            line,
            &[MessageParameter::Named { name: unit }],
        ));
    }
    Some((fill_message_text(texts.get(&0x7190)?, &named), text))
}

/// New Resources / Resources Depleted (`FUN_0048e940`): notification
/// `0x155`, then `2`, for the holder's side. `code` is the RESRCTB outcome
/// (1 raw materials depleted, 2 energy depleted, 3 new raw materials, 4 new
/// energy). A gain takes TEXTSTRA `0x7194` with `0x7199` (energy) or
/// `0x719a` (raw materials), a loss `0x7196` with `0x7197` or `0x7198`.
/// Returns the title and body.
#[must_use]
pub fn resource_texts(
    system: &str,
    code: u32,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let (title, body) = match code {
        1 => (0x7196, 0x7198),
        2 => (0x7196, 0x7197),
        3 => (0x7194, 0x719a),
        4 => (0x7194, 0x7199),
        _ => return None,
    };
    let named = [MessageParameter::Named { name: system }];
    Some((
        fill_message_text(texts.get(&title)?, &named),
        fill_message_text(texts.get(&body)?, &named),
    ))
}

/// System Destroyed by the Death Star (`FUN_004950d0`): notification
/// `0x182`, then `2`, for both sides. The title is TEXTSTRA `0x70c8` "{2:1}
/// Destroyed!". The body is `0x70c9` "The Death Star has destroyed the
/// {1:4} system {3:1}." for a system a side held (the side, the Death Star,
/// the system), or `0x70ca` for a neutral one. Returns the title and body.
#[must_use]
pub fn death_star_destroyed_texts(
    system: &str,
    holder: Option<rebellion_core::dat::Faction>,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::dat::Faction;
    let death_star = MessageParameter::Named { name: "Death Star" };
    let named = MessageParameter::Named { name: system };
    let title = fill_message_text(texts.get(&0x70c8)?, &[death_star, named]);
    let body = match holder {
        Some(Faction::Alliance) | Some(Faction::Empire) => fill_message_text(
            texts.get(&0x70c9)?,
            &[
                side_parameter(holder == Some(Faction::Alliance), texts),
                death_star,
                named,
            ],
        ),
        _ => fill_message_text(texts.get(&0x70ca)?, &[death_star, named]),
    };
    Some((title, body))
}

/// System Destroyed by the Death Star as the story movie it is: MDATA.101
/// (`FUN_004950d0`'s `+0x5c` = `0x6f`) under the body
/// ([`death_star_destroyed_texts`]); the title shows nowhere.
#[must_use]
pub fn death_star_destroyed_movie(
    system: &str,
    holder: Option<rebellion_core::dat::Faction>,
    texts: &HashMap<u16, String>,
) -> StoryMovie {
    StoryMovie {
        movie: 101,
        caption: death_star_destroyed_texts(system, holder, texts)
            .map(|(_, body)| body)
            .unwrap_or_default(),
    }
}

/// Research Complete (`FUN_00499aa0`): notifications `0x125` (ships),
/// `0x126` (troops) and `0x127` (facilities), a side's research order
/// reaching `level`. `FUN_00567a90` takes the first class of the tree's
/// family whose order equals the level (`FUN_00567880` with only "equal"
/// listed); with none there is no message. Its texts are TEXTSTRA
/// `0x7048` "{1:1} Research Complete" and `0x7049` "R&D Reports that the
/// {1:1} is now available for manufacture.". Returns the title and body.
#[must_use]
pub fn research_complete_texts(
    world: &rebellion_core::world::GameWorld,
    is_alliance: bool,
    tech: rebellion_core::research::TechType,
    level: u32,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let class = research_complete_class(world, is_alliance, tech, level)?;
    let name = world
        .capital_ship_classes
        .values()
        .find(|value| value.dat_id == class)
        .map(|value| value.name.clone())
        .or_else(|| {
            world
                .fighter_classes
                .values()
                .find(|value| value.dat_id == class)
                .map(|value| value.name.clone())
        })
        .or_else(|| {
            world
                .buildable_classes
                .get(&class)
                .map(|value| value.name.clone())
        })?;
    let named = [MessageParameter::Named { name: &name }];
    Some((
        fill_message_text(texts.get(&0x7048)?, &named),
        fill_message_text(texts.get(&0x7049)?, &named),
    ))
}

/// The class Research Complete names (`FUN_00567a90`): the first class of
/// the tree's family whose research order is `level`. The message's
/// Display opens its Encyclopedia entry (kind 4, `+0x60`).
#[must_use]
pub fn research_complete_class(
    world: &rebellion_core::world::GameWorld,
    is_alliance: bool,
    tech: rebellion_core::research::TechType,
    level: u32,
) -> Option<rebellion_core::ids::DatId> {
    use rebellion_core::manufacturing::ProductionArea;
    use rebellion_core::research::TechType;
    let area = match tech {
        TechType::Ship => ProductionArea::Shipyard,
        TechType::Troop => ProductionArea::TrainingFacility,
        TechType::Facility => ProductionArea::ConstructionYard,
    };
    rebellion_core::build_selection::research_classes(world, area, is_alliance)
        .into_iter()
        .find(|class| class.order == level)
        .map(|class| class.id)
}

/// The Encyclopedia entry of that class, the message's `+0x60`
/// ([`crate::encyclopedia::class_entry`]); facility and troop classes
/// carry their family already.
#[must_use]
pub fn research_complete_encyclopedia_object(
    world: &rebellion_core::world::GameWorld,
    is_alliance: bool,
    tech: rebellion_core::research::TechType,
    level: u32,
) -> Option<u32> {
    let class = research_complete_class(world, is_alliance, tech, level)?;
    if tech != rebellion_core::research::TechType::Ship {
        return Some(class.raw());
    }
    // research_classes lists the capital classes before the fighters.
    let capital = world.capital_ship_classes.values().any(|value| {
        value.dat_id == class
            && value.research_order == level
            && if is_alliance {
                value.is_alliance
            } else {
                value.is_empire
            }
    });
    Some(crate::encyclopedia::class_entry(
        class,
        if capital {
            crate::encyclopedia::CAPITAL_SHIP_FAMILY
        } else {
            crate::encyclopedia::FIGHTER_FAMILY
        },
    ))
}

/// Research Exhausted (`FUN_0048abc0`): notifications `0x129` (ships),
/// `0x12a` (troops) and `0x12b` (facilities), raised when a side's tree is
/// marked Done (`FUN_0052f440` and siblings): TEXTSTRA `0x7218` with
/// `0x7219`, `0x721a` or `0x721b`. Returns the title and body.
#[must_use]
pub fn research_exhausted_texts(
    tech: rebellion_core::research::TechType,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::research::TechType;
    let body = match tech {
        TechType::Ship => 0x7219,
        TechType::Troop => 0x721a,
        TechType::Facility => 0x721b,
    };
    Some((
        fill_message_text(texts.get(&0x7218)?, &[]),
        fill_message_text(texts.get(&body)?, &[]),
    ))
}

/// The Message Index rail of a unit's Units Deployed (`FUN_00497940`) or
/// Unit Arrival (`FUN_004981c0`) message: the class's category mask
/// (`+0x34`) by the unit's family. Capital ships and the Death Star take
/// `0x80` (Fleet); a squadron or regiment at a system `0x40` (Defense); a
/// special force `0x10` (Mission); a defense facility `0x40`; a shipyard,
/// training facility or construction yard `0x08` (Manufacturing); a mine
/// or refinery `0x04` (Resource) when deployed, `0x08` when arriving.
///
/// port: a completed or delivered unit stands at its system.
#[must_use]
pub fn unit_message_rail(
    kind: rebellion_core::manufacturing::BuildableKind,
    arriving: bool,
) -> crate::message_log::MessageRail {
    use crate::message_log::MessageRail;
    use rebellion_core::manufacturing::BuildableKind;
    match kind {
        BuildableKind::CapitalShip(_) => MessageRail::Fleet,
        BuildableKind::Fighter(_) | BuildableKind::Troop(_) | BuildableKind::DefenseFacility(_) => {
            MessageRail::Defense
        }
        BuildableKind::SpecialForce(_) => MessageRail::Mission,
        BuildableKind::ManufacturingFacility(_) => MessageRail::Manufacturing,
        BuildableKind::ProductionFacility(_) if arriving => MessageRail::Manufacturing,
        BuildableKind::ProductionFacility(_) => MessageRail::Resource,
    }
}

/// Whether a Mission Report asks to continue its mission (`FUN_004927c0`
/// on the mission's family `+0x80`): Diplomacy (`0x51`), the three design
/// researches (`0x53`), Incite Uprising (`0x56`) and Subdue Uprising
/// (`0x57`), the last two on outcome 2 only, append TEXTSTRA `0x70db` "Do
/// you wish the mission to continue?" and are kind 5 (`+0x84`), holding an
/// Abort order (`0x250`) for the X. port: it asks while the mission goes on
/// after the report, which is what outcome 2 is for the uprisings; a
/// report of a mission that has ended asks nothing, since the X would find
/// no mission (`Class_0065b710_vt3c`).
#[must_use]
pub fn mission_report_asks_to_continue(
    kind: rebellion_core::missions::MissionKind,
    continuing: bool,
) -> bool {
    use rebellion_core::missions::MissionKind;
    continuing
        && matches!(
            kind,
            MissionKind::Diplomacy
                | MissionKind::ShipDesignResearch
                | MissionKind::FacilityDesignResearch
                | MissionKind::TroopTrainingResearch
                | MissionKind::InciteUprising
                | MissionKind::SubdueUprising
        )
}

/// What a Mission Report names (`FUN_004927c0`). `success` is outcome 3,
/// a failure outcome 2 (`param_3 + 0x28`); the leader (`+0x74`) is its
/// name and whether it is a major character (family `0x30..0x37`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ReportFacts<'a> {
    pub success: bool,
    pub leader: Option<(&'a str, bool)>,
    /// The target system (`+0x5c`).
    pub system: &'a str,
    /// The system's support side after the mission (`+0x84` bits 2..3).
    pub support: Option<rebellion_core::dat::Faction>,
    /// The target character or object (`+0x70`).
    pub target: Option<&'a str>,
    /// Whether the target is destroyed (`+0x50` bit 3).
    pub target_killed: bool,
    /// The recruited character (`+0xa8`).
    pub recruit: Option<&'a str>,
    /// Whether the target system is in uprising (`+0x88` bit 2).
    pub revolting: bool,
    /// Whether a research produced valuable results (`+0xac`).
    pub valuable: bool,
    /// Where the personnel return (`0x70e6`), a fleet or system name.
    pub returning: Option<&'a str>,
}

/// A Mission Report's title and body (`FUN_004927c0`, notification
/// `0x1f0`) for the kinds ported so far; `None` for the others. A leader
/// that is a major character reports in the first person, its name the
/// first substitution and the system the second; otherwise the report
/// names the mission's kind and the system comes first. The texts:
/// - Diplomacy (`0x51`): `0x70d0` / `0x70d4`, then `0x70d1` / `0x70d5`
///   (support rose) or `0x70d2` / `0x70d6` (no effect), then the support
///   side: `0x70d9` the Alliance, `0x70d8` the Empire, `0x70da` neither;
/// - Espionage (`0x52`): `0x7108` / `0x710b`, then `0x7109` / `0x710c` or
///   `0x710a` / `0x710d`;
/// - Recon (`0x54`), with a leader only and in the third person:
///   `0x70e8` over `0x70e9` or `0x70ea`;
/// - Recruitment (`0x55`), first person only: `0x711b` "{1:1} Recruits
///   {3:1}" over `0x7119`, or `0x7118` over `0x711a`;
/// - Incite Uprising (`0x56`): `0x7100` / `0x7103`, then `0x7101` /
///   `0x7104`, or on a failure `0x7102` / `0x7105` while the system is
///   calm and `0x7107` / `0x7106` while it revolts (`+0x88` bit 2);
/// - Subdue Uprising (`0x57`): `0x7110` / `0x7113`, then `0x7111` /
///   `0x7114` or `0x7112` / `0x7115`;
/// - Jedi Training (`0x58`): `0x71c0` / `0x71c3`, then `0x71c1` / `0x71c4`
///   or `0x71c2` / `0x71c5`;
/// - the design researches (`0x53`): `0x7120` / `0x7124`, then `0x7121` /
///   `0x7125` (progress) or `0x7122` / `0x7126` (valuable results,
///   `+0xac`), or `0x7123` / `0x7127`, the mission's name (`+0x30`) last;
/// - Sabotage (`0x69`): `0x70e0` / `0x70e1` over `0x70e3` / `0x70e2`, the
///   target object last, then `0x70e4` (destroyed) or `0x70e5`;
/// - Rescue (`0x61`): `0x7130` / `0x7133`, then `0x7131` / `0x7134` or
///   `0x7132` / `0x7135`, the target the last substitution;
/// - Abduction (`0x62`): `0x70f0` / `0x70f3`, then `0x70f1` / `0x70f4`,
///   `0x70f6` / `0x70f7` for a target killed, or `0x70f2` / `0x70f5`;
/// - Assassination (`0x63`): `0x70f8` / `0x70fb`, then `0x70f9` /
///   `0x70fc` for a target killed, the third person's `0x70fe` (injured)
///   for one that lives, or `0x70fa` / `0x70fd`; the first person's
///   success that leaves the target alive has a title and no body.
///
/// Recon, Espionage, Rescue, Abduction, Assassination and Sabotage then
/// add `0x70e6` "\nPersonnel are returning to {1:1}." when the walk finds
/// a member (`ReportFacts::returning`).
///
/// A diplomacy failure reads "no effect" (outcome 2). The fall in
/// support (outcome 1, `0x70d3` / `0x70d7`) never shows: `FUN_005740a0`
/// sets 3 and `FUN_00574120` turns 0 into 2, and no caller of the setter
/// `FUN_00521880` passes 1. An
/// espionage report lists no further systems (`FUN_00494df0`, `0x710e`).
/// A failed assassination reads `0x70fa`; the `0x70ff` of a target with
/// `+0x50` bit 9 is no shipped text. hyp: a research's `+0xac` is a level
/// it reached. Its name is the kind's TEXTSTRA name, as A0 names missions
/// by kind ("An enemy Reconnaissance mission", mission-reports/).
#[must_use]
pub fn mission_report_texts(
    kind: rebellion_core::missions::MissionKind,
    facts: &ReportFacts<'_>,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::dat::Faction;
    use rebellion_core::missions::MissionKind;
    let success = facts.success;
    let speaker = facts
        .leader
        .filter(|&(_, major)| major && kind != MissionKind::Reconnaissance)
        .map(|(name, _)| name);
    // A research report names the mission (`+0x30`) where others name the
    // target.
    let target = match kind {
        MissionKind::ShipDesignResearch
        | MissionKind::FacilityDesignResearch
        | MissionKind::TroopTrainingResearch => crate::mission_dialog::kind_name(kind),
        _ => facts.target.unwrap_or_default(),
    };
    let killed = facts.target_killed;
    // (title, body) for the first person, then for the third; a body of 0
    // is none.
    let (first, third): ((u16, u16), (u16, u16)) = match kind {
        MissionKind::Diplomacy => (
            (0x70d0, if success { 0x70d1 } else { 0x70d2 }),
            (0x70d4, if success { 0x70d5 } else { 0x70d6 }),
        ),
        MissionKind::Espionage => (
            (0x7108, if success { 0x7109 } else { 0x710a }),
            (0x710b, if success { 0x710c } else { 0x710d }),
        ),
        MissionKind::Recruitment if speaker.is_some() => {
            let pair = if success {
                (0x711b, 0x7119)
            } else {
                (0x7118, 0x711a)
            };
            (pair, pair)
        }
        MissionKind::Reconnaissance if facts.leader.is_some() => {
            let pair = (0x70e8, if success { 0x70e9 } else { 0x70ea });
            (pair, pair)
        }
        MissionKind::InciteUprising => match (success, facts.revolting) {
            (true, _) => ((0x7100, 0x7101), (0x7103, 0x7104)),
            (false, false) => ((0x7100, 0x7102), (0x7103, 0x7105)),
            (false, true) => ((0x7100, 0x7107), (0x7103, 0x7106)),
        },
        MissionKind::SubdueUprising => (
            (0x7110, if success { 0x7111 } else { 0x7112 }),
            (0x7113, if success { 0x7114 } else { 0x7115 }),
        ),
        MissionKind::JediTraining => (
            (0x71c0, if success { 0x71c1 } else { 0x71c2 }),
            (0x71c3, if success { 0x71c4 } else { 0x71c5 }),
        ),
        MissionKind::Rescue => (
            (0x7130, if success { 0x7131 } else { 0x7132 }),
            (0x7133, if success { 0x7134 } else { 0x7135 }),
        ),
        MissionKind::Sabotage => ((0x70e0, 0x70e3), (0x70e1, 0x70e2)),
        MissionKind::ShipDesignResearch
        | MissionKind::FacilityDesignResearch
        | MissionKind::TroopTrainingResearch => match (success, facts.valuable) {
            (true, false) => ((0x7120, 0x7121), (0x7124, 0x7125)),
            (true, true) => ((0x7120, 0x7122), (0x7124, 0x7126)),
            (false, _) => ((0x7120, 0x7123), (0x7124, 0x7127)),
        },
        MissionKind::Abduction => match (success, killed) {
            (true, false) => ((0x70f0, 0x70f1), (0x70f3, 0x70f4)),
            (true, true) => ((0x70f0, 0x70f6), (0x70f3, 0x70f7)),
            (false, _) => ((0x70f0, 0x70f2), (0x70f3, 0x70f5)),
        },
        MissionKind::Assassination => match (success, killed) {
            (true, true) => ((0x70f8, 0x70f9), (0x70fb, 0x70fc)),
            (true, false) => ((0x70f8, 0), (0x70fb, 0x70fe)),
            (false, _) => ((0x70f8, 0x70fa), (0x70fb, 0x70fd)),
        },
        _ => return None,
    };
    let recruit = facts.recruit.unwrap_or_default();
    let (title, body, parameters) = match speaker {
        Some(name) => (
            first.0,
            first.1,
            vec![
                MessageParameter::Named { name },
                MessageParameter::Named { name: facts.system },
                MessageParameter::Named {
                    name: if kind == MissionKind::Recruitment {
                        recruit
                    } else {
                        target
                    },
                },
            ],
        ),
        None => (
            third.0,
            third.1,
            vec![
                MessageParameter::Named { name: facts.system },
                MessageParameter::Named { name: target },
            ],
        ),
    };
    let mut text = if body == 0 {
        String::new()
    } else {
        fill_message_text(texts.get(&body)?, &parameters)
    };
    if kind == MissionKind::Sabotage {
        let line = if success { 0x70e4 } else { 0x70e5 };
        text.push_str(&fill_message_text(texts.get(&line)?, &[]));
    }
    // Recon, Espionage, Rescue, Abduction, Assassination and Sabotage end on
    // where the personnel return (A0 mission-reports/emperor-espionage-
    // chandrila-day129: "Personnel are returning to Coruscant.").
    if let (
        MissionKind::Reconnaissance
        | MissionKind::Espionage
        | MissionKind::Rescue
        | MissionKind::Abduction
        | MissionKind::Assassination
        | MissionKind::Sabotage,
        Some(place),
    ) = (kind, facts.returning)
    {
        text.push_str(&fill_message_text(
            texts.get(&0x70e6)?,
            &[MessageParameter::Named { name: place }],
        ));
    }
    if kind == MissionKind::Diplomacy {
        let line = match facts.support {
            Some(Faction::Alliance) => 0x70d9,
            Some(Faction::Empire) => 0x70d8,
            _ => 0x70da,
        };
        text.push_str(&fill_message_text(texts.get(&line)?, &[]));
    }
    Some((fill_message_text(texts.get(&title)?, &parameters), text))
}

/// The advisor event a message names its speaker by (`FUN_0048db30`, and
/// the same switch in the mission report `FUN_004927c0` on its `+0x74`):
/// the major characters' own codes, Mon Mothma `0x17`, Leia `0x18`, Luke
/// `0x16`, Han `0x19`, the Emperor `0x1a`, Vader `0x1b`; a speaker that is no
/// character (a special force) `0x15`; any other character none.
#[must_use]
pub fn speaker_event(world: &GameWorld, character: Option<CharacterKey>) -> u32 {
    character_speaker_event(character.and_then(|key| world.characters.get(key)))
}

/// [`speaker_event`] for a character in hand.
#[must_use]
pub fn character_speaker_event(character: Option<&rebellion_core::world::Character>) -> u32 {
    let Some(character) = character else {
        return 0x15;
    };
    if !character.is_major {
        return 0;
    }
    // The loader keeps the record index without the family byte.
    match character.dat_id.index() {
        0x240 => 0x17,
        0x241 => 0x18,
        0x242 => 0x16,
        0x243 => 0x19,
        0x280 => 0x1a,
        0x281 => 0x1b,
        _ => 0,
    }
}

/// The advisor event of a capture (`FUN_00490340`, notification `0x1e0`
/// cases 3..5): Luke `0x1e`, Mon Mothma `0x1f`, Leia `0x20`, Han `0x21`, the
/// Emperor `0x22`, Vader `0x23`, anyone else `0x15`.
///
/// hyp: case 5's Han branch leaves the switch for its default, which may
/// drop the message; the port keeps Han's `0x21`.
#[must_use]
pub fn captured_event(character: &rebellion_core::world::Character) -> u32 {
    if !character.is_major {
        return 0x15;
    }
    match character.dat_id.index() {
        0x242 => 0x1e,
        0x240 => 0x1f,
        0x241 => 0x20,
        0x243 => 0x21,
        0x280 => 0x22,
        0x281 => 0x23,
        _ => 0x15,
    }
}

/// The advisor event a unit's arrival hands on (`FUN_004981c0`): 5 with the
/// ships' texts (`0x7076`), 6 with the units' (`0x707a`).
#[must_use]
pub fn arrival_event(kind: rebellion_core::manufacturing::BuildableKind) -> u32 {
    match kind {
        rebellion_core::manufacturing::BuildableKind::CapitalShip(_) => 5,
        _ => 6,
    }
}

/// Unit Arrival (`FUN_004981c0`): `GameObjEnrouteActiveNotif` (`0x105`)
/// clearing, a unit arriving where it was bound, to the unit's side. A
/// capital ship takes TEXTSTRA `0x7076` "Ships arrive at {2:1}" and
/// `0x7077`; a squadron, regiment or facility `0x707a` "Units Arrive at
/// {2:1}" and `0x707b`; each adds a line `0x707e` for the unit. Characters
/// and special forces (`0x30`..`0x3f`) have no arrival message here.
/// Returns the title and body.
///
/// port: the class also stays silent while the system has a battle
/// pending (`+0x88` bit 12); the port has no such bit.
#[must_use]
pub fn arrival_texts(
    world: &rebellion_core::world::GameWorld,
    kind: rebellion_core::manufacturing::BuildableKind,
    system: &str,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::manufacturing::BuildableKind;
    let (title, body) = match kind {
        BuildableKind::CapitalShip(_) => (0x7076, 0x7077),
        BuildableKind::SpecialForce(_) => return None,
        _ => (0x707a, 0x707b),
    };
    let (name, _) = crate::manufacturing_window::product(world, kind);
    let parameters = [
        MessageParameter::Unit {
            name: &name,
            class: &name,
        },
        MessageParameter::Named { name: system },
    ];
    let mut text = fill_message_text(texts.get(&body)?, &parameters);
    text.push_str(&fill_message_text(texts.get(&0x707e)?, &parameters));
    Some((fill_message_text(texts.get(&title)?, &parameters), text))
}

/// The Headquarters' arrival (`FUN_004981c0` case 4, an object of family
/// `0x20..0x21`): TEXTSTRA `0x707c` "Headquarters Arrives" over `0x707d`
/// "The Alliance Headquarters has arrived at {2:1}", the system the second
/// substitution. Only the Alliance's reader posts it (the Empire's falls to
/// the default, no message). Returns the title and body.
#[must_use]
pub fn headquarters_arrival_texts(
    system: &str,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let parameters = [
        MessageParameter::Named { name: "" },
        MessageParameter::Named { name: system },
    ];
    Some((
        fill_message_text(texts.get(&0x707c)?, &parameters),
        fill_message_text(texts.get(&0x707d)?, &parameters),
    ))
}

/// A fleet's arrival (`FUN_004981c0`, case 1, an object of family
/// `0x08..0x0f`): TEXTSTRA `0x7078` "Fleet Arrives at {2:1}" and `0x7079`
/// "{1:1} has arrived at {2:1}.", the fleet the first substitution and the
/// system the second (A0 message-rail/fleet-arrives-averam: "Fleet Arrives
/// at Averam", "Fleet 3 has arrived at Averam."). Returns the title and
/// body.
#[must_use]
pub fn fleet_arrival_texts(
    fleet: &str,
    system: &str,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let parameters = [
        MessageParameter::Named { name: fleet },
        MessageParameter::Named { name: system },
    ];
    Some((
        fill_message_text(texts.get(&0x7078)?, &parameters),
        fill_message_text(texts.get(&0x7079)?, &parameters),
    ))
}

/// Whether a mission's end `code` tells its opponent it was foiled.
/// `FUN_00491500` posts `0x713e` to any reader that is not the mission's
/// side, whatever the code; its own side reads nothing for codes 0..2.
/// A0 message-rail/battle-averam-result: a battle that ends an enemy team
/// files Enemy Mission Foiled.
///
/// hyp: `0x1f1` is sent for every end but a run course (1) and an abort
/// (2), as the opponent would otherwise read "foiled" for a success; its
/// sender `FUN_00525070` is reached through a vtable and not traced.
#[must_use]
pub const fn foils_the_mission(code: u8) -> bool {
    code >= 3
}

/// Personnel Arrive (`FUN_004955b0`, notification `0x200`): `arrivals`
/// lists the members' names in landing order, each with its major flag.
/// The first one leads:
/// - a major character titles it `0x70c1` "{1:1} Arrives at {2:1}" over
///   `0x70c5` "I have arrived at {2:1}.  " alone, or `0x70c4` "… The
///   following personnel have arrived with me:" with the others, each on
///   a `0x70c2` line;
/// - otherwise `0x70c0` "Personnel Arrive at {2:1}" over `0x70c3` "The
///   following personnel have arrived at {2:1}.\n" and a `0x70c2` line for
///   every member.
///
/// Returns the title and body.
#[must_use]
pub fn personnel_arrive_texts(
    arrivals: &[(&str, bool)],
    system: &str,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let &(first, major) = arrivals.first()?;
    let parameters = [
        MessageParameter::Named { name: first },
        MessageParameter::Named { name: system },
    ];
    let (title, body, listed) = if major {
        let body = if arrivals.len() < 2 { 0x70c5 } else { 0x70c4 };
        (0x70c1, body, &arrivals[1..])
    } else {
        (0x70c0, 0x70c3, arrivals)
    };
    let mut text = fill_message_text(texts.get(&body)?, &parameters);
    for &(name, _) in listed {
        text.push_str(&fill_message_text(
            texts.get(&0x70c2)?,
            &[MessageParameter::Named { name }],
        ));
    }
    Some((fill_message_text(texts.get(&title)?, &parameters), text))
}

/// A foiled mission's report to its own side (`FUN_00491500`, codes
/// 3..5), from its leader: a major character (family `0x30..0x37`) titles
/// it `0x7148` "{1:1} Mission Foiled" over `0x7149` "My {2:1} mission to
/// {3:1} has been foiled by opposing forces.", any other `0x714a` "{2:1}
/// Mission Foiled" over `0x714b`; the leader, the mission and its target
/// substitute in that order. The body then ends, as every report of
/// `FUN_00491500` does, on `0x70e6` "\nPersonnel are returning to {1:1}."
/// with the place its member walk finds (A0 2026-11-15-partial-cells/
/// r2-msg-rescue-mission-foiled-pzob-d1188: "Personnel are returning to
/// Yavin."). port: with no such place the original's `0x70e7` is left out.
/// Returns the title and body.
#[must_use]
pub fn mission_foiled_texts(
    leader: (&str, bool),
    mission: &str,
    target: &str,
    returning: Option<&str>,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let (name, major) = leader;
    let parameters = [
        MessageParameter::Named { name },
        MessageParameter::Named { name: mission },
        MessageParameter::Named { name: target },
    ];
    let (title, body) = if major {
        (0x7148, 0x7149)
    } else {
        (0x714a, 0x714b)
    };
    let mut text = fill_message_text(texts.get(&body)?, &parameters);
    if let Some(place) = returning {
        text.push_str(&fill_message_text(
            texts.get(&0x70e6)?,
            &[MessageParameter::Named { name: place }],
        ));
    }
    Some((fill_message_text(texts.get(&title)?, &parameters), text))
}

/// Recruitment Done (`FUN_0048ae40`, class `0x65b0f8`): notification
/// `0x12c` with its argument set, once (`+100`), as the side's
/// RecruitmentDone (`+0xb8`) turns on (`FUN_0052f590`, from
/// `FUN_0055fc80` when a Recruitment takes the side's last pool
/// character). TEXTSTRA `0x7210` / `0x7211`, no substitutions, on the
/// side's background `0x412 + (side != 1)`; its sound `0x47c + (side !=
/// 1)`. Its mask (`FUN_0048af30`) is `0x10`, the Mission rail; its kind
/// (`FUN_0048ad30`) is 8, so Display stays grey.
///
/// hyp: only the recruiting side reads it (the side record's notification
/// reaches that side's message class).
#[must_use]
pub fn recruitment_done_message(
    alliance: bool,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let side = if alliance {
        CockpitFaction::Alliance
    } else {
        CockpitFaction::Empire
    };
    Some(
        GameMessage::new(tick, texts.get(&0x7211)?.clone(), MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::side(alliance))
            .plain()
            .with_title(texts.get(&0x7210)?.clone())
            .with_picture(MessagePicture {
                background: side_background(side),
                foreground: None,
            })
            .with_sounds(MessageSounds::by_side(0x47c, alliance)),
    )
}

/// Capital Ship Repaired / Squadron at Full Strength (`FUN_00499de0`,
/// class `0x65bb88`): notification `0x106` with the damage flag cleared,
/// for a capital ship (families `0x14..0x1b`) or a squadron (`0x1c..0x1f`)
/// of the reader's side. A ship reads TEXTSTRA `0x7041` / `0x7043`, a
/// squadron `0x7040` / `0x7042`; the unit is `{1:1}` and its container
/// (the ship's fleet, a carried squadron's fleet, else its planet) `{2:1}`.
/// Returns the title and body.
#[must_use]
pub fn repaired_texts(
    unit: &str,
    container: &str,
    squadron: bool,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let (title, body) = if squadron {
        (0x7040, 0x7042)
    } else {
        (0x7041, 0x7043)
    };
    let parameters = [
        MessageParameter::Named { name: unit },
        MessageParameter::Named { name: container },
    ];
    Some((
        fill_message_text(texts.get(&title)?, &parameters),
        fill_message_text(texts.get(&body)?, &parameters),
    ))
}

/// A mission's own side told why it ended (`FUN_00491500`, notification
/// `0x1f1`), for the end codes other than Mission Foiled's 3..5
/// ([`mission_foiled_texts`]), from its leader: a major character (family
/// `0x30..0x37`) speaks in the first person.
///
/// - 6, 7, 9, 10: the target was not found, `0x7138` / `0x7139`, else
///   `0x713a` / `0x713b`; none for a Research mission (family `0x53`).
/// - `0xc`: a Research mission only, no research facilities: `0x7138` /
///   `0x713c`, else `0x713a` / `0x713d`.
/// - 8: the system changed sides: `0x7140` over `0x7141` (joined `{4:1}`,
///   the side `joined`) or `0x7144` (declared neutrality, `joined` None);
///   else `0x7142` over `0x7143` or `0x7145`.
///
/// The leader, the mission and the target system substitute in that
/// order. The body ends on `0x70e6` with the `returning` place, else
/// `0x70e7`. Returns the title and body.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "The end, the mission's names and the text table are all inputs."
)]
pub fn mission_failed_texts(
    code: u8,
    research: bool,
    leader: (&str, bool),
    mission: &str,
    target: &str,
    joined: Option<bool>,
    returning: Option<&str>,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let (name, major) = leader;
    let (title, body) = match code {
        6 | 7 | 9 | 10 if !research => {
            if major {
                (0x7138, 0x7139)
            } else {
                (0x713a, 0x713b)
            }
        }
        0xc if research => {
            if major {
                (0x7138, 0x713c)
            } else {
                (0x713a, 0x713d)
            }
        }
        8 => match (major, joined.is_some()) {
            (true, true) => (0x7140, 0x7141),
            (true, false) => (0x7140, 0x7144),
            (false, true) => (0x7142, 0x7143),
            (false, false) => (0x7142, 0x7145),
        },
        _ => return None,
    };
    let parameters = [
        MessageParameter::Named { name },
        MessageParameter::Named { name: mission },
        MessageParameter::Named { name: target },
        side_parameter(joined.unwrap_or(true), texts),
    ];
    let mut text = fill_message_text(texts.get(&body)?, &parameters);
    text.push_str(&match returning {
        Some(place) => fill_message_text(
            texts.get(&0x70e6)?,
            &[MessageParameter::Named { name: place }],
        ),
        None => fill_message_text(texts.get(&0x70e7)?, &[]),
    });
    Some((fill_message_text(texts.get(&title)?, &parameters), text))
}

/// An enemy mission foiled (`FUN_00491500`, notification `0x1f1`):
/// TEXTSTRA `0x713e` "Enemy Mission Foiled" and `0x713f` "An enemy {1:1}
/// mission to {2:1} has been foiled by our forces.", the mission the first
/// substitution and its target the second (A0
/// message-rail/display-mission-chosen: the title on the Mission rail).
/// Returns the title and body.
#[must_use]
pub fn enemy_mission_foiled_texts(
    mission: &str,
    target: &str,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let parameters = [
        MessageParameter::Named { name: mission },
        MessageParameter::Named { name: target },
    ];
    Some((
        fill_message_text(texts.get(&0x713e)?, &parameters),
        fill_message_text(texts.get(&0x713f)?, &parameters),
    ))
}

/// Units Deployed (`FUN_00497940`): notification `0x107` for a unit put
/// in place, to the unit's side. The texts follow the unit's family:
/// - a capital ship TEXTSTRA `0x7086` / `0x7087`, the Death Star `0x708e`
///   / `0x708f`;
/// - a squadron `0x708a` / `0x708b`;
/// - a regiment or special force `0x7088` / `0x7089` with a `0x707f` line
///   for the unit (special force `0x3c000009` stays silent);
/// - a facility `0x708c` / `0x708d`.
///
/// The unit is the first substitution and the system the second.
///
/// A product bound elsewhere is Deployed when completed (`FUN_0052bee0`),
/// already a child of its destination, so its message names the
/// destination at departure; its arrival is [`arrival_texts`].
///
/// The unit's own name is `name`, the one its order gave it
/// (`QueueItem::name`: a capital ship's "{class} {N}"), else its class's
/// (`FUN_004f62d0`). A0 2026-11-21-build-dest-16/27: "The new Carrack
/// Light Cruiser, Carrack Light Cruiser 1, has been deployed at Averam."
///
/// The title names the system and the body the unit's container, the
/// ship a regiment boarded when it has one (`container`): A0
/// 2026-11-21-build-dest-16/16, 17: "Imperial Army Regiment Deployed to
/// Averam", "The following units have been deployed to Victory Destroyer
/// 2:".
#[must_use]
pub fn deployed_texts(
    world: &rebellion_core::world::GameWorld,
    kind: rebellion_core::manufacturing::BuildableKind,
    name: Option<&str>,
    system: &str,
    container: Option<&str>,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::manufacturing::BuildableKind;
    let (class, _) = crate::manufacturing_window::product(world, kind);
    let (title, body, line) = match kind {
        BuildableKind::CapitalShip(key) => {
            if world.capital_ship_classes.get(key)?.is_death_star() {
                (0x708e, 0x708f, None)
            } else {
                (0x7086, 0x7087, None)
            }
        }
        BuildableKind::Fighter(_) => (0x708a, 0x708b, None),
        BuildableKind::SpecialForce(class) if class.raw() == 0x3c00_0009 => return None,
        BuildableKind::Troop(_) | BuildableKind::SpecialForce(_) => (0x7088, 0x7089, Some(0x707f)),
        BuildableKind::DefenseFacility(_)
        | BuildableKind::ManufacturingFacility(_)
        | BuildableKind::ProductionFacility(_) => (0x708c, 0x708d, None),
    };
    let parameters = [
        MessageParameter::Unit {
            name: name.unwrap_or(&class),
            class: &class,
        },
        MessageParameter::Named { name: system },
    ];
    let unit = parameters[0];
    let held = [
        unit,
        MessageParameter::Named {
            name: container.unwrap_or(system),
        },
    ];
    let mut text = fill_message_text(texts.get(&body)?, &held);
    if let Some(line) = line {
        text.push_str(&fill_message_text(texts.get(&line)?, &held));
    }
    Some((fill_message_text(texts.get(&title)?, &parameters), text))
}

/// Facility Idle (`FUN_0048be60`): notification `0x160`, a manager's
/// remaining count reaching 0. The holder's side hears it, when the system
/// still has a facility of the area's family. A construction yard area
/// takes TEXTSTRA `0x71f8` / `0x71f9`, a training area `0x71fa` / `0x71fb`,
/// a shipyard area `0x71fc` / `0x71fd`, the system as `{1:1}`. Returns the
/// title and body.
#[must_use]
pub fn facility_idle_texts(
    system: &str,
    area: rebellion_core::manufacturing::ProductionArea,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::manufacturing::ProductionArea;
    let (title, body) = match area {
        ProductionArea::ConstructionYard => (0x71f8, 0x71f9),
        ProductionArea::TrainingFacility => (0x71fa, 0x71fb),
        ProductionArea::Shipyard => (0x71fc, 0x71fd),
    };
    let named = [MessageParameter::Named { name: system }];
    Some((
        fill_message_text(texts.get(&title)?, &named),
        fill_message_text(texts.get(&body)?, &named),
    ))
}

/// System Joins / Joins Enemy / Declares Neutrality (`FUN_00499760`):
/// notification `0x100`, a system's side changing from `previous` to
/// `holder`. The class speaks only while `+0x88` bit `0x2000`
/// (LoyaltyCausedCurrentControlKind, `FUN_00510d70`) is set: the support
/// moved the system, no regiments did. A system joining the viewer's side
/// takes TEXTSTRA `0x7038` / `0x703b`, one joining the other side `0x7039`
/// / `0x703c`, both naming the new side (kind 1). A system left with no
/// side takes `0x703a` / `0x703d`, naming the side it left (kind 4).
/// Returns the title and body; `None` when the side did not change.
#[must_use]
pub fn control_change_texts(
    system: &str,
    previous: Option<rebellion_core::dat::Faction>,
    holder: Option<rebellion_core::dat::Faction>,
    viewer_is_alliance: bool,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::dat::Faction;
    let side = |faction: Option<Faction>| match faction {
        Some(Faction::Alliance) => Some(true),
        Some(Faction::Empire) => Some(false),
        _ => None,
    };
    let (before, after) = (side(previous), side(holder));
    if before == after {
        return None;
    }
    let named = MessageParameter::Named { name: system };
    let (title, body, other) = match after {
        Some(alliance) if alliance == viewer_is_alliance => (0x7038, 0x703b, after),
        Some(_) => (0x7039, 0x703c, after),
        None => (0x703a, 0x703d, before),
    };
    let other = other.map_or(MessageParameter::Named { name: "" }, |alliance| {
        side_parameter(alliance, texts)
    });
    Some((
        fill_message_text(texts.get(&title)?, &[named, other]),
        fill_message_text(texts.get(&body)?, &[named, other]),
    ))
}

/// Blockade (`FUN_004960f0`): notification `0x14e` with the blockade bit
/// set; the end of a blockade posts nothing. It needs a held system and a
/// fleet there (`FUN_004ffdd0`, the first). The holder's side reads TEXTSTRA
/// `0x70a2` "{1:1} Under Blockade" and `0x70a3` "{1:4} ships have been
/// detected at {2:1}.  The world is under enemy blockade.", naming the other
/// side (`FUN_004f3dd0(viewer, 3 - holder)`); the other side reads `0x70a0`
/// "Fleet Initiates Blockade of {1:1}" and `0x70a1` "{3:1} has initiated a
/// blockade of {2:1}.", naming the fleet. Returns the title and body.
///
/// The class is also silent while the system's `+0x88` bit `0x4000` is
/// set, a blockade a battle left; the app decides that
/// (`blockade_started_message`).
#[must_use]
pub fn blockade_texts(
    system: &str,
    holder: Option<rebellion_core::dat::Faction>,
    fleet: &str,
    viewer_is_alliance: bool,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    use rebellion_core::dat::Faction;
    let holder_is_alliance = match holder? {
        Faction::Alliance => true,
        Faction::Empire => false,
        Faction::Neutral => return None,
    };
    let enemy = side_parameter(!holder_is_alliance, texts);
    let named = MessageParameter::Named { name: system };
    let fleet = MessageParameter::Named { name: fleet };
    let (title, body) = if holder_is_alliance == viewer_is_alliance {
        (0x70a2, 0x70a3)
    } else {
        (0x70a0, 0x70a1)
    };
    let parameters = [enemy, named, fleet];
    Some((
        fill_message_text(texts.get(&title)?, &[named]),
        fill_message_text(texts.get(&body)?, &parameters),
    ))
}

/// Evacuation Losses (`FUN_00495e90`): event `0x340`
/// (`TroopRegDestroyedRunningBlockade`), a regiment lost running a
/// blockade. TEXTSTRA `0x70a8` "Evacuation Losses", `0x70a9` "The following
/// units were lost running an enemy blockade of {2:1}.", and a line `0x70aa`
/// for the regiment. Returns the title and body.
#[must_use]
pub fn evacuation_losses_texts(
    regiment: &str,
    system: &str,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let parameters = [
        MessageParameter::Named { name: regiment },
        MessageParameter::Named { name: system },
    ];
    let mut body = fill_message_text(texts.get(&0x70a9)?, &parameters);
    body.push_str(&fill_message_text(texts.get(&0x70aa)?, &parameters));
    Some((fill_message_text(texts.get(&0x70a8)?, &parameters), body))
}

/// Informants Provide Information (`FUN_00491060`): notification `0x153`,
/// TEXTSTRA `0x7150` / `0x7151`, the system as `{1:1}`. Returns the title
/// and body.
#[must_use]
pub fn informants_texts(system: &str, texts: &HashMap<u16, String>) -> Option<(String, String)> {
    let named = [MessageParameter::Named { name: system }];
    Some((
        fill_message_text(texts.get(&0x7150)?, &named),
        fill_message_text(texts.get(&0x7151)?, &named),
    ))
}

/// Maintenance Shortfall (`FUN_00498970`): notification `0x304` for each
/// autoscrapped unit, to the unit's side. The title is TEXTSTRA `0x7080`;
/// the body `0x7081` names the system the unit was at (its third
/// substitution, found up the unit's containers, empty when there is
/// none), and each unit adds a line `0x7082`. Returns the title and body.
#[must_use]
pub fn maintenance_texts(
    system: Option<&str>,
    unit: &str,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let unit = MessageParameter::Named { name: unit };
    let mut body = fill_message_text(
        texts.get(&0x7081)?,
        &[
            unit,
            MessageParameter::Named { name: "" },
            MessageParameter::Named {
                name: system.unwrap_or_default(),
            },
        ],
    );
    body.push_str(&fill_message_text(texts.get(&0x7082)?, &[unit]));
    Some((fill_message_text(texts.get(&0x7080)?, &[]), body))
}

/// Saboteurs Strike (`FUN_0048b9a0`): notification `0x305` for an object
/// a sabotage destroyed (reason 6) other than the Death Star, to the
/// object's side. The title `0x7083` and the body `0x7084` name the system
/// found up the object's containers (their third substitution), and each
/// unit adds a line `0x7085`. Returns the title and body.
#[must_use]
pub fn saboteurs_texts(
    system: &str,
    unit: &str,
    texts: &HashMap<u16, String>,
) -> Option<(String, String)> {
    let unit = MessageParameter::Named { name: unit };
    let named = [
        unit,
        MessageParameter::Named { name: "" },
        MessageParameter::Named { name: system },
    ];
    let mut body = fill_message_text(texts.get(&0x7084)?, &named);
    body.push_str(&fill_message_text(texts.get(&0x7085)?, &[unit]));
    Some((fill_message_text(texts.get(&0x7083)?, &named), body))
}

/// Near Uprising (`FUN_00498cb0`): notification `0x148`, the system's
/// troop surplus going from `previous` to `surplus` (`FUN_00511fd0`). Only
/// the holder's side hears it, and only for a garrisoned system (`+0x88`
/// bit 8, `FUN_0050ba90`) not in revolt (bit 2) whose surplus has just
/// fallen to 0: TEXTSTRA `0x7070` / `0x7071` ("Unrest has pushed {1:1}
/// close to uprising."). The picture is `0x452` / `0x453` by the holder.
/// The message names the system (`at`), so the index's Display goes to it:
/// A0 uprising-clean/test-day795-umgul-near-uprising shows Display (0x67)
/// enabled.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "Mirrors the class's inputs: the system's side, bits and the two values."
)]
pub fn near_uprising_message(
    at: rebellion_core::ids::SystemKey,
    system: &str,
    holder: Option<rebellion_core::dat::Faction>,
    viewer_is_alliance: bool,
    garrisoned: bool,
    in_uprising: bool,
    previous: i32,
    surplus: i32,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    use rebellion_core::dat::Faction;
    let own = match holder? {
        Faction::Alliance => viewer_is_alliance,
        Faction::Empire => !viewer_is_alliance,
        Faction::Neutral => false,
    };
    if !own || !garrisoned || in_uprising || surplus != 0 || previous == 0 {
        return None;
    }
    let parameters = [MessageParameter::Named { name: system }];
    Some(
        GameMessage::at_system(
            tick,
            fill_message_text(texts.get(&0x7071)?, &parameters),
            MessageCategory::Event,
            at,
        )
        .on_rail(
            crate::message_log::MessageRail::PopularSupport,
            RailAudience::side(viewer_is_alliance),
        )
        .with_title(fill_message_text(texts.get(&0x7070)?, &parameters))
        .with_sounds(MessageSounds::near_uprising(
            holder == Some(Faction::Alliance),
        )),
    )
}

/// Jabba Delivers Prisoners (`FUN_0048b6e0`): notification `0x231` with
/// its argument set, as the Pickup's hit sets `PickupInProgress`. TEXTSTRA
/// `0x7200` / `0x7201` take no arguments; the background is `0x42a`, or
/// `0x42b` when Luke's `+0xb0` bit 3 (`DagobahCompleted`, `FUN_004f3e50`)
/// is set; its sounds follow the same bit ([`MessageSounds::jabba_delivers`]).
///
/// Posted to both sides (`story-message-classes.md` row 15; A0
/// 2026-11-18-edited-saves-9 c-13 8aa20451a9f9: the Empire reads it).
///
/// The bit is read on the reader side's copy of Luke (`FUN_004f3e50(+0x20)`
/// -> `FUN_0053ef00(0x32000242, side)`). `Luke_SetDagobahCompleted`
/// (`FUN_0056f730`, from the Dagobah mission's phase `0xb`, `FUN_005751d0`)
/// syncs both copies, each only while live (`Luke_SyncDagobahCompleted`
/// through `FUN_005404d0`), and a copy going live is rebuilt with the bit
/// (`FUN_0056f970`). Luke is the Alliance's own when he leaves Dagobah, so
/// the Alliance's copy takes the bit; at the Pickup he is the Empire's
/// captive (`FUN_005445d0`), so the Empire's copy is live (`FUN_004f9a60`:
/// its owner is the side). port: both readers read the master's bit.
#[must_use]
pub fn jabba_delivers_message(
    luke_dagobah: bool,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    Some(
        GameMessage::new(tick, texts.get(&0x7201)?.clone(), MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::Both)
            .with_title(texts.get(&0x7200)?.clone())
            .with_picture(MessagePicture {
                background: if luke_dagobah { 0x42b } else { 0x42a },
                foreground: None,
            })
            // FUN_0048b6e0 writes 0x1b.
            .with_advisor_event(0x1b)
            .with_sounds(MessageSounds::jabba_delivers(luke_dagobah)),
    )
}

/// Notification `0x212` (`FUN_0048fa00`), Han's `BountyAttack`, for each
/// side:
///
/// - Han captured (`+0xac` bit 0): Han Solo Captured by Bounty Hunters
///   (`0x716c` / `0x716d`, background `0x41d`) for both;
/// - otherwise the Alliance reads Han Solo Attacked by Bounty Hunters
///   (`0x7168` / `0x7169`, `0x41c`), and the Empire Bounty Hunters Locate
///   Solo (`0x716a` / `0x716b` with the system Han stands at, `0x41e`) when
///   his containers reach a system.
///
/// Each carries its sounds ([`MessageSounds::bounty`]).
#[must_use]
pub fn bounty_messages(
    world: &GameWorld,
    han: CharacterKey,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Vec<GameMessage> {
    let Some(c) = world.characters.get(han) else {
        return Vec::new();
    };
    let message =
        |title: u16, body: u16, parameters: &[MessageParameter<'_>], background, audience| {
            Some(
                GameMessage::new(
                    tick,
                    fill_message_text(texts.get(&body)?, parameters),
                    MessageCategory::Event,
                )
                .on_rail(STORY_RAIL, audience)
                .with_title(fill_message_text(texts.get(&title)?, parameters))
                .with_picture(MessagePicture {
                    background,
                    foreground: None,
                }),
            )
        };
    // FUN_0048fa00's +0x28: 0x21 for the capture, else 0x19 (the Alliance's
    // attack) and 0x2d (the Empire's location).
    if c.is_captive {
        return message(0x716c, 0x716d, &[], 0x41d, RailAudience::Both)
            .map(|message| {
                message
                    .with_advisor_event(0x21)
                    .with_sounds(MessageSounds::bounty(Bounty::Captured))
            })
            .into_iter()
            .collect();
    }
    let system = c
        .current_fleet
        .and_then(|fleet| world.fleets.get(fleet))
        .map(|fleet| fleet.location)
        .or(c.current_system)
        .and_then(|key| world.systems.get(key));
    let mut out: Vec<GameMessage> = message(0x7168, 0x7169, &[], 0x41c, RailAudience::Alliance)
        .map(|message| {
            message
                .with_advisor_event(0x19)
                .with_sounds(MessageSounds::bounty(Bounty::Attacked))
        })
        .into_iter()
        .collect();
    if let Some(system) = system {
        out.extend(
            message(
                0x716a,
                0x716b,
                &[MessageParameter::Named { name: &system.name }],
                0x41e,
                RailAudience::Empire,
            )
            .map(|message| {
                message
                    .with_advisor_event(0x2d)
                    .with_sounds(MessageSounds::bounty(Bounty::Located))
            }),
        );
    }
    out
}

fn character_parameter(c: &rebellion_core::world::Character) -> MessageParameter<'_> {
    MessageParameter::Character {
        name: &c.name,
        force_ranking: crate::status_window::force_ranking(c.force_level()),
    }
}

/// Force user Detects Enemy (`FUN_0048e1d0`): the side's own character on
/// the side's background (`(side != 1) + 0x412`) with its portrait,
/// TEXTSTRA `0x71b0` / `0x71b1` naming it and the enemy.
///
/// Its sounds: `0x47c + (side != 1)` and the own character's voice
/// ([`MessageSounds::detects_enemy`]).
fn detects_enemy_message(
    side: CockpitFaction,
    audience: RailAudience,
    own: &rebellion_core::world::Character,
    enemy: &rebellion_core::world::Character,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let parameters = [character_parameter(own), character_parameter(enemy)];
    let title = fill_message_text(texts.get(&0x71b0)?, &parameters);
    let body = fill_message_text(texts.get(&0x71b1)?, &parameters);
    Some(
        GameMessage::new(tick, body, MessageCategory::Event)
            .on_rail(STORY_RAIL, audience)
            .with_title(title)
            .with_picture(MessagePicture {
                background: side_background(side),
                foreground: character_portrait_of(own),
            })
            .with_sounds(MessageSounds::detects_enemy(
                side == CockpitFaction::Alliance,
                own.dat_id.index(),
                own.dagobah_completed,
            )),
    )
}

/// Character Confronts character (`FUN_0048df20`): `0x71a8` / `0x71a9`
/// naming the Alliance and the Empire character, then for each a line
/// when captive (`+0xac` bit 0: `0x71aa`, `0x71ac`) or injured (`+0x94`:
/// `0x71ab`, `0x71ad`), or `0x71ae` when neither is. The background:
/// `0x41f` (against Vader) or `0x420` when the Alliance character is not
/// Luke; for Luke `0x423` (Vader) or `0x425`, or `0x424` / `0x426` once his
/// `+0xb0` bit 8 (`DagobahCompleted`) is set.
fn confrontation_message(
    a: &rebellion_core::world::Character,
    e: &rebellion_core::world::Character,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let parameters = [character_parameter(a), character_parameter(e)];
    let title = fill_message_text(texts.get(&0x71a8)?, &parameters);
    let mut body = fill_message_text(texts.get(&0x71a9)?, &parameters);
    let mut told = false;
    for (c, captured, injured) in [(a, 0x71aa, 0x71ab), (e, 0x71ac, 0x71ad)] {
        let line = if c.is_captive {
            Some(captured)
        } else if c.injury != 0 {
            Some(injured)
        } else {
            None
        };
        if let Some(id) = line {
            told = true;
            body.push_str(&fill_message_text(
                texts.get(&id)?,
                &[character_parameter(c)],
            ));
        }
    }
    if !told {
        body.push_str(&fill_message_text(texts.get(&0x71ae)?, &[]));
    }
    let against_vader = e.dat_id.index() == VADER;
    let background = match (a.dat_id.index() == LUKE, a.dagobah_completed, against_vader) {
        (false, _, true) => 0x41f,
        (false, _, false) => 0x420,
        (true, false, true) => 0x423,
        (true, true, true) => 0x424,
        (true, false, false) => 0x425,
        (true, true, false) => 0x426,
    };
    Some(
        GameMessage::new(tick, body, MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::Both)
            .with_title(title)
            .with_picture(MessagePicture {
                background,
                foreground: None,
            })
            .with_sounds(MessageSounds::confrontation(
                a.dat_id.index() == LUKE,
                a.dagobah_completed,
                against_vader,
            )),
    )
}

/// Luke Discovers His Heritage (`FUN_0048dc50`), only for Luke against
/// Vader: `0x71a0` / `0x71a1`, then Luke's line, captured (`0x71a3`),
/// injured (`0x71a4`) or, with Vader free, escaped (`0x71a5`), then
/// Vader's, captured (`0x71a6`) or injured (`0x71a7`), on background
/// `0x422`.
///
/// A captured Luke's line is `0x71a2` (taken to the Emperor) when
/// `taken_to_emperor` holds, else `0x71a3`.
fn heritage_message(
    luke: &rebellion_core::world::Character,
    vader: &rebellion_core::world::Character,
    taken_to_emperor: bool,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    if luke.dat_id.index() != LUKE || vader.dat_id.index() != VADER {
        return None;
    }
    let title = fill_message_text(texts.get(&0x71a0)?, &[]);
    let mut body = fill_message_text(texts.get(&0x71a1)?, &[]);
    let luke_line = if luke.is_captive {
        Some(if taken_to_emperor { 0x71a2 } else { 0x71a3 })
    } else if luke.injury != 0 {
        Some(0x71a4)
    } else if !vader.is_captive {
        Some(0x71a5)
    } else {
        None
    };
    let vader_line = if vader.is_captive {
        Some(0x71a6)
    } else if vader.injury != 0 {
        Some(0x71a7)
    } else {
        None
    };
    for id in luke_line.into_iter().chain(vader_line) {
        body.push_str(&fill_message_text(texts.get(&id)?, &[]));
    }
    Some(
        GameMessage::new(tick, body, MessageCategory::Event)
            .on_rail(STORY_RAIL, RailAudience::Both)
            .with_title(title)
            .with_picture(MessagePicture {
                background: 0x422,
                foreground: None,
            })
            .with_sounds(MessageSounds::heritage()),
    )
}

/// `FUN_0048dc50`'s test for `0x71a2` (disassembly `0x0048dda0..`):
/// Luke and Vader hold the same mission key (`+0x68`, `FUN_0042d170`), and
/// that mission's target container (`+0x74`) is the Emperor's container
/// (`[Emperor + 0x1c]`, `FUN_004025b0`); the Emperor must exist. The
/// Final Battle's `DarthToEmperor` Move order is such a mission
/// (`final_battle.rs`).
fn taken_to_emperor(
    world: &GameWorld,
    missions: &rebellion_core::missions::MissionState,
    luke: CharacterKey,
    vader: CharacterKey,
) -> bool {
    use rebellion_core::missions::MissionMember;
    let Some(emperor) = world
        .characters
        .values()
        .find(|c| c.dat_id.index() == EMPEROR && !c.is_killed)
    else {
        return false;
    };
    let emperor_system = emperor.current_system.or_else(|| {
        emperor
            .current_fleet
            .and_then(|fleet| world.fleets.get(fleet))
            .map(|fleet| fleet.location)
    });
    missions.missions().iter().any(|mission| {
        let holds = |key| {
            mission
                .members()
                .any(|m| m == MissionMember::Character(key))
        };
        let container = match (mission.target_abode, emperor.current_abode) {
            (Some(abode), Some(at)) => abode == at,
            (Some(_), None) | (None, Some(_)) => false,
            (None, None) => Some(mission.target_system) == emperor_system,
        };
        holds(luke) && holds(vader) && container
    })
}

/// One of a message's four parameters (`FUN_0060b9d0`): an object whose
/// property a substitution's kind selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageParameter<'a> {
    /// A character: kind 1 its name, kind 7 its Force ranking (TEXTSTRA
    /// 0x7181 "My ranking is |1:7").
    Character {
        name: &'a str,
        force_ranking: &'a str,
    },
    /// Any other named object, such as a system: kind 1 its name.
    Named { name: &'a str },
    /// A unit or a system (`FUN_004f6030`): kinds 1, 2 and 4 its own name,
    /// which is its class's when it has none (`FUN_004f62d0`), kind 3 its
    /// class's name.
    Unit { name: &'a str, class: &'a str },
    /// A side (`FUN_0052d920`): kind 1 its name, kind 2 its full name,
    /// kind 4 its adjective ([`side_parameter`]).
    Side {
        name: &'a str,
        full_name: &'a str,
        adjective: &'a str,
    },
}

impl MessageParameter<'_> {
    /// The text a substitution of `kind` takes from this parameter.
    #[must_use]
    pub fn text(&self, kind: u8) -> Option<&str> {
        match (self, kind) {
            (Self::Character { name, .. }, 1) => Some(name),
            (Self::Character { force_ranking, .. }, 7) => Some(force_ranking),
            (Self::Named { name }, 1)
            | (Self::Side { name, .. }, 1)
            | (Self::Unit { name, .. }, 1 | 2 | 4) => Some(name),
            (Self::Unit { class, .. }, 3) => Some(class),
            (Self::Side { full_name, .. }, 2) => Some(full_name),
            (Self::Side { adjective, .. }, 4) => Some(adjective),
            _ => None,
        }
    }
}

/// The story message's title and body from the player's TEXTSTRA
/// message texts, its substitutions filled from `parameters`
/// (`FUN_0060b9d0`'s four), or `None` when the texts are missing.
#[must_use]
pub fn story_text(
    class: StoryClass,
    texts: &HashMap<u16, String>,
    parameters: &[MessageParameter<'_>],
) -> Option<(String, String)> {
    let (title, body) = class.text_ids();
    Some((
        fill_message_text(texts.get(&title)?, parameters),
        fill_message_text(texts.get(&body)?, parameters),
    ))
}

/// The agent's advice `number` as a message (`FUN_0048b2e0`, class
/// `0x0065b188`): for the reader's side, filed under Advice
/// (`FUN_0048b450`: `0x200`), with TEXTSTRA `base + 3n + 1` for its title
/// and `+ 2` for its text (base `0x6000` for the Alliance, `0x6800` for the
/// Empire), on background `0x42f` / `0x430`. Its `+0x28` is `0x2a`, which
/// the reader's advisor gets. `None` when the texts are missing.
///
/// Its `+0x30` is `0x461` / `0x462`, which `FUN_00469de0` plays.
#[must_use]
pub fn agent_advice_message(
    number: u16,
    alliance: bool,
    tick: u64,
    texts: &HashMap<u16, String>,
) -> Option<GameMessage> {
    let base: u16 = if alliance { 0x6000 } else { 0x6800 };
    let title_id = base.checked_add(number.checked_mul(3)?)?.checked_add(1)?;
    let title = texts.get(&title_id)?;
    let body = texts.get(&title_id.checked_add(1)?)?;
    let (picture, events) = if alliance {
        (0x42f, [0x2a, 0])
    } else {
        (0x430, [0, 0x2a])
    };
    Some(
        GameMessage::new(tick, body.clone(), MessageCategory::Event)
            .on_rail(MessageRail::Advice, RailAudience::side(alliance))
            // Class 0x0065b188's +0x10 is 0x48ad30 (kind 8): Display grey.
            .plain()
            .with_title(title.clone())
            .with_picture(MessagePicture {
                background: picture,
                foreground: None,
            })
            .with_advisor_events(events[0], events[1])
            .with_sounds(crate::message_sound::MessageSounds::advice(alliance)),
    )
}

/// Replace each `{parameter:kind}` with that parameter's text of that kind
/// (empty when the parameter or the kind is missing).
#[must_use]
pub fn fill_message_text(template: &str, parameters: &[MessageParameter<'_>]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let token = &after[..end];
        let parsed = token.split_once(':').and_then(|(index, kind)| {
            Some((index.parse::<usize>().ok()?, kind.parse::<u8>().ok()?))
        });
        match parsed {
            Some((index, kind)) => out.push_str(
                index
                    .checked_sub(1)
                    .and_then(|slot| parameters.get(slot))
                    .and_then(|parameter| parameter.text(kind))
                    .unwrap_or_default(),
            ),
            None => out.push_str(&rest[start..=start + 1 + end]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The side's story background (`(side != 1) + 0x412`).
const fn side_background(side: CockpitFaction) -> u32 {
    match side {
        CockpitFaction::Alliance => 0x412,
        CockpitFaction::Empire => 0x413,
    }
}

/// A character's 400 by 200 story portrait (`FUN_004c5000`): its class's
/// picture (`+0x30 & 0xfff`, the list mini less `0x4000`) plus `0x1000`.
/// STRATEGY 6208-6273 hold the major characters' and 6720-6811 the
/// minor characters'.
#[must_use]
pub fn character_portrait(dat_id: DatId, major: bool) -> Option<u32> {
    character_mini_resource_id(dat_id, major).map(|mini| mini - 0x4000 + 0x1000)
}

/// A character's story portrait from its own picture (`FUN_004c5000` asks
/// its vtable `+0x30`), so Luke after Dagobah shows as a Jedi Knight
/// (STRATEGY 6224).
#[must_use]
pub fn character_portrait_of(character: &rebellion_core::world::Character) -> Option<u32> {
    rebellion_core::pictures::character_picture(character).map(|mini| mini - 0x4000 + 0x1000)
}

#[cfg(test)]
mod tests {

    #[test]
    fn an_advice_reads_its_sides_texts_files_under_advice_and_wakes_its_droid() {
        // FUN_0048b2e0: texts 0x6001 + 3n / 0x6002 + 3n for side 1, else
        // 0x6801 + 3n / 0x6802 + 3n; background 0x42f / 0x430; +0x28 0x2a;
        // category FUN_0048b450 0x200 (Advice).
        let texts: HashMap<u16, String> = [
            (0x6004, "Victory Conditions".to_owned()),
            (0x6005, "To defeat the Empire".to_owned()),
            (0x681f, "Maintenance Points".to_owned()),
            (0x6820, "Every unit".to_owned()),
        ]
        .into_iter()
        .collect();

        let alliance = agent_advice_message(1, true, 4, &texts).unwrap();
        // Its class is kind 8 (vtable +0x10 0x48ad30): Display grey.
        assert!(alliance.plain);
        assert_eq!(alliance.title.as_deref(), Some("Victory Conditions"));
        assert_eq!(alliance.text, "To defeat the Empire");
        assert_eq!(alliance.rail, Some(MessageRail::Advice));
        assert_eq!(alliance.audience, RailAudience::Alliance);
        assert_eq!(
            alliance.picture.map(|picture| picture.background),
            Some(0x42f)
        );
        assert_eq!(alliance.advisor_event, [0x2a, 0]);

        let empire = agent_advice_message(10, false, 4, &texts).unwrap();
        assert_eq!(empire.title.as_deref(), Some("Maintenance Points"));
        assert_eq!(empire.audience, RailAudience::Empire);
        assert_eq!(
            empire.picture.map(|picture| picture.background),
            Some(0x430)
        );
        assert_eq!(empire.advisor_event, [0, 0x2a]);

        assert!(agent_advice_message(2, true, 4, &texts).is_none());
    }

    fn every_text() -> HashMap<u16, String> {
        (0x7000..0x7400).map(|id| (id, "t".to_owned())).collect()
    }

    fn major(index: u32, alliance: bool, dagobah: bool) -> rebellion_core::world::Character {
        rebellion_core::world::Character {
            dat_id: DatId::new(index),
            name: format!("{index:x}"),
            is_alliance: alliance,
            is_empire: !alliance,
            is_major: true,
            dagobah_completed: dagobah,
            ..Default::default()
        }
    }

    fn sounds(strategy: u16, voice: u16) -> Option<crate::message_sound::MessageSounds> {
        Some(crate::message_sound::MessageSounds::strategy(strategy).with_voice(voice))
    }

    #[test]
    fn the_character_story_messages_carry_their_display_sounds() {
        let texts = every_text();
        let luke = major(0x242, true, true);
        let vader = major(0x281, false, false);
        let leia = major(0x241, true, false);
        // FUN_00490340: 0x44c captured, 0x478 by Jabba; an escape 0x469
        // with the escapee's voice on its own side (Luke after Dagobah 0xd8).
        let at = |reader| captured_message(None, &luke, false, "Bespin", reader, 0, &texts);
        assert_eq!(
            at(CockpitFaction::Alliance).map(|m| m.sounds),
            sounds(0x44c, 0)
        );
        assert_eq!(
            jabba_captures_message(&luke, 0, &texts).map(|m| m.sounds),
            sounds(0x478, 0)
        );
        let escape = |reader| escaped_message(&luke, false, "Bespin", reader, 0, &texts);
        assert_eq!(
            escape(CockpitFaction::Alliance).map(|m| m.sounds),
            sounds(0x469, 0xd8)
        );
        assert_eq!(
            escape(CockpitFaction::Empire).map(|m| m.sounds),
            sounds(0x469, 0)
        );
        // FUN_0048c9c0 voices the discoverer (Vader 0x128), FUN_0048c4c0
        // the rescuer (Leia 0xe5), FUN_0048b050 none.
        assert_eq!(
            discovers_traitor_message(&vader, &leia, 0, &texts).map(|m| m.sounds),
            sounds(0x47d, 0x128)
        );
        assert_eq!(
            rescue_attempt_message(&leia, 0, &texts).map(|m| m.sounds),
            sounds(0x47c, 0xe5)
        );
        assert_eq!(
            assassins_message(&leia, "Yavin", 0, &texts).map(|m| m.sounds),
            sounds(0x474, 0)
        );
        // FUN_0048e1d0 voices the reader's own character (Luke 0xda).
        let detects = detects_enemy_message(
            CockpitFaction::Alliance,
            RailAudience::Alliance,
            &luke,
            &vader,
            0,
            &texts,
        );
        assert_eq!(detects.map(|m| m.sounds), sounds(0x47c, 0xda));
        // FUN_0048df20 (Luke after Dagobah against Vader) and FUN_0048dc50.
        assert_eq!(
            confrontation_message(&luke, &vader, 0, &texts).map(|m| m.sounds),
            sounds(0x46f, 0x11a)
        );
        assert_eq!(
            heritage_message(&luke, &vader, false, 0, &texts).map(|m| m.sounds),
            sounds(0x46d, 0x11e)
        );
    }

    #[test]
    fn the_scene_story_messages_carry_their_display_sounds() {
        let texts = every_text();
        let mut world = GameWorld::default();
        let luke = world.characters.insert(major(0x242, true, false));
        // FUN_0048d190, FUN_0048d0f0, FUN_0048ce80.
        assert_eq!(
            luke_goes_to_dagobah(0, &texts).map(|m| m.sounds),
            sounds(0x46c, 0x11d)
        );
        assert_eq!(
            luke_leaves_dagobah(&world, luke, 0, &texts).map(|m| m.sounds),
            sounds(0x47c, 0)
        );
        assert_eq!(
            emperor_arrives_message(0, &texts).map(|m| m.sounds),
            sounds(0x47b, 0x130)
        );
        // FUN_0048e3c0 and FUN_0048b6e0 by Luke's Dagobah bit.
        assert_eq!(
            final_battle_message(&world, luke, 0, &texts).map(|m| m.sounds),
            sounds(0x472, 0x11c)
        );
        world.characters[luke].dagobah_completed = true;
        assert_eq!(
            final_battle_message(&world, luke, 0, &texts).map(|m| m.sounds),
            sounds(0x473, 0x12f)
        );
        assert_eq!(
            jabba_delivers_message(true, 0, &texts).map(|m| m.sounds),
            sounds(0x47a, 0x139)
        );
        assert_eq!(
            jabba_delivers_message(false, 0, &texts).map(|m| m.sounds),
            sounds(0x479, 0x123)
        );
        // FUN_0048f1e0 voices the trainer (Luke 0x135).
        let dodonna = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(0x340),
            name: "Jan Dodonna".into(),
            is_alliance: true,
            ..Default::default()
        });
        assert_eq!(
            force_user_discovered(&world, luke, dodonna, 0, &texts).map(|m| m.sounds),
            sounds(0x47c, 0x135)
        );
        // FUN_0048fa00: Han attacked (Alliance) and located (Empire), or
        // captured.
        let system = world.systems.insert(rebellion_core::world::System {
            dat_id: DatId::new(0x9000_0001),
            name: "Tatooine".into(),
            exploration_status: rebellion_core::dat::ExplorationStatus::Explored,
            popularity_alliance: 0.5,
            popularity_empire: 0.5,
            is_populated: true,
            ..Default::default()
        });
        let mut han = major(0x243, true, false);
        han.current_system = Some(system);
        let han = world.characters.insert(han);
        let bounty: Vec<_> = bounty_messages(&world, han, 0, &texts)
            .iter()
            .map(|m| m.sounds)
            .collect();
        assert_eq!(
            bounty,
            [sounds(0x475, 0x120).unwrap(), sounds(0x477, 0).unwrap()]
        );
        world.characters[han].is_captive = true;
        let bounty: Vec<_> = bounty_messages(&world, han, 0, &texts)
            .iter()
            .map(|m| m.sounds)
            .collect();
        assert_eq!(bounty, [sounds(0x476, 0x11f).unwrap()]);
    }

    #[test]
    fn the_system_story_messages_carry_their_display_sounds() {
        use rebellion_core::dat::Faction;
        let texts = every_text();
        // FUN_00499130: 0x44f as smuggling begins, none as it ends.
        let smuggling = |previous, percent| {
            smuggling_message(
                "Kessel",
                Some(Faction::Alliance),
                true,
                previous,
                percent,
                0,
                &texts,
            )
            .map(|m| m.sounds)
        };
        assert_eq!(smuggling(0, 5), sounds(0x44f, 0));
        assert_eq!(
            smuggling(5, 0),
            Some(crate::message_sound::MessageSounds::NONE)
        );
        // FUN_00498cb0: 0x452 for an Alliance system, 0x453 for an Empire one.
        let near = |holder, alliance| {
            near_uprising_message(
                rebellion_core::ids::SystemKey::default(),
                "Kessel",
                Some(holder),
                alliance,
                true,
                false,
                3,
                0,
                0,
                &texts,
            )
            .map(|m| m.sounds)
        };
        assert_eq!(near(Faction::Alliance, true), sounds(0x452, 0));
        assert_eq!(near(Faction::Empire, false), sounds(0x453, 0));
    }

    #[test]
    fn recruitment_done_tells_the_side_its_pool_is_empty() {
        // FUN_0048ae40 (class 0x65b0f8, notification 0x12c with its
        // argument set, once): TEXTSTRA 0x7210 / 0x7211, picture
        // 0x412 + (side != 1), +0x30 0x47c + (side != 1); its mask
        // FUN_0048af30 is 0x10 (Mission) and its kind FUN_0048ad30 is 8.
        let texts = HashMap::from([
            (0x7210, "Recruitment Done".to_owned()),
            (
                0x7211,
                "We regret to report that there are no more candidates to be recruited.".to_owned(),
            ),
        ]);
        let message = recruitment_done_message(false, 7, &texts).expect("a message");
        assert_eq!(message.title.as_deref(), Some("Recruitment Done"));
        assert_eq!(
            message.text,
            "We regret to report that there are no more candidates to be recruited."
        );
        assert_eq!(message.rail, Some(crate::message_log::MessageRail::Mission));
        assert_eq!(message.audience, RailAudience::Empire);
        assert!(message.plain);
        assert_eq!(message.picture.map(|p| p.background), Some(0x413));
        assert_eq!(message.sounds, MessageSounds::by_side(0x47c, false));
        let alliance = recruitment_done_message(true, 7, &texts).unwrap();
        assert_eq!(alliance.audience, RailAudience::Alliance);
        assert_eq!(alliance.picture.map(|p| p.background), Some(0x412));
        assert_eq!(alliance.sounds.strategy, 0x47c);
        assert!(recruitment_done_message(true, 7, &HashMap::new()).is_none());
    }

    #[test]
    fn a_repaired_ship_or_refilled_squadron_names_itself_and_its_container() {
        // FUN_00499de0 (0x106 with the damage flag cleared): a capital
        // ship 0x7041 / 0x7043, a squadron 0x7040 / 0x7042, the unit {1}
        // and its container {2}.
        let texts = HashMap::from([
            (0x7040, "Squadron at Full Strength".to_owned()),
            (0x7041, "Capital Ship Repaired".to_owned()),
            (
                0x7042,
                "The {1:1} Squadron attached to {2:1} has replaced all fighters lost in combat."
                    .to_owned(),
            ),
            (
                0x7043,
                "{1:1} attached to {2:1} has repaired all battle damage and is fully operational."
                    .to_owned(),
            ),
        ]);
        assert_eq!(
            repaired_texts("Victory Destroyer 2", "Fleet 2", false, &texts),
            Some((
                "Capital Ship Repaired".to_owned(),
                "Victory Destroyer 2 attached to Fleet 2 has repaired all battle damage and is fully operational."
                    .to_owned()
            ))
        );
        assert_eq!(
            repaired_texts("TIE Fighter", "Fleet 2", true, &texts),
            Some((
                "Squadron at Full Strength".to_owned(),
                "The TIE Fighter Squadron attached to Fleet 2 has replaced all fighters lost in combat."
                    .to_owned()
            ))
        );
    }

    #[test]
    fn a_mission_ended_for_its_target_or_side_reports_from_its_leader() {
        // FUN_00491500 codes 6, 7, 9, 10: 0x7138 / 0x7139 from a major
        // leader, else 0x713a / 0x713b, none for a Research mission
        // (family 0x53); 0xc only for Research: 0x7138 / 0x713c or
        // 0x713a / 0x713d; 8: 0x7140 / 0x7141 (joined {4:1}) or 0x7144
        // (neutral), else 0x7142 / 0x7143 or 0x7145. Each ends on 0x70e6
        // with the returning place, else 0x70e7.
        let texts = every_text_of([
            (0x7138, "{1:1} Mission Failed"),
            (0x7139, "My {2:1} Mission to {3:1} has failed because the target was not found at that location.  "),
            (0x713a, "{2:1} Mission Failed"),
            (0x713b, "The {2:1} Mission to {3:1} has failed because the target was not found at that location.  "),
            (0x713c, "My {2:1} Mission to {3:1} has failed because we have no research facilities at that location."),
            (0x713d, "The {2:1} Mission to {3:1} has failed because we have no research facilities at that location.  "),
            (0x7140, "{1:1} Mission Aborted"),
            (0x7141, "My {2:1} mission to {3:1} has been aborted because the system has joined the {4:1}.  "),
            (0x7142, "{2:1} Mission Aborted."),
            (0x7143, "The {2:1} mission to {3:1} has been aborted because the system has joined the {4:1}.  "),
            (0x7144, "My {2:1} mission to {3:1} has been aborted because the system has declared neutrality."),
            (0x7145, "The {2:1} mission to {3:1} has been aborted because the system has declared neutrality."),
            (0x70e6, "\nPersonnel are returning to {1:1}."),
            (0x70e7, "\nAll personnel assigned to the mission have failed to return."),
            (0x4d50, "Alliance"),
            (0x4d51, "Empire"),
        ]);
        let say = |code, research, major, joined: Option<bool>, returning| {
            mission_failed_texts(
                code,
                research,
                ("Leia Organa", major),
                "Espionage",
                "Kuat",
                joined,
                returning,
                &texts,
            )
        };
        assert_eq!(
            say(6, false, true, None, Some("Yavin")),
            Some((
                "Leia Organa Mission Failed".to_owned(),
                "My Espionage Mission to Kuat has failed because the target was not found at that location.  \nPersonnel are returning to Yavin."
                    .to_owned()
            ))
        );
        assert_eq!(
            say(10, false, false, None, None).map(|m| m.0),
            Some("Espionage Mission Failed".to_owned())
        );
        assert!(say(7, false, false, None, None)
            .unwrap()
            .1
            .ends_with("\nAll personnel assigned to the mission have failed to return."));
        assert_eq!(say(6, true, true, None, None), None);
        assert_eq!(say(0xc, false, true, None, None), None);
        assert_eq!(
            say(0xc, true, true, None, None).unwrap().1,
            "My Espionage Mission to Kuat has failed because we have no research facilities at that location.\nAll personnel assigned to the mission have failed to return."
        );
        assert!(say(0xc, true, false, None, None)
            .unwrap()
            .1
            .starts_with("The Espionage Mission to Kuat has failed because we have no research"));
        assert_eq!(
            say(8, false, true, Some(false), None).map(|m| m.0),
            Some("Leia Organa Mission Aborted".to_owned())
        );
        assert!(say(8, false, true, Some(false), None).unwrap().1.starts_with("My Espionage mission to Kuat has been aborted because the system has joined the Empire."));
        assert!(say(8, false, false, None, None).unwrap().1.starts_with("The Espionage mission to Kuat has been aborted because the system has declared neutrality."));
        assert_eq!(
            say(8, false, false, Some(true), None).unwrap().0,
            "Espionage Mission Aborted."
        );
        // Codes 3..5 are Mission Foiled ([`mission_foiled_texts`]); 0..2,
        // 0xb and up post nothing here.
        for code in [0, 1, 2, 3, 4, 5, 0xb, 0xd, 0xe, 0xf, 0x10] {
            assert_eq!(say(code, false, true, None, None), None, "{code}");
        }
    }

    fn every_text_of<const N: usize>(pairs: [(u16, &str); N]) -> HashMap<u16, String> {
        pairs
            .into_iter()
            .map(|(id, text)| (id, text.to_owned()))
            .collect()
    }

    #[test]
    fn an_advice_plays_its_sides_strategy_sound_when_displayed() {
        // FUN_0048b2e0: +0x30 = 0x461 for side 1, else 0x462; +0x32 stays
        // the base class's 0 (FUN_004c4d90). A0 cmd07-c011: WAVE 1122.
        let texts: HashMap<u16, String> = [
            (0x6004, "Victory Conditions".to_owned()),
            (0x6005, "To defeat the Empire".to_owned()),
            (0x681f, "Maintenance Points".to_owned()),
            (0x6820, "Every unit".to_owned()),
        ]
        .into_iter()
        .collect();
        let sounds = |alliance, number| {
            agent_advice_message(number, alliance, 4, &texts).map(|message| message.sounds)
        };
        let sound = |strategy| crate::message_sound::MessageSounds {
            strategy,
            sprite: 0,
            voice: 0,
        };
        assert_eq!(sounds(true, 1), Some(sound(1121)));
        assert_eq!(sounds(false, 10), Some(sound(1122)));
    }

    #[test]
    fn a_ships_arrival_hands_on_5_and_any_other_units_6() {
        // FUN_004981c0: +0x28 = 5 with texts 0x7076 / 0x7077, 6 with
        // 0x707a / 0x707b.
        use rebellion_core::manufacturing::BuildableKind;
        assert_eq!(
            arrival_event(BuildableKind::CapitalShip(Default::default())),
            5
        );
        assert_eq!(arrival_event(BuildableKind::Fighter(Default::default())), 6);
    }

    use super::*;

    #[test]
    fn diplomacy_research_and_uprising_reports_ask_to_continue_while_the_mission_goes_on() {
        // FUN_004927c0 cases 0x51, 0x53, 0x56 and 0x57 (outcome 2) append
        // 0x70db and are kind 5 (case 0x56's failure jumps to the 0x70db
        // append, LAB_004941d6); the others (0x52 Espionage, 0x55 ...) are
        // kind 3.
        use rebellion_core::missions::MissionKind;
        for kind in [
            MissionKind::Diplomacy,
            MissionKind::ShipDesignResearch,
            MissionKind::FacilityDesignResearch,
            MissionKind::TroopTrainingResearch,
            MissionKind::InciteUprising,
            MissionKind::SubdueUprising,
        ] {
            assert!(mission_report_asks_to_continue(kind, true), "{kind:?}");
            assert!(!mission_report_asks_to_continue(kind, false), "{kind:?}");
        }
        for kind in [
            MissionKind::Espionage,
            MissionKind::Recruitment,
            MissionKind::Sabotage,
        ] {
            assert!(!mission_report_asks_to_continue(kind, true), "{kind:?}");
        }
    }

    // FUN_00497940 and FUN_004981c0 set their category mask (+0x34) by the
    // unit's family; FUN_0042d8d0 files the message on that rail.
    #[test]
    fn a_unit_s_message_goes_to_the_rail_of_its_family() {
        use crate::message_log::MessageRail;
        use rebellion_core::ids::{CapitalShipKey, DatId, FighterKey};
        use rebellion_core::manufacturing::{BuildableKind, FacilityBuild};
        let build = |id| FacilityBuild {
            class: DatId::new(id),
            is_alliance: true,
        };
        let rail = unit_message_rail;
        assert_eq!(
            rail(BuildableKind::CapitalShip(CapitalShipKey::default()), false),
            MessageRail::Fleet
        );
        assert_eq!(
            rail(BuildableKind::Fighter(FighterKey::default()), false),
            MessageRail::Defense
        );
        assert_eq!(
            rail(BuildableKind::Troop(DatId::new(0x1000_0001)), true),
            MessageRail::Defense
        );
        assert_eq!(
            rail(BuildableKind::SpecialForce(DatId::new(0x3c00_0001)), false),
            MessageRail::Mission
        );
        assert_eq!(
            rail(BuildableKind::DefenseFacility(build(0x2200_0001)), false),
            MessageRail::Defense
        );
        assert_eq!(
            rail(
                BuildableKind::ManufacturingFacility(build(0x2800_0001)),
                false
            ),
            MessageRail::Manufacturing
        );
        assert_eq!(
            rail(BuildableKind::ProductionFacility(build(0x2c00_0001)), false),
            MessageRail::Resource
        );
        assert_eq!(
            rail(BuildableKind::ProductionFacility(build(0x2c00_0001)), true),
            MessageRail::Manufacturing
        );
    }

    // FUN_004981c0 (notification 0x105 clearing): TEXTSTRA 0x7076 / 0x7077,
    // 0x707a / 0x707b and the unit line 0x707e as shipped, by family.
    #[test]
    fn an_arrival_reports_ships_or_units_and_lists_the_unit() {
        use rebellion_core::ids::DatId;
        use rebellion_core::manufacturing::BuildableKind;
        use rebellion_core::world::{CapitalShipClass, GameWorld};
        let texts: HashMap<u16, String> = [
            (0x7076, "Ships arrive at {2:1}"),
            (0x7077, "The following ships have arrived at {2:1}:\n"),
            (0x707a, "Units Arrive at {2:1}"),
            (0x707b, "The following units have arrived at {2:1}:\n"),
            (0x707e, "{1:1}\n"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let mut world = GameWorld::default();
        let cruiser = world.capital_ship_classes.insert(CapitalShipClass {
            name: "Strike Cruiser".into(),
            ..CapitalShipClass::default()
        });
        assert_eq!(
            arrival_texts(
                &world,
                BuildableKind::CapitalShip(cruiser),
                "F'tral",
                &texts
            ),
            Some((
                "Ships arrive at F'tral".into(),
                "The following ships have arrived at F'tral:\nStrike Cruiser\n".into()
            ))
        );
        let regiment = arrival_texts(
            &world,
            BuildableKind::Troop(DatId::new(0x1000_0003)),
            "F'tral",
            &texts,
        )
        .unwrap();
        assert_eq!(regiment.0, "Units Arrive at F'tral");
        assert!(
            regiment
                .1
                .starts_with("The following units have arrived at F'tral:\n"),
            "{regiment:?}"
        );
        assert_eq!(
            arrival_texts(
                &world,
                BuildableKind::SpecialForce(DatId::new(0x3c00_0001)),
                "F'tral",
                &texts
            ),
            None
        );
    }

    // FUN_004981c0 case 1: A0 message-rail/fleet-arrives-averam reads
    // "Fleet Arrives at Averam" over "Fleet 3 has arrived at Averam.".
    #[test]
    fn a_fleets_arrival_names_the_fleet_and_the_system() {
        let texts: HashMap<u16, String> = [
            (0x7078, "Fleet Arrives at {2:1}"),
            (0x7079, "{1:1} has arrived at {2:1}."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            fleet_arrival_texts("Fleet 3", "Averam", &texts),
            Some((
                "Fleet Arrives at Averam".into(),
                "Fleet 3 has arrived at Averam.".into()
            ))
        );
        assert_eq!(
            fleet_arrival_texts("Fleet 3", "Averam", &HashMap::new()),
            None
        );
    }

    // FUN_004927c0 (notification 0x1f0): the shipped TEXTSTRA reports.
    #[test]
    fn a_mission_report_speaks_through_a_major_leader_and_names_the_kind_otherwise() {
        use rebellion_core::dat::Faction;
        use rebellion_core::missions::MissionKind;
        let texts: HashMap<u16, String> = [
            (0x70d0, "{1:1} Mission Report"),
            (0x70d1, "My diplomacy mission to {2:1} has increased popular support on that system.  "),
            (0x70d2, "My diplomacy mission to {2:1} had no effect on popular support in that system.  "),
            (0x70d4, "Diplomacy Mission Report"),
            (0x70d5, "The diplomacy mission to {1:1} has increased popular support on that system.  "),
            (0x70d6, "The diplomacy mission to {1:1} had no effect on our popular support on that system.  "),
            (0x70d8, "The population supports the Empire.\n"),
            (0x70d9, "The population supports the Alliance.\n"),
            (0x70da, "The population does not strongly support either side.\n"),
            (0x7108, "{1:1} Mission Report"),
            (0x710a, "My espionage mission to {2:1} was not successful."),
            (0x710b, "Espionage Mission Report"),
            (0x710c, "The espionage mission to {1:1} was successful.  "),
            (0x7113, "Subdue Uprising Mission Report"),
            (0x7115, "The Subdue Uprising mission to {1:1} failed.  The populace is still in a state of uprising.\n"),
            (0x71c0, "{1:1} Mission Report"),
            (0x71c1, "My Jedi Training mission on {2:1} was a success."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let report = |kind, success, leader, support| {
            let facts = ReportFacts {
                success,
                leader,
                system: "Averam",
                support,
                ..ReportFacts::default()
            };
            mission_report_texts(kind, &facts, &texts)
        };
        assert_eq!(
            report(MissionKind::Diplomacy, true, Some(("Leia Organa", true)), Some(Faction::Alliance)),
            Some((
                "Leia Organa Mission Report".into(),
                "My diplomacy mission to Averam has increased popular support on that system.  The population supports the Alliance.\n".into()
            ))
        );
        assert_eq!(
            report(MissionKind::Diplomacy, false, Some(("Jan Dodonna", false)), Some(Faction::Empire)),
            Some((
                "Diplomacy Mission Report".into(),
                "The diplomacy mission to Averam had no effect on our popular support on that system.  The population supports the Empire.\n".into()
            ))
        );
        assert_eq!(
            report(MissionKind::Diplomacy, true, None, None).map(|(_, body)| body),
            Some("The diplomacy mission to Averam has increased popular support on that system.  The population does not strongly support either side.\n".into())
        );
        assert_eq!(
            report(MissionKind::Diplomacy, false, Some(("Leia Organa", true)), None).map(|(_, body)| body),
            Some("My diplomacy mission to Averam had no effect on popular support in that system.  The population does not strongly support either side.\n".into())
        );
        assert_eq!(
            report(
                MissionKind::Espionage,
                false,
                Some(("Han Solo", true)),
                None
            ),
            Some((
                "Han Solo Mission Report".into(),
                "My espionage mission to Averam was not successful.".into()
            ))
        );
        assert_eq!(
            report(MissionKind::Espionage, true, None, None),
            Some((
                "Espionage Mission Report".into(),
                "The espionage mission to Averam was successful.  ".into()
            ))
        );
        assert_eq!(
            report(MissionKind::SubdueUprising, false, None, None).map(|(title, _)| title),
            Some("Subdue Uprising Mission Report".into())
        );
        assert_eq!(
            report(
                MissionKind::JediTraining,
                true,
                Some(("Luke Skywalker", true)),
                None
            ),
            Some((
                "Luke Skywalker Mission Report".into(),
                "My Jedi Training mission on Averam was a success.".into()
            ))
        );
        assert_eq!(report(MissionKind::Autoscrap, true, None, None), None);
        assert_eq!(
            mission_report_texts(
                MissionKind::Espionage,
                &ReportFacts {
                    success: true,
                    system: "Averam",
                    ..ReportFacts::default()
                },
                &HashMap::new()
            ),
            None
        );
    }

    // A0 mission-reports/emperor-espionage-chandrila-day129 and
    // espionage-coruscant-failed-day75: the reports read, word for word,
    // "My espionage mission to Chandrila was not successful.\nPersonnel are
    // returning to Coruscant." and "The espionage mission to Coruscant was
    // not successful.\nPersonnel are returning to Coruscant.".
    #[test]
    fn an_espionage_report_ends_on_where_its_personnel_return_as_a0() {
        use rebellion_core::missions::MissionKind;
        let texts: HashMap<u16, String> = [
            (0x70e6, "\nPersonnel are returning to {1:1}."),
            (0x7108, "{1:1} Mission Report"),
            (0x710a, "My espionage mission to {2:1} was not successful."),
            (0x710b, "Espionage Mission Report"),
            (0x710d, "The espionage mission to {1:1} was not successful."),
            (0x7118, "{1:1} Mission Report"),
            (
                0x711a,
                "My recruitment mission to {2:1} is complete.  I have failed to recruit anyone.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let report = |kind, leader, system, returning| {
            let facts = ReportFacts {
                leader,
                system,
                returning,
                ..ReportFacts::default()
            };
            mission_report_texts(kind, &facts, &texts)
        };
        assert_eq!(
            report(MissionKind::Espionage, Some(("Emperor Palpatine", true)), "Chandrila", Some("Coruscant")),
            Some((
                "Emperor Palpatine Mission Report".into(),
                "My espionage mission to Chandrila was not successful.\nPersonnel are returning to Coruscant."
                    .into()
            ))
        );
        assert_eq!(
            report(MissionKind::Espionage, Some(("Thrawn", false)), "Coruscant", Some("Coruscant")),
            Some((
                "Espionage Mission Report".into(),
                "The espionage mission to Coruscant was not successful.\nPersonnel are returning to Coruscant."
                    .into()
            ))
        );
        assert_eq!(
            report(MissionKind::Espionage, None, "Coruscant", None).map(|(_, body)| body),
            Some("The espionage mission to Coruscant was not successful.".into())
        );
        // Recruitment has no returning line.
        assert_eq!(
            report(
                MissionKind::Recruitment,
                Some(("Leia Organa", true)),
                "Averam",
                Some("Yavin")
            )
            .map(|(_, body)| body),
            Some(
                "My recruitment mission to Averam is complete.  I have failed to recruit anyone."
                    .into()
            )
        );
    }

    // FUN_004927c0 case 0x53: the shipped research texts.
    #[test]
    fn a_research_report_names_the_research_and_tells_progress_from_results() {
        use rebellion_core::missions::MissionKind;
        let texts: HashMap<u16, String> = [
            (0x7120, "{1:1} Mission Report"),
            (
                0x7122,
                "My {3:1} Research mission at {2:1} has produced valuable results.  ",
            ),
            (
                0x7123,
                "My {3:1} Research mission at {2:1} has not produced new information.  ",
            ),
            (0x7124, "{2:1} Mission Report"),
            (0x7125, "The {2:1} Mission at {1:1} is making progress.  "),
            (
                0x7126,
                "The {2:1} Mission at {1:1} has produced valuable results.  ",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let report = |kind, success, leader, valuable| {
            let facts = ReportFacts {
                success,
                leader,
                system: "Yavin",
                valuable,
                ..ReportFacts::default()
            };
            mission_report_texts(kind, &facts, &texts)
        };
        let pair = |title: &str, body: &str| Some((title.to_owned(), body.to_owned()));
        assert_eq!(
            report(MissionKind::ShipDesignResearch, true, None, false),
            pair(
                "Ship Design Research Mission Report",
                "The Ship Design Research Mission at Yavin is making progress.  "
            )
        );
        assert_eq!(
            report(
                MissionKind::TroopTrainingResearch,
                true,
                Some(("Agent", false)),
                true
            )
            .map(|(_, body)| body),
            Some(
                "The Troop Training Research Mission at Yavin has produced valuable results.  "
                    .into()
            )
        );
        assert_eq!(
            report(MissionKind::FacilityDesignResearch, false, Some(("Mon Mothma", true)), false),
            pair(
                "Mon Mothma Mission Report",
                "My Facility Design Research Research mission at Yavin has not produced new information.  "
            )
        );
        assert_eq!(
            report(MissionKind::ShipDesignResearch, true, Some(("Mon Mothma", true)), true)
                .map(|(_, body)| body),
            Some("My Ship Design Research Research mission at Yavin has produced valuable results.  ".into())
        );
    }

    // FUN_004927c0 cases 0x54 and 0x56: the shipped recon and incite texts.
    #[test]
    fn recon_reports_in_the_third_person_and_incite_tells_a_revolt() {
        use rebellion_core::missions::MissionKind;
        let texts: HashMap<u16, String> = [
            (0x70e8, "Recon Mission Report"),
            (0x70e9, "The reconnaissance mission to {1:1} was successful.\n"),
            (0x70ea, "The reconnaissance mission to {1:1} failed.\n"),
            (0x7100, "{1:1} Mission Report"),
            (0x7101, "My Incite Uprising mission to {2:1} was successful.  The system has gone into uprising."),
            (0x7102, "My Incite Uprising mission to {2:1} has not produced results.\n"),
            (0x7103, "Incite Uprising Mission Report"),
            (0x7104, "The Incite Uprising mission to {1:1} was successful.  "),
            (0x7105, "My Incite Uprising mission to {1:1} has not produced results.\n"),
            (0x7106, "My Incite Uprising mission to {1:1} has inflamed the uprising there, but the enemy is still in control.\n"),
            (0x7107, "My Incite Uprising mission to {2:1} has not yet overthrown the government, but the system is in uprising.\n"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let report = |kind, success, leader, revolting| {
            let facts = ReportFacts {
                success,
                leader,
                system: "Averam",
                revolting,
                ..ReportFacts::default()
            };
            mission_report_texts(kind, &facts, &texts)
        };
        let leia = Some(("Leia Organa", true));
        let agent = Some(("Agent", false));
        let pair = |title: &str, body: &str| Some((title.to_owned(), body.to_owned()));
        assert_eq!(
            report(MissionKind::Reconnaissance, true, leia, false),
            pair(
                "Recon Mission Report",
                "The reconnaissance mission to Averam was successful.\n"
            )
        );
        assert_eq!(
            report(MissionKind::Reconnaissance, false, agent, false),
            pair(
                "Recon Mission Report",
                "The reconnaissance mission to Averam failed.\n"
            )
        );
        assert_eq!(report(MissionKind::Reconnaissance, true, None, false), None);
        assert_eq!(
            report(MissionKind::InciteUprising, true, leia, true),
            pair(
                "Leia Organa Mission Report",
                "My Incite Uprising mission to Averam was successful.  The system has gone into uprising."
            )
        );
        assert_eq!(
            report(MissionKind::InciteUprising, false, leia, false).map(|(_, body)| body),
            Some("My Incite Uprising mission to Averam has not produced results.\n".into())
        );
        assert_eq!(
            report(MissionKind::InciteUprising, false, leia, true).map(|(_, body)| body),
            Some("My Incite Uprising mission to Averam has not yet overthrown the government, but the system is in uprising.\n".into())
        );
        assert_eq!(
            report(MissionKind::InciteUprising, true, agent, false),
            pair(
                "Incite Uprising Mission Report",
                "The Incite Uprising mission to Averam was successful.  "
            )
        );
        assert_eq!(
            report(MissionKind::InciteUprising, false, agent, false).map(|(_, body)| body),
            Some("My Incite Uprising mission to Averam has not produced results.\n".into())
        );
        assert_eq!(
            report(MissionKind::InciteUprising, false, agent, true).map(|(_, body)| body),
            Some("My Incite Uprising mission to Averam has inflamed the uprising there, but the enemy is still in control.\n".into())
        );
    }

    // FUN_004927c0 case 0x69: the shipped sabotage texts.
    #[test]
    fn a_sabotage_report_names_its_target_and_whether_it_fell() {
        use rebellion_core::missions::MissionKind;
        let texts: HashMap<u16, String> = [
            (0x70e0, "{1:1} Mission Report"),
            (0x70e1, "Sabotage Mission Report"),
            (
                0x70e2,
                "The sabotage mission to {1:1} targeting the {2:1} is complete.  ",
            ),
            (
                0x70e3,
                "My sabotage mission to {2:1} targeting the {3:1} is complete.  ",
            ),
            (0x70e4, "The target was destroyed."),
            (0x70e5, "  The target was not destroyed."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let report = |success, leader| {
            let facts = ReportFacts {
                success,
                leader,
                system: "Averam",
                target: Some("Orbital Battery"),
                ..ReportFacts::default()
            };
            mission_report_texts(MissionKind::Sabotage, &facts, &texts)
        };
        assert_eq!(
            report(true, Some(("Han Solo", true))),
            Some((
                "Han Solo Mission Report".into(),
                "My sabotage mission to Averam targeting the Orbital Battery is complete.  The target was destroyed."
                    .into()
            ))
        );
        assert_eq!(
            report(false, None),
            Some((
                "Sabotage Mission Report".into(),
                "The sabotage mission to Averam targeting the Orbital Battery is complete.    The target was not destroyed."
                    .into()
            ))
        );
    }

    // FUN_004927c0 cases 0x55, 0x61, 0x62 and 0x63: the shipped texts with
    // the target (+0x70) or recruit (+0xa8) last.
    #[test]
    fn character_mission_reports_name_their_target_and_how_it_ended() {
        use rebellion_core::missions::MissionKind;
        let texts: HashMap<u16, String> = [
            (0x70f0, "{1:1} Mission Report"),
            (
                0x70f1,
                "My mission to abduct {3:1} from {2:1} was a success.\n",
            ),
            (0x70f3, "Abduction Mission Report"),
            (0x70f5, "The mission to abduct {2:1} from {1:1} failed.\n"),
            (
                0x70f6,
                "{3:1} was killed during my abduction attempt at {2:1}.\n",
            ),
            (
                0x70f7,
                "{2:1} was killed during the abduction attempt at {1:1}.\n",
            ),
            (0x70f8, "{1:1} Mission Report"),
            (
                0x70f9,
                "My assassination mission is complete. {3:1} has been eliminated.\n",
            ),
            (
                0x70fa,
                "My assassination mission to {2:1} is complete.  {3:1} has not been eliminated.\n",
            ),
            (0x70fb, "Assassination Mission Report"),
            (
                0x70fc,
                "The assassination mission to {1:1} is complete.  {2:1} has been eliminated.\n",
            ),
            (
                0x70fd,
                "The assassination mission to {1:1} is complete.  {2:1} has not been eliminated.\n",
            ),
            (
                0x70fe,
                "The assassination mission to {1:1} is complete.  {2:1} has been injured.\n",
            ),
            (0x7118, "{1:1} Mission Report"),
            (
                0x7119,
                "My recruitment mission to {2:1} was successful. {3:1} is at your command.",
            ),
            (
                0x711a,
                "My recruitment mission to {2:1} is complete.  I have failed to recruit anyone.",
            ),
            (0x711b, "{1:1} Recruits {3:1}"),
            (0x7130, "{1:1} Mission Report"),
            (0x7132, "My mission to rescue {3:1} from {2:1} failed."),
            (0x7133, "Rescue Mission Report"),
            (
                0x7134,
                "The mission to rescue {2:1} from {1:1} succeeded.\n",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let report = |kind, success, leader, killed| {
            let facts = ReportFacts {
                success,
                leader,
                system: "Averam",
                target: Some("Jan Dodonna"),
                target_killed: killed,
                recruit: Some("Wedge Antilles"),
                ..ReportFacts::default()
            };
            mission_report_texts(kind, &facts, &texts)
        };
        let leia = Some(("Leia Organa", true));
        let agent = Some(("Agent", false));
        let pair = |title: &str, body: &str| Some((title.to_owned(), body.to_owned()));
        assert_eq!(
            report(MissionKind::Recruitment, true, leia, false),
            pair(
                "Leia Organa Recruits Wedge Antilles",
                "My recruitment mission to Averam was successful. Wedge Antilles is at your command."
            )
        );
        assert_eq!(
            report(MissionKind::Recruitment, false, leia, false),
            pair(
                "Leia Organa Mission Report",
                "My recruitment mission to Averam is complete.  I have failed to recruit anyone."
            )
        );
        // Only a major character's recruitment has texts.
        assert_eq!(report(MissionKind::Recruitment, true, agent, false), None);
        assert_eq!(
            report(MissionKind::Rescue, false, leia, false),
            pair(
                "Leia Organa Mission Report",
                "My mission to rescue Jan Dodonna from Averam failed."
            )
        );
        assert_eq!(
            report(MissionKind::Rescue, true, agent, false),
            pair(
                "Rescue Mission Report",
                "The mission to rescue Jan Dodonna from Averam succeeded.\n"
            )
        );
        assert_eq!(
            report(MissionKind::Abduction, true, leia, false).map(|(_, body)| body),
            Some("My mission to abduct Jan Dodonna from Averam was a success.\n".into())
        );
        assert_eq!(
            report(MissionKind::Abduction, true, leia, true).map(|(_, body)| body),
            Some("Jan Dodonna was killed during my abduction attempt at Averam.\n".into())
        );
        assert_eq!(
            report(MissionKind::Abduction, true, None, true),
            pair(
                "Abduction Mission Report",
                "Jan Dodonna was killed during the abduction attempt at Averam.\n"
            )
        );
        assert_eq!(
            report(MissionKind::Abduction, false, agent, true).map(|(_, body)| body),
            Some("The mission to abduct Jan Dodonna from Averam failed.\n".into())
        );
        assert_eq!(
            report(MissionKind::Assassination, true, leia, true).map(|(_, body)| body),
            Some("My assassination mission is complete. Jan Dodonna has been eliminated.\n".into())
        );
        assert_eq!(
            report(MissionKind::Assassination, true, leia, false),
            pair("Leia Organa Mission Report", "")
        );
        assert_eq!(
            report(MissionKind::Assassination, false, leia, false).map(|(_, body)| body),
            Some(
                "My assassination mission to Averam is complete.  Jan Dodonna has not been eliminated.\n"
                    .into()
            )
        );
        assert_eq!(
            report(MissionKind::Assassination, true, agent, true),
            pair(
                "Assassination Mission Report",
                "The assassination mission to Averam is complete.  Jan Dodonna has been eliminated.\n"
            )
        );
        assert_eq!(
            report(MissionKind::Assassination, true, agent, false).map(|(_, body)| body),
            Some(
                "The assassination mission to Averam is complete.  Jan Dodonna has been injured.\n"
                    .into()
            )
        );
        assert_eq!(
            report(MissionKind::Assassination, false, agent, false).map(|(_, body)| body),
            Some(
                "The assassination mission to Averam is complete.  Jan Dodonna has not been eliminated.\n"
                    .into()
            )
        );
    }

    // FUN_004955b0 (notification 0x200): TEXTSTRA 0x70c0..0x70c5 as
    // shipped; A0 mission-reports/index-day914-top lists "Mon Mothma
    // Arrives at Klatooine".
    #[test]
    fn personnel_arrive_speaks_through_a_major_leader_and_lists_the_others() {
        let texts: HashMap<u16, String> = [
            (0x70c0, "Personnel Arrive at {2:1}"),
            (0x70c1, "{1:1} Arrives at {2:1}"),
            (0x70c2, "\n{1:1}"),
            (0x70c3, "The following personnel have arrived at {2:1}.\n"),
            (
                0x70c4,
                "I have arrived at {2:1}.  The following personnel have arrived with me:",
            ),
            (0x70c5, "I have arrived at {2:1}.  "),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            personnel_arrive_texts(&[("Mon Mothma", true)], "Klatooine", &texts),
            Some((
                "Mon Mothma Arrives at Klatooine".into(),
                "I have arrived at Klatooine.  ".into()
            ))
        );
        assert_eq!(
            personnel_arrive_texts(
                &[("Mon Mothma", true), ("Afyon", false), ("Bria Tharen", false)],
                "Klatooine",
                &texts
            ),
            Some((
                "Mon Mothma Arrives at Klatooine".into(),
                "I have arrived at Klatooine.  The following personnel have arrived with me:\nAfyon\nBria Tharen"
                    .into()
            ))
        );
        assert_eq!(
            personnel_arrive_texts(&[("Afyon", false), ("Mon Mothma", true)], "Drall", &texts),
            Some((
                "Personnel Arrive at Drall".into(),
                "The following personnel have arrived at Drall.\n\nAfyon\nMon Mothma".into()
            ))
        );
        assert_eq!(
            personnel_arrive_texts(&[("Mon Mothma", true), ("Afyon", false)], "Klatooine", &texts)
                .map(|(_, body)| body),
            Some("I have arrived at Klatooine.  The following personnel have arrived with me:\nAfyon".into())
        );
        assert_eq!(personnel_arrive_texts(&[], "Drall", &texts), None);
        assert_eq!(
            personnel_arrive_texts(&[("Afyon", false)], "Drall", &HashMap::new()),
            None
        );
    }

    // FUN_0048fdf0: TEXTSTRA 0x7160..0x7164 and 0x7365 as shipped.
    #[test]
    fn character_health_takes_its_titles_and_bodies() {
        let texts: HashMap<u16, String> = [
            (0x7160, "{1:1} Injured"),
            (0x7161, "{1:1} has been injured."),
            (0x7162, "{1:1} Healed"),
            (0x7163, "{1:1} has been healed of all injuries."),
            (0x7164, "{1:1} Killed"),
            (0x7365, "{1:1} has been killed."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let pair = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert_eq!(
            character_health_texts("Han Solo", CharacterHealth::Injured, &texts),
            pair("Han Solo Injured", "Han Solo has been injured.")
        );
        assert_eq!(
            character_health_texts("Han Solo", CharacterHealth::Healed, &texts),
            pair(
                "Han Solo Healed",
                "Han Solo has been healed of all injuries."
            )
        );
        assert_eq!(
            character_health_texts("Han Solo", CharacterHealth::Killed, &texts),
            pair("Han Solo Killed", "Han Solo has been killed.")
        );
        assert_eq!(
            character_health_texts("Han Solo", CharacterHealth::Killed, &HashMap::new()),
            None
        );
    }

    // FUN_00490340 cases 1 and 2: TEXTSTRA 0x715c..0x715f as shipped. The
    // side test is the capture's: A0 empire-clean/31-needa-captured gives
    // the captive's own side the "by the {3}" case, so the escapee's side
    // reads 0x715d and the captor's 0x715f.
    #[test]
    fn an_escape_reads_from_the_captors_side_and_the_escapees() {
        let texts: HashMap<u16, String> = [
            (0x4d51, "Empire"),
            (0x715c, "{1:1} Escaped"),
            (0x715d, "{1:1} escaped from the {3:1} at {2:1}."),
            (0x715e, "{1:1} Escaped"),
            (0x715f, "{1:1} has escaped from imprisonment at {2:1}."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let leia = rebellion_core::world::Character {
            dat_id: DatId::new(0x241),
            name: "Leia Organa".into(),
            is_alliance: true,
            is_major: true,
            ..rebellion_core::world::Character::default()
        };
        let captors =
            escaped_message(&leia, false, "Coruscant", CockpitFaction::Empire, 9, &texts).unwrap();
        assert_eq!(captors.title.as_deref(), Some("Leia Organa Escaped"));
        assert_eq!(
            captors.text,
            "Leia Organa has escaped from imprisonment at Coruscant."
        );
        assert_eq!(captors.audience, RailAudience::Empire);
        assert_eq!(captors.picture.map(|p| p.background), Some(0x405));
        assert_eq!(captors.advisor_event, [0x18, 0x18]);
        let own = escaped_message(
            &leia,
            false,
            "Coruscant",
            CockpitFaction::Alliance,
            9,
            &texts,
        )
        .unwrap();
        assert_eq!(
            own.text,
            "Leia Organa escaped from the Empire at Coruscant."
        );
        assert_eq!(own.audience, RailAudience::Alliance);
        // FUN_00490340's speaker per major (case 1).
        for (record, code) in [
            (0x240, 0x26),
            (0x241, 0x18),
            (0x242, 0x25),
            (0x243, 0x19),
            (0x280, 0x27),
            (0x281, 0x28),
        ] {
            let major = rebellion_core::world::Character {
                dat_id: DatId::new(record),
                is_major: true,
                ..leia.clone()
            };
            let message =
                escaped_message(&major, false, "X", CockpitFaction::Empire, 1, &texts).unwrap();
            assert_eq!(message.advisor_event, [code, code], "{record:#x}");
        }
        let agent = rebellion_core::world::Character {
            name: "Agent".into(),
            is_alliance: true,
            ..rebellion_core::world::Character::default()
        };
        let mine = |reader| {
            escaped_message(&agent, false, "X", reader, 1, &texts)
                .unwrap()
                .advisor_event
        };
        assert_eq!(mine(CockpitFaction::Alliance), [0x24, 0x24]);
        assert_eq!(mine(CockpitFaction::Empire), [0, 0]);
        assert!(escaped_message(
            &agent,
            false,
            "X",
            CockpitFaction::Empire,
            1,
            &HashMap::new()
        )
        .is_none());
    }

    // FUN_004981c0 case 4: TEXTSTRA 0x707c / 0x707d as shipped.
    #[test]
    fn the_headquarters_arrival_names_its_system() {
        let texts: HashMap<u16, String> = [
            (0x707c, "Headquarters Arrives"),
            (0x707d, "The Alliance Headquarters has arrived at {2:1}"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            headquarters_arrival_texts("Dantooine", &texts),
            Some((
                "Headquarters Arrives".into(),
                "The Alliance Headquarters has arrived at Dantooine".into()
            ))
        );
        assert_eq!(
            headquarters_arrival_texts("Dantooine", &HashMap::new()),
            None
        );
    }

    // FUN_00491500 codes 3..5: TEXTSTRA 0x7148..0x714b as shipped.
    #[test]
    fn a_foiled_mission_reports_to_its_side_through_its_leader() {
        let texts: HashMap<u16, String> = [
            (0x7148, "{1:1} Mission Foiled"),
            (
                0x7149,
                "My {2:1} mission to {3:1} has been foiled by opposing forces.  ",
            ),
            (0x714a, "{2:1} Mission Foiled"),
            (
                0x714b,
                "The {2:1} mission to {3:1} has been foiled by opposing forces.  ",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            mission_foiled_texts(("Han Solo", true), "Espionage", "Averam", None, &texts),
            Some((
                "Han Solo Mission Foiled".into(),
                "My Espionage mission to Averam has been foiled by opposing forces.  ".into()
            ))
        );
        assert_eq!(
            mission_foiled_texts(("Agent", false), "Espionage", "Averam", None, &texts),
            Some((
                "Espionage Mission Foiled".into(),
                "The Espionage mission to Averam has been foiled by opposing forces.  ".into()
            ))
        );
        assert_eq!(
            mission_foiled_texts(
                ("Agent", false),
                "Espionage",
                "Averam",
                None,
                &HashMap::new()
            ),
            None
        );
    }

    // FUN_00491500 (notification 0x1f1): TEXTSTRA 0x713e / 0x713f as shipped.
    #[test]
    fn a_foiled_enemy_mission_names_the_mission_and_its_target() {
        let texts: HashMap<u16, String> = [
            (0x713e, "Enemy Mission Foiled"),
            (
                0x713f,
                "An enemy {1:1} mission to {2:1} has been foiled by our forces.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            enemy_mission_foiled_texts("Espionage", "Averam", &texts),
            Some((
                "Enemy Mission Foiled".into(),
                "An enemy Espionage mission to Averam has been foiled by our forces.".into()
            ))
        );
        assert_eq!(
            enemy_mission_foiled_texts("Espionage", "Averam", &HashMap::new()),
            None
        );
    }

    // FUN_00491500: the opponent reads 0x713e whatever the code; a run
    // course (1) and an abort (2) are not foiled.
    #[test]
    fn every_end_but_a_run_course_or_an_abort_foils_a_mission() {
        assert!(!foils_the_mission(1));
        assert!(!foils_the_mission(2));
        assert!(foils_the_mission(3));
        assert!(foils_the_mission(5));
        assert!(foils_the_mission(7));
    }

    // FUN_00499aa0 (0x125..0x127) and FUN_0048abc0 (0x129..0x12b): TEXTSTRA
    // 0x7048 / 0x7049 and 0x7218..0x721b as shipped; the class is the first
    // of the tree whose research order equals the new level (FUN_00567a90).
    #[test]
    fn research_names_the_class_it_opened_and_says_when_a_tree_is_done() {
        use rebellion_core::ids::DatId;
        use rebellion_core::research::TechType;
        use rebellion_core::world::{CapitalShipClass, GameWorld};
        let texts: HashMap<u16, String> = [
            (0x7048, "{1:1} Research Complete"),
            (
                0x7049,
                "R&D Reports that the {1:1} is now available for manufacture.",
            ),
            (0x7218, "Research Exhausted"),
            (
                0x7219,
                "There are no further advances expected in ship construction.",
            ),
            (
                0x721a,
                "There are no further advances expected in troop training.",
            ),
            (
                0x721b,
                "There are no further advances expected in facility construction.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let mut world = GameWorld::default();
        for (id, name, order, alliance) in [
            (0x1400_0003, "Assault Frigate", 2, true),
            (0x1400_0002, "Nebulon-B Frigate", 1, true),
            (0x1400_0004, "Dreadnaught", 1, false),
        ] {
            world.capital_ship_classes.insert(CapitalShipClass {
                dat_id: DatId::new(id),
                name: name.into(),
                is_alliance: alliance,
                is_empire: !alliance,
                research_order: order,
                refined_material_cost: 10,
                ..CapitalShipClass::default()
            });
        }
        assert_eq!(
            research_complete_texts(&world, true, TechType::Ship, 1, &texts),
            Some((
                "Nebulon-B Frigate Research Complete".into(),
                "R&D Reports that the Nebulon-B Frigate is now available for manufacture.".into()
            ))
        );
        assert_eq!(
            research_complete_texts(&world, false, TechType::Ship, 1, &texts)
                .map(|(title, _)| title),
            Some("Dreadnaught Research Complete".into())
        );
        // A fighter class opens on the same tree.
        for (id, name) in [(0x1c00_0001, "A-wing"), (0x1c00_0002, "B-wing")] {
            world
                .fighter_classes
                .insert(rebellion_core::world::FighterClass {
                    dat_id: DatId::new(id),
                    name: name.into(),
                    is_alliance: true,
                    research_order: if id == 0x1c00_0002 { 3 } else { 4 },
                    refined_material_cost: 5,
                    ..rebellion_core::world::FighterClass::default()
                });
        }
        assert_eq!(
            research_complete_texts(&world, true, TechType::Ship, 3, &texts)
                .map(|(title, _)| title),
            Some("B-wing Research Complete".into())
        );
        // No class at that order: no message.
        assert_eq!(
            research_complete_texts(&world, true, TechType::Ship, 5, &texts),
            None
        );
        // The Encyclopedia entry: the catalog's capital family 0x14 and
        // fighter family 0x1c over the port's bare record ids.
        let mut bare = GameWorld::default();
        bare.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x43),
            name: "Nebulon-B Frigate".into(),
            is_alliance: true,
            research_order: 1,
            refined_material_cost: 10,
            ..CapitalShipClass::default()
        });
        bare.fighter_classes
            .insert(rebellion_core::world::FighterClass {
                dat_id: DatId::new(0x07),
                name: "TIE Bomber".into(),
                is_empire: true,
                research_order: 1,
                refined_material_cost: 5,
                ..rebellion_core::world::FighterClass::default()
            });
        assert_eq!(
            research_complete_encyclopedia_object(&bare, true, TechType::Ship, 1),
            Some(0x1400_0043)
        );
        assert_eq!(
            research_complete_encyclopedia_object(&bare, false, TechType::Ship, 1),
            Some(0x1c00_0007)
        );
        // A capital class sharing the fighter's record id, of another order
        // or side, does not make it a capital ship.
        for (order, alliance) in [(2, false), (1, true)] {
            bare.capital_ship_classes.insert(CapitalShipClass {
                dat_id: DatId::new(0x07),
                name: "Other".into(),
                is_alliance: alliance,
                is_empire: !alliance,
                research_order: order,
                refined_material_cost: 10,
                ..CapitalShipClass::default()
            });
        }
        assert_eq!(
            research_complete_encyclopedia_object(&bare, false, TechType::Ship, 1),
            Some(0x1c00_0007)
        );
        assert_eq!(
            research_complete_encyclopedia_object(&world, true, TechType::Ship, 1),
            Some(0x1400_0002)
        );
        assert_eq!(
            research_exhausted_texts(TechType::Troop, &texts),
            Some((
                "Research Exhausted".into(),
                "There are no further advances expected in troop training.".into()
            ))
        );
        assert_eq!(
            research_exhausted_texts(TechType::Ship, &texts).map(|(_, body)| body),
            Some("There are no further advances expected in ship construction.".into())
        );
        assert_eq!(
            research_exhausted_texts(TechType::Facility, &texts).map(|(_, body)| body),
            Some("There are no further advances expected in facility construction.".into())
        );
    }

    // FUN_004950d0 (notification 0x182): TEXTSTRA 0x70c8..0x70ca as shipped;
    // the side is the system's before the blast, by kind 4 (FUN_0052d920).
    #[test]
    fn the_death_star_names_the_side_whose_system_it_destroyed() {
        use rebellion_core::dat::Faction;
        let texts: HashMap<u16, String> = [
            (0x70c8, "{2:1} Destroyed!"),
            (
                0x70c9,
                "The Death Star has destroyed the {1:4} system {3:1}.",
            ),
            (
                0x70ca,
                "The Death Star has destroyed the neutral system {2:1}.",
            ),
            (0x4d70, "Alliance"),
            (0x4d71, "Imperial"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            death_star_destroyed_texts("Alderaan", Some(Faction::Alliance), &texts),
            Some((
                "Alderaan Destroyed!".into(),
                "The Death Star has destroyed the Alliance system Alderaan.".into()
            ))
        );
        assert_eq!(
            death_star_destroyed_texts("Alderaan", Some(Faction::Empire), &texts)
                .map(|(_, body)| body),
            Some("The Death Star has destroyed the Imperial system Alderaan.".into())
        );
        assert_eq!(
            death_star_destroyed_texts("Alderaan", Some(Faction::Neutral), &texts)
                .map(|(_, body)| body),
            Some("The Death Star has destroyed the neutral system Alderaan.".into())
        );
        assert_eq!(
            death_star_destroyed_texts("Alderaan", None, &texts).map(|(_, body)| body),
            Some("The Death Star has destroyed the neutral system Alderaan.".into())
        );
        // +0x5c 0x6f (MDATA.101), kind 6 (0x4953a0): a movie under the body.
        assert_eq!(
            death_star_destroyed_movie("Alderaan", Some(Faction::Alliance), &texts),
            StoryMovie {
                movie: 101,
                caption: "The Death Star has destroyed the Alliance system Alderaan.".into()
            }
        );
    }

    // FUN_00497940 (notification 0x107): TEXTSTRA 0x7086..0x708f and 0x707f
    // as shipped, by the unit's family; kind 3 is the class's name
    // (FUN_004f6030).
    #[test]
    fn a_deployed_unit_takes_the_texts_of_its_family() {
        use rebellion_core::ids::DatId;
        use rebellion_core::manufacturing::BuildableKind;
        use rebellion_core::world::{CapitalShipClass, FighterClass, GameWorld};
        let texts: HashMap<u16, String> = [
            (0x707f, "{1:1}\n"),
            (0x7086, "{1:3} Deployed at {2:1}"),
            (0x7087, "The new {1:3}, {1:1}, has been deployed at {2:1}."),
            (0x7088, "{1:1} Deployed to {2:1}"),
            (0x7089, "The following units have been deployed to {2:1}:\n"),
            (0x708a, "{1:1} Squadron Deployed at {2:1}"),
            (0x708b, "A new {1:1} squadron has been deployed to {2:1}."),
            (0x708c, "{1:1} Deployed at {2:1}"),
            (0x708d, "A new {1:1} has been deployed to {2:1}."),
            (0x708e, "New Death Star Deployed at {2:1}"),
            (
                0x708f,
                "The new Death Star, {1:1}, has been deployed at {2:1}.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let mut world = GameWorld::default();
        let frigate = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x1400_0002),
            name: "Nebulon-B Frigate".into(),
            ..CapitalShipClass::default()
        });
        let death_star = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(rebellion_core::world::DEATH_STAR_CLASS_ID),
            name: "Death Star".into(),
            ..CapitalShipClass::default()
        });
        let xwing = world.fighter_classes.insert(FighterClass {
            name: "X-wing".into(),
            ..FighterClass::default()
        });
        let say = |kind| deployed_texts(&world, kind, None, "Fondor", None, &texts);
        assert_eq!(
            say(BuildableKind::CapitalShip(frigate)),
            Some((
                "Nebulon-B Frigate Deployed at Fondor".into(),
                "The new Nebulon-B Frigate, Nebulon-B Frigate, has been deployed at Fondor.".into()
            ))
        );
        // A0 2026-11-21-build-dest-16/26, 27: the title names the class,
        // the body the ship's own name from its order.
        assert_eq!(
            deployed_texts(
                &world,
                BuildableKind::CapitalShip(frigate),
                Some("Nebulon-B Frigate 1"),
                "Fondor",
                None,
                &texts
            ),
            Some((
                "Nebulon-B Frigate Deployed at Fondor".into(),
                "The new Nebulon-B Frigate, Nebulon-B Frigate 1, has been deployed at Fondor."
                    .into()
            ))
        );
        assert_eq!(
            say(BuildableKind::CapitalShip(death_star)),
            Some((
                "New Death Star Deployed at Fondor".into(),
                "The new Death Star, Death Star, has been deployed at Fondor.".into()
            ))
        );
        assert_eq!(
            say(BuildableKind::Fighter(xwing)),
            Some((
                "X-wing Squadron Deployed at Fondor".into(),
                "A new X-wing squadron has been deployed to Fondor.".into()
            ))
        );
        let regiment = say(BuildableKind::Troop(DatId::new(0x1000_0003))).unwrap();
        assert!(regiment.0.ends_with(" Deployed to Fondor"), "{regiment:?}");
        assert!(
            regiment
                .1
                .starts_with("The following units have been deployed to Fondor:\n"),
            "{regiment:?}"
        );
        assert!(regiment.1.ends_with('\n'), "{regiment:?}");
        // A0 2026-11-21-build-dest-16/16, 17: the title names the system,
        // the body the ship the regiment boarded.
        let aboard = deployed_texts(
            &world,
            BuildableKind::Troop(DatId::new(0x1000_0003)),
            None,
            "Averam",
            Some("Victory Destroyer 2"),
            &texts,
        )
        .unwrap();
        assert!(aboard.0.ends_with(" Deployed to Averam"), "{aboard:?}");
        assert!(
            aboard
                .1
                .starts_with("The following units have been deployed to Victory Destroyer 2:\n"),
            "{aboard:?}"
        );
        assert_eq!(
            say(BuildableKind::SpecialForce(DatId::new(0x3c00_0009))),
            None
        );
        // Every other special force speaks with the regiments' texts.
        let commandos = say(BuildableKind::SpecialForce(DatId::new(0x3c00_0001))).unwrap();
        assert!(
            commandos.0.ends_with(" Deployed to Fondor"),
            "{commandos:?}"
        );
    }

    // FUN_0048be60 (notification 0x160): TEXTSTRA 0x71f8..0x71fd as shipped,
    // by the manager's area (slot +0x1ec: 1 construction, 2 training,
    // otherwise shipyards).
    #[test]
    fn an_idle_area_names_its_own_kind_of_facility() {
        use rebellion_core::manufacturing::ProductionArea;
        let texts: HashMap<u16, String> = [
            (0x71f8, "Construction Yard Idle on {1:1}"),
            (
                0x71f9,
                "The Construction Yards at {1:1} have completed their assigned tasks.",
            ),
            (0x71fa, "Training Facility Idle on {1:1}"),
            (
                0x71fb,
                "The Training Facilities at {1:1} are no longer in use.",
            ),
            (0x71fc, "Shipyard Idle on {1:1}"),
            (
                0x71fd,
                "The Shipyards at {1:1} are available for new construction orders.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            facility_idle_texts("Fondor", ProductionArea::Shipyard, &texts),
            Some((
                "Shipyard Idle on Fondor".into(),
                "The Shipyards at Fondor are available for new construction orders.".into()
            ))
        );
        assert_eq!(
            facility_idle_texts("Fondor", ProductionArea::TrainingFacility, &texts),
            Some((
                "Training Facility Idle on Fondor".into(),
                "The Training Facilities at Fondor are no longer in use.".into()
            ))
        );
        assert_eq!(
            facility_idle_texts("Fondor", ProductionArea::ConstructionYard, &texts),
            Some((
                "Construction Yard Idle on Fondor".into(),
                "The Construction Yards at Fondor have completed their assigned tasks.".into()
            ))
        );
    }

    // FUN_00499760 (notification 0x100): TEXTSTRA 0x7038..0x703d as
    // shipped; the side is named by FUN_0052d920 (kind 1 0x4d50 / 0x4d51,
    // kind 4 0x4d70 / 0x4d71).
    #[test]
    fn a_system_moved_by_its_support_joins_a_side_or_declares_neutrality() {
        use rebellion_core::dat::Faction;
        let texts: HashMap<u16, String> = [
            (0x7038, "{1:1} Joins"),
            (0x7039, "{1:1} Joins Enemy"),
            (0x703a, "{1:1} Declares Neutrality"),
            (
                0x703b,
                "Popular support on {1:1} has caused that world to join the {2:1}.",
            ),
            (
                0x703c,
                "Popular dissent on {1:1} has caused that world to join the {2:1}.",
            ),
            (
                0x703d,
                "Divided loyalty on {1:1} has caused that world to abandon the {2:4} cause.",
            ),
            (0x4d50, "Alliance"),
            (0x4d51, "Empire"),
            (0x4d70, "Alliance"),
            (0x4d71, "Imperial"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let say = |previous, holder, viewer_is_alliance| {
            control_change_texts("Bespin", previous, holder, viewer_is_alliance, &texts)
        };
        assert_eq!(
            say(None, Some(Faction::Alliance), true),
            Some((
                "Bespin Joins".into(),
                "Popular support on Bespin has caused that world to join the Alliance.".into()
            ))
        );
        assert_eq!(
            say(Some(Faction::Alliance), Some(Faction::Empire), true),
            Some((
                "Bespin Joins Enemy".into(),
                "Popular dissent on Bespin has caused that world to join the Empire.".into()
            ))
        );
        assert_eq!(
            say(Some(Faction::Empire), Some(Faction::Neutral), true),
            Some((
                "Bespin Declares Neutrality".into(),
                "Divided loyalty on Bespin has caused that world to abandon the Imperial cause."
                    .into()
            ))
        );
        assert_eq!(
            say(Some(Faction::Alliance), None, false).map(|(_, body)| body),
            Some(
                "Divided loyalty on Bespin has caused that world to abandon the Alliance cause."
                    .into()
            )
        );
        // No change of side, no message.
        assert_eq!(
            say(Some(Faction::Empire), Some(Faction::Empire), true),
            None
        );
        assert_eq!(say(Some(Faction::Neutral), None, true), None);
    }

    // FUN_004960f0 (0x14e) and FUN_00495e90 (0x340): TEXTSTRA 0x70a0..0x70a3
    // and 0x70a8..0x70aa as shipped; the holder reads the other side's
    // adjective (FUN_004f3dd0(viewer, 3 - holder) at 0x4961c9).
    #[test]
    fn a_blockade_reads_differently_for_the_holder_and_the_blockader() {
        use rebellion_core::dat::Faction;
        let texts: HashMap<u16, String> = [
            (0x70a0, "Fleet Initiates Blockade of {1:1}"),
            (0x70a1, "{3:1} has initiated a blockade of {2:1}."),
            (0x70a2, "{1:1} Under Blockade"),
            (
                0x70a3,
                "{1:4} ships have been detected at {2:1}.  The world is under enemy blockade.",
            ),
            (0x70a8, "Evacuation Losses"),
            (
                0x70a9,
                "The following units were lost running an enemy blockade of {2:1}.\n",
            ),
            (0x70aa, "\n{1:1}"),
            (0x4d70, "Alliance"),
            (0x4d71, "Imperial"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            blockade_texts("Bespin", Some(Faction::Alliance), "Fleet 3", true, &texts),
            Some((
                "Bespin Under Blockade".into(),
                "Imperial ships have been detected at Bespin.  The world is under enemy blockade."
                    .into()
            ))
        );
        assert_eq!(
            blockade_texts("Bespin", Some(Faction::Alliance), "Fleet 3", false, &texts),
            Some((
                "Fleet Initiates Blockade of Bespin".into(),
                "Fleet 3 has initiated a blockade of Bespin.".into()
            ))
        );
        assert_eq!(
            blockade_texts("Bespin", Some(Faction::Empire), "Fleet 3", false, &texts)
                .map(|(_, body)| body),
            Some(
                "Alliance ships have been detected at Bespin.  The world is under enemy blockade."
                    .into()
            )
        );
        assert_eq!(
            blockade_texts("Bespin", Some(Faction::Neutral), "Fleet 3", true, &texts),
            None
        );
        assert_eq!(
            evacuation_losses_texts("Alliance Army Regiment", "Bespin", &texts),
            Some((
                "Evacuation Losses".into(),
                "The following units were lost running an enemy blockade of Bespin.\n\nAlliance Army Regiment"
                    .into()
            ))
        );
    }

    // FUN_00491060 (0x153) and FUN_00498970 (0x304): TEXTSTRA 0x7150 /
    // 0x7151 and 0x7080..0x7082 as shipped; 0x7081 names the system as
    // its third substitution.
    #[test]
    fn informants_and_maintenance_shortfall_take_their_texts() {
        let texts: HashMap<u16, String> = [
            (0x7150, "Informants Provide Information"),
            (0x7151, "Informants have provided us with information about {1:1}."),
            (0x7080, "Maintenance Shortfall"),
            (
                0x7081,
                "The following units have been destroyed at {3:1} due to a maintenance shortfall:\n",
            ),
            (0x7082, "{1:1}\n"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            informants_texts("Mon Calamari", &texts),
            Some((
                "Informants Provide Information".into(),
                "Informants have provided us with information about Mon Calamari.".into()
            ))
        );
        assert_eq!(
            maintenance_texts(Some("Kuat"), "Victory-class Star Destroyer", &texts),
            Some((
                "Maintenance Shortfall".into(),
                "The following units have been destroyed at Kuat due to a maintenance shortfall:\nVictory-class Star Destroyer\n".into()
            ))
        );
        // A0 maintenance-shortfall/alliance-view-coruscant-day163: "The
        // following units have been destroyed at Coruscant due to a
        // maintenance shortfall:" over "TIE Fighter".
        assert_eq!(
            maintenance_texts(Some("Coruscant"), "TIE Fighter", &texts),
            Some((
                "Maintenance Shortfall".into(),
                "The following units have been destroyed at Coruscant due to a maintenance shortfall:\nTIE Fighter\n".into()
            ))
        );
        assert_eq!(
            maintenance_texts(None, "Mine", &texts).map(|(_, body)| body),
            Some("The following units have been destroyed at  due to a maintenance shortfall:\nMine\n".into())
        );
    }

    #[test]
    fn saboteurs_strike_names_the_system_and_each_unit() {
        // FUN_0048b9a0: TEXTSTRA 0x7083..0x7085 as shipped. A0
        // saboteurs-clean/test-day651-saboteurs-yavin (an unedited Alliance
        // game): "Saboteurs Strike at Yavin" over "The following units were
        // destroyed by saboteurs at Yavin:" and "Alliance Army Regiment".
        let texts: HashMap<u16, String> = [
            (0x7083, "Saboteurs Strike at {3:1}"),
            (
                0x7084,
                "The following units were destroyed by saboteurs at {3:1}:\n",
            ),
            (0x7085, "{1:1}\n"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            saboteurs_texts("Yavin", "Alliance Army Regiment", &texts),
            Some((
                "Saboteurs Strike at Yavin".into(),
                "The following units were destroyed by saboteurs at Yavin:\nAlliance Army Regiment\n"
                    .into()
            ))
        );
        assert_eq!(saboteurs_texts("Yavin", "Mine", &HashMap::new()), None);
    }

    // FUN_0048e940 (notification 0x155): TEXTSTRA 0x7194..0x719a as shipped.
    #[test]
    fn a_resource_change_names_what_was_found_or_used_up() {
        let texts: HashMap<u16, String> = [
            (0x7194, "New Resources on {1:1}"),
            (0x7196, "Resources Depleted on {1:1}"),
            (
                0x7197,
                "Operations on {1:1} have reduced the system energy available.",
            ),
            (
                0x7198,
                "Operations on {1:1} have reduced the number of raw materials on that system.",
            ),
            (
                0x7199,
                "New sources of system energy have been discovered on {1:1}.",
            ),
            (
                0x719a,
                "New sources of raw materials have been discovered on {1:1}.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let say = |code| resource_texts("Sullust", code, &texts);
        assert_eq!(
            say(1),
            Some((
                "Resources Depleted on Sullust".into(),
                "Operations on Sullust have reduced the number of raw materials on that system."
                    .into()
            ))
        );
        assert_eq!(
            say(2).map(|(_, body)| body),
            Some("Operations on Sullust have reduced the system energy available.".into())
        );
        assert_eq!(
            say(3),
            Some((
                "New Resources on Sullust".into(),
                "New sources of raw materials have been discovered on Sullust.".into()
            ))
        );
        assert_eq!(
            say(4).map(|(_, body)| body),
            Some("New sources of system energy have been discovered on Sullust.".into())
        );
        assert_eq!(say(0), None);
        assert_eq!(say(5), None);
    }

    // FUN_00498cb0 (notification 0x148): TEXTSTRA 0x7070 / 0x7071 as
    // shipped; the class reads the new surplus as its first value and the
    // old as its second, as System Joins (FUN_00499760) reads the new side.
    #[test]
    fn near_uprising_warns_the_holder_when_a_garrisoned_system_s_surplus_falls_to_zero() {
        use rebellion_core::dat::Faction;
        let texts: HashMap<u16, String> = [
            (0x7070, "{1:1} Near Uprising"),
            (0x7071, "Unrest has pushed {1:1} close to uprising."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let ord_mantell = rebellion_core::ids::SystemKey::default();
        let say = |holder, viewer_is_alliance, garrisoned, in_uprising, previous, surplus| {
            near_uprising_message(
                ord_mantell,
                "Ord Mantell",
                holder,
                viewer_is_alliance,
                garrisoned,
                in_uprising,
                previous,
                surplus,
                3,
                &texts,
            )
            .map(|m| (m.title.unwrap_or_default(), m.text))
        };
        let warned = Some((
            "Ord Mantell Near Uprising".to_string(),
            "Unrest has pushed Ord Mantell close to uprising.".to_string(),
        ));
        assert_eq!(
            say(Some(Faction::Alliance), true, true, false, 2, 0),
            warned
        );
        // It names its system for Display (A0 uprising-clean/
        // test-day795-umgul-near-uprising: Display enabled).
        assert_eq!(
            near_uprising_message(
                ord_mantell,
                "Ord Mantell",
                Some(Faction::Alliance),
                true,
                true,
                false,
                2,
                0,
                3,
                &texts
            )
            .and_then(|m| m.system),
            Some(ord_mantell)
        );
        assert_eq!(
            say(Some(Faction::Empire), false, true, false, -1, 0),
            warned
        );
        // Only the holder hears it.
        assert_eq!(say(Some(Faction::Alliance), false, true, false, 2, 0), None);
        assert_eq!(say(Some(Faction::Empire), true, true, false, 2, 0), None);
        assert_eq!(say(Some(Faction::Neutral), true, true, false, 2, 0), None);
        assert_eq!(say(None, true, true, false, 2, 0), None);
        // An ungarrisoned system, a revolt, a surplus that is not 0, or one
        // that was already 0 say nothing.
        assert_eq!(say(Some(Faction::Alliance), true, false, false, 2, 0), None);
        assert_eq!(say(Some(Faction::Alliance), true, true, true, 2, 0), None);
        assert_eq!(say(Some(Faction::Alliance), true, true, false, 0, 1), None);
        assert_eq!(say(Some(Faction::Alliance), true, true, false, 0, 0), None);
    }

    // FUN_00499460 (notification 0x14b): TEXTSTRA 0x7030..0x7033 as
    // shipped; the body's {1:4} is the holder's adjective from FUN_0052d920
    // (strings 0x4d70 / 0x4d71).
    #[test]
    fn an_uprising_names_the_holder_s_side_when_it_begins_and_ends() {
        use rebellion_core::dat::Faction;
        let texts: HashMap<u16, String> = [
            (0x7030, "Uprising Begins on {1:1}"),
            (0x7031, "Uprising Ends on {1:1}"),
            (0x7032, "The uprising on {2:1} has ended."),
            (
                0x7033,
                "An uprising has begun on the {1:4} controlled system {2:1}.",
            ),
            (0x4d50, "Alliance"),
            (0x4d51, "Empire"),
            (0x4d60, "Rebel Alliance"),
            (0x4d61, "Galactic Empire"),
            (0x4d70, "Alliance"),
            (0x4d71, "Imperial"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        assert_eq!(
            uprising_texts("Kessel", Some(Faction::Empire), true, &texts),
            Some((
                "Uprising Begins on Kessel".into(),
                "An uprising has begun on the Imperial controlled system Kessel.".into()
            ))
        );
        assert_eq!(
            uprising_texts("Kessel", Some(Faction::Alliance), true, &texts).map(|(_, body)| body),
            Some("An uprising has begun on the Alliance controlled system Kessel.".into())
        );
        assert_eq!(
            uprising_texts("Kessel", Some(Faction::Empire), false, &texts),
            Some((
                "Uprising Ends on Kessel".into(),
                "The uprising on Kessel has ended.".into()
            ))
        );
        // A neutral system has no side to name, and its class stays silent.
        assert_eq!(
            uprising_texts("Kessel", Some(Faction::Neutral), true, &texts),
            None
        );
        assert_eq!(uprising_texts("Kessel", None, true, &texts), None);
        // The provider's other kinds: 1 the name, 2 the full name.
        let side = side_parameter(false, &texts);
        assert_eq!(side.text(1), Some("Empire"));
        assert_eq!(side.text(2), Some("Galactic Empire"));
        assert_eq!(side.text(4), Some("Imperial"));
    }

    // FUN_0048e940 (notification 0x154, then 2): TEXTSTRA 0x7190..0x7193 and
    // the unit line 0x719b as shipped.
    #[test]
    fn a_disaster_lists_what_it_destroyed_and_says_nothing_when_nothing_was_lost() {
        let texts: HashMap<u16, String> = [
            (0x7190, "Natural Disaster on {1:1}"),
            (0x7191, "There has been a natural disaster on {1:1} which has destroyed resources there."),
            (0x7192, "There has been a natural disaster on {1:1} which has destroyed the following units:"),
            (0x7193, "There has been a natural disaster on {1:1} which has destroyed facilities and resources.  The following units were lost:"),
            (0x719b, "\n{1:1}"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let mine = vec!["Mine".to_string(), "Shipyard".to_string()];
        assert_eq!(
            disaster_texts("Bothawui", true, &[], &texts),
            Some((
                "Natural Disaster on Bothawui".into(),
                "There has been a natural disaster on Bothawui which has destroyed resources there."
                    .into()
            ))
        );
        assert_eq!(
            disaster_texts("Bothawui", false, &mine, &texts).map(|(_, body)| body),
            Some(
                "There has been a natural disaster on Bothawui which has destroyed the following units:\nMine\nShipyard"
                    .into()
            )
        );
        assert_eq!(
            disaster_texts("Bothawui", true, &mine[..1], &texts).map(|(_, body)| body),
            Some(
                "There has been a natural disaster on Bothawui which has destroyed facilities and resources.  The following units were lost:\nMine"
                    .into()
            )
        );
        assert_eq!(disaster_texts("Bothawui", false, &[], &texts), None);
    }

    // FUN_00499130 (notification 0x145): TEXTSTRA 0x7060..0x7067 as
    // shipped; {1:1} is the system's name.
    #[test]
    fn smuggling_speaks_when_it_begins_or_ends_by_whose_system_it_is() {
        use rebellion_core::dat::Faction;
        let texts: HashMap<u16, String> = [
            (0x7060, "Smuggling Losses"),
            (0x7061, "Smuggling Losses End"),
            (0x7062, "Smuggling Benefits"),
            (0x7063, "Smuggling Benefits End"),
            (0x7064, "Smugglers begin on {1:1}."),
            (0x7065, "Smuggling losses end on {1:1}."),
            (0x7066, "Smugglers from {1:1} help us."),
            (0x7067, "Smugglers from {1:1} withdraw."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let say = |holder, viewer_is_alliance, previous, percent| {
            smuggling_message(
                "Ord Mantell",
                holder,
                viewer_is_alliance,
                previous,
                percent,
                9,
                &texts,
            )
            .map(|m| (m.title.unwrap_or_default(), m.text))
        };
        // Begins on the viewer's own system: losses.
        assert_eq!(
            say(Some(Faction::Alliance), true, 0, 20),
            Some((
                "Smuggling Losses".into(),
                "Smugglers begin on Ord Mantell.".into()
            ))
        );
        // Begins on the other side's: benefits.
        assert_eq!(
            say(Some(Faction::Alliance), false, 0, 20),
            Some((
                "Smuggling Benefits".into(),
                "Smugglers from Ord Mantell help us.".into()
            ))
        );
        // Ends: an Alliance system speaks when it was at least 0.
        assert_eq!(
            say(Some(Faction::Alliance), true, 20, 0).map(|m| m.0),
            Some("Smuggling Losses End".into())
        );
        assert_eq!(say(Some(Faction::Alliance), true, -20, 0), None);
        // An Empire system speaks when it was below 1.
        assert_eq!(
            say(Some(Faction::Empire), true, -20, 0).map(|m| m.0),
            Some("Smuggling Benefits End".into())
        );
        assert_eq!(say(Some(Faction::Empire), false, 20, 0), None);
        // The boundary: an Empire system that was at 1 says nothing.
        assert_eq!(say(Some(Faction::Empire), true, 1, 0), None);
        assert_eq!(
            say(Some(Faction::Empire), false, 0, -20).map(|m| m.0),
            Some("Smuggling Losses".into())
        );
        // A change between two non-zero values, or a neutral system, says
        // nothing.
        assert_eq!(say(Some(Faction::Alliance), true, 10, 20), None);
        assert_eq!(say(Some(Faction::Neutral), true, 0, 20), None);
        assert_eq!(say(None, true, 0, 20), None);
        let message =
            smuggling_message("Ord Mantell", Some(Faction::Empire), true, 0, 5, 9, &texts).unwrap();
        assert_eq!(
            message.rail,
            Some(crate::message_log::MessageRail::PopularSupport)
        );
        assert_eq!(message.audience, RailAudience::Alliance);
        // Its background 0x3ec (STRATEGY 1004), as A0
        // alliance-game2/smuggling-benefits shows.
        assert_eq!(
            message.picture,
            Some(MessagePicture {
                background: 0x3ec,
                foreground: None
            })
        );
    }

    fn discovery_texts() -> HashMap<u16, String> {
        HashMap::from([
            (0x7178, "Future Jedi Discovered".to_owned()),
            (0x7179, "I have detected that {1:1} has the ability to use the Force.  We should consider allowing me to conduct training in the way of the Force.".to_owned()),
            (0x717a, "I have detected that {1:1} has the ability to use the Force.  Once I reach the rank of Jedi Knight, I should conduct training in the use of the Force.".to_owned()),
            (0x71d8, "Leia Uses Force".to_owned()),
            (0x71d9, "My heritage as a member of the Skywalker family has given me the ability to use the Force, as it has my brother and father.".to_owned()),
        ])
    }

    fn discovery_world(
        teacher_force: u16,
    ) -> (GameWorld, CharacterKey, CharacterKey, CharacterKey) {
        use rebellion_core::world::{Character, GnprtbEntry, GnprtbParams};
        let mut world = GameWorld {
            gnprtb: GnprtbParams::new(vec![GnprtbEntry {
                parameter_id: 2581,
                development: 100,
                alliance_sp_easy: 100,
                alliance_sp_medium: 100,
                alliance_sp_hard: 100,
                empire_sp_easy: 100,
                empire_sp_medium: 100,
                empire_sp_hard: 100,
                multiplayer: 100,
            }]),
            ..GameWorld::default()
        };
        let vader = world.characters.insert(Character {
            dat_id: DatId::new(0x281),
            name: "Darth Vader".into(),
            is_empire: true,
            is_major: true,
            is_jedi_trainer: true,
            force_base: teacher_force,
            ..Character::default()
        });
        let klev = world.characters.insert(Character {
            dat_id: DatId::new(0x3a0),
            name: "Klev".into(),
            is_empire: true,
            ..Character::default()
        });
        let leia = world.characters.insert(Character {
            dat_id: DatId::new(0x241),
            name: "Leia Organa".into(),
            is_alliance: true,
            is_major: true,
            ..Character::default()
        });
        (world, vader, klev, leia)
    }

    #[test]
    fn luke_s_dagobah_messages_go_to_the_alliance_only() {
        // FUN_0048d190 (0x221): 0x71b8/0x71b9 on picture 0x421; FUN_0048d0f0
        // (0x210): 0x71ba/0x71bb on 0x412 with Luke's portrait; both for
        // the Alliance view (+0x20 == 1).
        let texts = HashMap::from([
            (0x71b8, "Luke Goes to Dagobah".to_owned()),
            (
                0x71b9,
                "Luke has been sent to Dagobah to be trained by Yoda.".to_owned(),
            ),
            (0x71ba, "Luke Leaves Dagobah".to_owned()),
            (0x71bb, "I have finished my training with Yoda.".to_owned()),
        ]);
        let goes = luke_goes_to_dagobah(4, &texts).expect("a message");
        // Its class is kind 8 (vtable +0x10 0x48ad30): Display grey.
        assert!(goes.plain);
        assert_eq!(goes.title.as_deref(), Some("Luke Goes to Dagobah"));
        assert_eq!(goes.audience, RailAudience::Alliance);
        assert_eq!(goes.picture.map(|p| p.background), Some(0x421));
        let mut world = GameWorld::default();
        let luke = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(0x242),
            name: "Luke Skywalker".into(),
            is_alliance: true,
            is_major: true,
            ..Default::default()
        });
        let leaves = luke_leaves_dagobah(&world, luke, 9, &texts).expect("a message");
        // Its class is kind 8 (vtable +0x10 0x48ad30): Display grey.
        assert!(leaves.plain);
        assert_eq!(leaves.title.as_deref(), Some("Luke Leaves Dagobah"));
        assert_eq!(leaves.text, "I have finished my training with Yoda.");
        assert_eq!(leaves.audience, RailAudience::Alliance);
        let picture = leaves.picture.expect("a picture");
        assert_eq!(picture.background, 0x412);
        assert!(picture.foreground.is_some());
        assert_eq!(
            picture.foreground,
            character_portrait(DatId::new(0x242), true)
        );
    }

    #[test]
    fn a_discovery_tells_the_trainers_side_what_it_found() {
        // FUN_0048f1e0: 0x7178 with the trainer's portrait on its side's
        // background (0x413 for the Empire), the found character as {1:1};
        // 0x7179 at Force GNPRTB 2581 (100) or more (FUN_004ed310), shown
        // only to the trainer's side (FUN_004edc80).
        let (world, vader, klev, _) = discovery_world(120);
        let message =
            force_user_discovered(&world, vader, klev, 9, &discovery_texts()).expect("a message");
        assert_eq!(message.title.as_deref(), Some("Future Jedi Discovered"));
        assert_eq!(
            message.text,
            "I have detected that Klev has the ability to use the Force.  We should consider allowing me to conduct training in the way of the Force."
        );
        assert_eq!(message.audience, RailAudience::Empire);
        let picture = message.picture.expect("a picture");
        assert_eq!(picture.background, 0x413);
        assert_eq!(
            picture.foreground,
            character_portrait(DatId::new(0x281), true)
        );
        assert!(picture.foreground.is_some());
        // At exactly 100 FUN_0053eb90 (2581 <= Force) holds.
        let (world, vader, klev, _) = discovery_world(100);
        let message = force_user_discovered(&world, vader, klev, 9, &discovery_texts()).unwrap();
        assert!(message.text.contains("We should consider allowing me"));
        // Class 0x0065b520's slot +0x30 is FUN_006158b0: never expired.
        assert!(!message.expired(5_000, &|_, _| true));
        // Kind 3 without an object: Display lit, its press going nowhere
        // (FUN_004697b0, FUN_00467f10; A0 research-display/08).
        assert!(message.unplaced_target && message.system.is_none());
        // Below 100: "Once I reach the rank of Jedi Knight".
        let (world, vader, klev, _) = discovery_world(99);
        let message = force_user_discovered(&world, vader, klev, 9, &discovery_texts()).unwrap();
        assert!(message
            .text
            .contains("Once I reach the rank of Jedi Knight"));
    }

    #[test]
    fn luke_after_dagobah_speaks_with_the_jedi_knights_portrait() {
        // FUN_004c5000 asks the trainer's vtable +0x30; Luke's
        // (FUN_0056f550) is 0x850 after Dagobah, STRATEGY 6224, as A0
        // future-jedi-alliance/01 (day 607) shows him finding Jan Dodonna.
        let (mut world, _, _, _) = discovery_world(80);
        let luke = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(0x242),
            name: "Luke Skywalker".into(),
            is_alliance: true,
            is_major: true,
            is_jedi_trainer: true,
            force_base: 80,
            dagobah_completed: true,
            ..Default::default()
        });
        let dodonna = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(0x340),
            name: "Jan Dodonna".into(),
            is_alliance: true,
            ..Default::default()
        });
        let message = force_user_discovered(&world, luke, dodonna, 9, &discovery_texts()).unwrap();
        assert_eq!(message.picture.unwrap().foreground, Some(6224));
        world.characters[luke].dagobah_completed = false;
        let message = force_user_discovered(&world, luke, dodonna, 9, &discovery_texts()).unwrap();
        assert_eq!(message.picture.unwrap().foreground, Some(6210));
    }

    #[test]
    fn leia_found_uses_the_force_in_her_own_words() {
        // FUN_0048f1e0: 0x31000241 takes 0x71d8 / 0x71d9 and her portrait.
        let (mut world, _, _, leia) = discovery_world(80);
        let luke = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(0x242),
            name: "Luke Skywalker".into(),
            is_alliance: true,
            is_major: true,
            is_jedi_trainer: true,
            force_base: 80,
            ..Default::default()
        });
        let message = force_user_discovered(&world, luke, leia, 9, &discovery_texts()).unwrap();
        assert_eq!(message.title.as_deref(), Some("Leia Uses Force"));
        assert!(message.text.starts_with("My heritage as a member"));
        assert_eq!(message.audience, RailAudience::Alliance);
        let picture = message.picture.unwrap();
        assert_eq!(picture.background, 0x412);
        assert_eq!(
            picture.foreground,
            character_portrait(DatId::new(0x241), true)
        );
    }

    #[test]
    fn story_texts_come_from_the_players_message_texts_with_names_filled() {
        // FUN_0048ed80: Force Growth fills 0x7180 / 0x7181 with the
        // character's name; FUN_0048d190: 0x71b8 / 0x71b9 take none.
        let texts = HashMap::from([
            (0x7180, "{1:1} Force Growth".to_owned()),
            (0x7181, "New insights.  My ranking is {1:7}.".to_owned()),
            (0x71b8, "Luke Goes to Dagobah".to_owned()),
            (0x71b9, "Luke has been sent to Dagobah.".to_owned()),
        ]);
        let luke = MessageParameter::Character {
            name: "Luke Skywalker",
            force_ranking: "Trainee",
        };
        assert_eq!(
            story_text(StoryClass::ForceGrowth, &texts, &[luke]),
            Some((
                "Luke Skywalker Force Growth".to_owned(),
                "New insights.  My ranking is Trainee.".to_owned()
            ))
        );
        assert_eq!(
            story_text(StoryClass::LukeGoesToDagobah, &texts, &[]).map(|(title, _)| title),
            Some("Luke Goes to Dagobah".to_owned())
        );
        // No texts (no TEXTSTRA.DLL): none.
        assert_eq!(
            story_text(StoryClass::LukeGoesToDagobah, &HashMap::new(), &[]),
            None
        );
    }

    #[test]
    fn a_substitution_takes_its_parameters_property_of_its_kind() {
        // TEXTSTRA 0x7181: the same character as name (kind 1) and as Force
        // ranking (kind 7); an unknown kind or parameter fills nothing.
        let leia = MessageParameter::Character {
            name: "Leia",
            force_ranking: "Novice",
        };
        assert_eq!(
            fill_message_text("{1:1} is a {1:7}.", &[leia]),
            "Leia is a Novice."
        );
        assert_eq!(fill_message_text("{1:4}|{2:1}", &[leia]), "|");
        assert_eq!(fill_message_text("odd {brace", &[]), "odd {brace");
        assert_eq!(fill_message_text("keep {x}", &[]), "keep {x}");
    }

    #[test]
    fn a_characters_story_portrait_is_its_picture_plus_0x1000() {
        // FUN_004c5000: (+0x30 & 0xfff) + 0x1000. Luke's picture is 0x842
        // (GOKRES 2114), so his portrait is STRATEGY 0x1842 = 6210; the
        // minor characters 832.. and 896.. land on 6720.. and 6784..
        assert_eq!(character_portrait(DatId::new(578), true), Some(6210));
        assert_eq!(character_portrait(DatId::new(592), true), Some(6224));
        assert_eq!(character_portrait(DatId::new(832), false), Some(6720));
        assert_eq!(character_portrait(DatId::new(923), false), Some(6811));
        assert_eq!(character_portrait(DatId::new(700), false), None);
    }

    #[test]
    fn each_class_carries_its_recovered_texts_and_picture() {
        // FUN_0048d190, FUN_0048ed80, FUN_0048f1e0 (Leia), FUN_00490340
        // case 5: titles, bodies and backgrounds; the side's background is
        // (side != 1) + 0x412.
        let luke = Some((DatId::new(578), true));
        let leia = Some((DatId::new(577), true));
        let expect = |class: StoryClass, side, subject, ids, background, foreground| {
            assert_eq!(class.text_ids(), ids, "{class:?}");
            assert_eq!(
                class.picture(side, subject),
                MessagePicture {
                    background,
                    foreground
                },
                "{class:?}"
            );
        };
        use CockpitFaction::{Alliance, Empire};
        expect(
            StoryClass::LukeGoesToDagobah,
            Empire,
            luke,
            (0x71b8, 0x71b9),
            1057,
            None,
        );
        expect(
            StoryClass::ForceGrowth,
            Alliance,
            luke,
            (0x7180, 0x7181),
            1042,
            Some(6210),
        );
        expect(
            StoryClass::ForceGrowth,
            Empire,
            luke,
            (0x7180, 0x7181),
            1043,
            Some(6210),
        );
        expect(
            StoryClass::LeiaUsesForce,
            Alliance,
            leia,
            (0x71d8, 0x71d9),
            1042,
            Some(6209),
        );
        expect(
            StoryClass::JabbaCaptures,
            Alliance,
            None,
            (0x7156, 0x7157),
            1065,
            None,
        );
    }

    #[test]
    fn a_force_change_between_two_nonzero_levels_posts_force_growth_to_the_characters_side() {
        // FUN_0048ed80 on notification 0x1e1 (FUN_004f1e00): old and new
        // Force both above 0, for the reader of the character's own side;
        // a minor character speaks as 0x15. A0 2026-11-16-edited-saves/x-60
        // (Alliance, after a Jedi Training): "Jan Dodonna Force Growth" over
        // "... My ranking is Trainee.", Dodonna's portrait on 0x412.
        let mut world = GameWorld::default();
        let dodonna = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(0x3a00_0300),
            name: "Jan Dodonna".into(),
            is_alliance: true,
            force_base: 10,
            force_training: 15,
            ..Default::default()
        });
        let texts = HashMap::from([
            (0x7180, "{1:1} Force Growth".to_owned()),
            (0x7181, "New insights.  My ranking is {1:7}.".to_owned()),
        ]);
        let grown = force_growth_message(&world, dodonna, 10, 25, 7, &texts).expect("posted");
        assert_eq!(grown.title.as_deref(), Some("Jan Dodonna Force Growth"));
        assert_eq!(grown.text, "New insights.  My ranking is Trainee.");
        assert_eq!(grown.tick, 7);
        assert_eq!(grown.rail, Some(STORY_RAIL));
        assert_eq!(grown.audience, RailAudience::Alliance);
        assert_eq!(grown.advisor_event, [0x15, 0x15]);
        // FUN_0048ed80: +0x30 0x47c for side 1, 0x47d for side 2.
        assert_eq!(
            grown.sounds,
            MessageSounds::force_growth(true, world.characters[dodonna].dat_id.index(), false)
        );
        assert_eq!(
            grown.picture,
            Some(MessagePicture {
                background: 0x412,
                foreground: character_portrait_of(&world.characters[dodonna]),
            })
        );
        for (old, new) in [(0, 25), (10, 0), (25, 25)] {
            assert!(
                force_growth_message(&world, dodonna, old, new, 7, &texts).is_none(),
                "{old} -> {new}"
            );
        }
        // An Imperial character's growth is the Empire's, on 0x413.
        world.characters[dodonna].is_alliance = false;
        world.characters[dodonna].is_empire = true;
        let imperial = force_growth_message(&world, dodonna, 10, 25, 7, &texts).expect("posted");
        assert_eq!(imperial.audience, RailAudience::Empire);
        assert_eq!(
            imperial.picture.map(|picture| picture.background),
            Some(0x413)
        );
        assert_eq!(
            imperial.sounds,
            MessageSounds::force_growth(false, world.characters[dodonna].dat_id.index(), false)
        );
        assert_ne!(imperial.sounds, grown.sounds);
        // A major character keeps its speaker event (Luke 0x16).
        let luke = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(578),
            name: "Luke Skywalker".into(),
            is_major: true,
            is_alliance: true,
            ..Default::default()
        });
        let luke_grown = force_growth_message(&world, luke, 80, 81, 7, &texts).expect("posted");
        assert_eq!(luke_grown.advisor_event, [0x16, 0x16]);
    }

    #[test]
    fn port_story_events_map_to_their_original_classes_where_they_mean_the_same() {
        // ghidra/notes/message-index-rows.md: 0x221 and 0x1e1 share the
        // original's ids; the port's 0x363 is gone with jedi.rs (Leia's
        // discovery is the trainer's 0x362); the port's 0x387 is gone (save
        // v77), and the Final Battle
        // (0x220) and the gates have no class.
        let (mut world, character) = (GameWorld::default(), CharacterKey::default());
        let capture = [EventAction::CaptureCharacter {
            character,
            captor_faction: rebellion_core::dat::Faction::Empire,
        }];
        assert_eq!(story_class(0x221), Some(StoryClass::LukeGoesToDagobah));
        assert_eq!(story_class(0x1e1), Some(StoryClass::ForceGrowth));
        for unmapped in [0x220, 0x200, 0x212, 0x362, 0x363, 0x387, 0x399] {
            assert_eq!(story_class(unmapped), None, "{unmapped:#x}");
        }

        // The subject is the character the actions name, else Luke for
        // Force Growth.
        assert_eq!(
            story_subject(&world, StoryClass::JabbaCaptures, &capture),
            Some(character)
        );
        assert_eq!(story_subject(&world, StoryClass::ForceGrowth, &[]), None);
        let luke = world.characters.insert(rebellion_core::world::Character {
            name: "Luke Skywalker".into(),
            ..Default::default()
        });
        assert_eq!(
            story_subject(&world, StoryClass::ForceGrowth, &[]),
            Some(luke)
        );
        assert_eq!(story_subject(&world, StoryClass::LeiaUsesForce, &[]), None);
    }

    #[test]
    fn a_story_event_posts_its_classes_message_or_keeps_the_port_text() {
        // The Force Growth class (0x1e1): TEXTSTRA 0x7180 / 0x7181 over the
        // side's background with the subject's portrait, filed under bit
        // 0x10.
        let mut world = GameWorld::default();
        let leia = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(577),
            name: "Leia Organa".into(),
            is_major: true,
            ..Default::default()
        });
        let texts = HashMap::from([
            (0x7180, "Force Growth".to_owned()),
            (0x7181, "The Force grows stronger.".to_owned()),
        ]);
        let actions = [EventAction::CaptureCharacter {
            character: leia,
            captor_faction: rebellion_core::dat::Faction::Empire,
        }];
        let message = story_message(
            &world,
            0x1e1,
            &actions,
            "port text".into(),
            40,
            CockpitFaction::Empire,
            &texts,
            MessageCategory::Event,
        );
        assert_eq!(message.title.as_deref(), Some("Force Growth"));
        assert_eq!(message.text, "The Force grows stronger.");
        assert_eq!(
            message.picture,
            Some(MessagePicture {
                background: 1043,
                foreground: Some(6209)
            })
        );
        assert_eq!(message.rail, Some(STORY_RAIL));

        let gate = story_message(
            &world,
            0x399,
            &[],
            "port text".into(),
            40,
            CockpitFaction::Empire,
            &texts,
            MessageCategory::Event,
        );
        assert_eq!(
            (gate.text.as_str(), gate.title, gate.picture),
            ("port text", None, None)
        );
        assert_eq!(gate.rail, Some(STORY_RAIL));

        // Luke after Dagobah grows in the Force under the Jedi Knight's
        // portrait, STRATEGY 6224 (FUN_004c5000 -> FUN_0056f550; A0
        // alliance-game2/luke-force-growth, day 643).
        let luke = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(578),
            name: "Luke Skywalker".into(),
            is_major: true,
            dagobah_completed: true,
            ..Default::default()
        });
        let grown = story_message(
            &world,
            0x1e1,
            &[EventAction::CaptureCharacter {
                character: luke,
                captor_faction: rebellion_core::dat::Faction::Empire,
            }],
            "port text".into(),
            40,
            CockpitFaction::Alliance,
            &texts,
            MessageCategory::Event,
        );
        assert_eq!(
            grown.picture.and_then(|picture| picture.foreground),
            Some(6224)
        );
    }

    /// TEXTSTRA 0x71a0..0x71b1, the encounter class's texts.
    fn encounter_texts() -> HashMap<u16, String> {
        [
            (0x71a0, "Luke Discovers His Heritage"),
            (0x71a1, "Luke has learned that Vader is his father.  "),
            (
                0x71a2,
                "Luke has been captured by Vader and taken to the Emperor.  ",
            ),
            (0x71a3, "Luke has been captured by Vader.  "),
            (0x71a4, "Luke was injured during the battle.  "),
            (0x71a5, "Luke escaped capture after the battle."),
            (0x71a6, "Darth Vader was captured by Luke."),
            (0x71a7, "Vader was injured during the battle."),
            (0x71a8, "{1:1} Confronts {2:1}"),
            (0x71a9, "{1:1} has fought {2:1}.  "),
            (0x71aa, "{1:1} was captured.  "),
            (0x71ab, "{1:1} was injured.  "),
            (0x71ac, "{1:1} was captured."),
            (0x71ad, "{1:1} was injured."),
            (0x71ae, "Both combatants escaped uninjured."),
            (0x71b0, "{1:1} Detects Enemy"),
            (
                0x71b1,
                "{1:1} has detected {2:1} because of a disturbance in the Force.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect()
    }

    fn encounter_cast(world: &mut GameWorld) -> [CharacterKey; 5] {
        let mut add = |raw: u32, name: &str, is_alliance: bool, is_major: bool| {
            world.characters.insert(rebellion_core::world::Character {
                dat_id: DatId::new(raw),
                name: name.into(),
                is_alliance,
                is_empire: !is_alliance,
                is_major,
                ..Default::default()
            })
        };
        [
            add(0x242, "Luke Skywalker", true, true),
            add(0x241, "Leia Organa", true, true),
            add(0x281, "Darth Vader", false, true),
            add(0x280, "Emperor Palpatine", false, true),
            add(0x340, "Bria Tharen", true, false),
        ]
    }

    fn met(
        member: CharacterKey,
        defender: CharacterKey,
    ) -> Vec<rebellion_core::missions::MissionEffect> {
        use rebellion_core::missions::MissionEffect;
        vec![
            MissionEffect::EncounterBegan {
                member,
                defender,
                day: 3,
            },
            MissionEffect::EncounterEnded {
                member,
                partner: defender,
            },
        ]
    }

    #[test]
    fn luke_learning_his_heritage_from_vader_posts_the_heritage_message_to_both_sides() {
        // FUN_0048d7f0: bit 0 (0x211) and the Luke-Vader pair build
        // FUN_0048dc50: 0x71a0 / 0x71a1, then Luke escaped (0x71a5) with
        // both free and uninjured, on background 0x422.
        let mut world = GameWorld::default();
        let [luke, _, vader, _, _] = encounter_cast(&mut world);
        let mut effects = met(luke, vader);
        effects.push(rebellion_core::missions::MissionEffect::HeritageLearned { character: luke });

        let messages = EncounterNotes::gather(&world, &effects).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            7,
            &encounter_texts(),
        );

        assert_eq!(messages.len(), 1);
        let message = &messages[0];
        assert_eq!(
            message.title.as_deref(),
            Some("Luke Discovers His Heritage")
        );
        assert_eq!(
            message.text,
            "Luke has learned that Vader is his father.  Luke escaped capture after the battle."
        );
        assert_eq!(message.audience, RailAudience::Both);
        assert_eq!(message.picture.expect("a picture").background, 0x422);
        assert_eq!(message.tick, 7);
    }

    #[test]
    fn a_captive_luke_on_vader_s_mission_to_the_emperor_is_taken_to_him() {
        // FUN_0048dc50 (0x0048dda0..0x0048de28): Luke and Vader hold the
        // same mission key (+0x68) whose target container (+0x74) is the
        // Emperor's container ([Emperor + 0x1c]): 0x71a2 for 0x71a3. The
        // Final Battle's DarthToEmperor Move order is one.
        use rebellion_core::missions::{
            MissionFaction, MissionKind, MissionMember, MissionRequest, MissionState,
        };
        let mut world = GameWorld::default();
        let [luke, leia, vader, emperor, _] = encounter_cast(&mut world);
        let mut place = |name: &str| {
            world.systems.insert(rebellion_core::world::System {
                dat_id: DatId::new(0x9000_0001),
                name: name.into(),
                exploration_status: rebellion_core::dat::ExplorationStatus::Explored,
                popularity_alliance: 0.5,
                popularity_empire: 0.5,
                is_populated: true,
                ..Default::default()
            })
        };
        let (coruscant, elsewhere) = (place("Coruscant"), place("Yavin"));
        world.characters[emperor].current_system = Some(coruscant);
        world.characters[luke].is_captive = true;
        let mut effects = met(luke, vader);
        effects.push(rebellion_core::missions::MissionEffect::HeritageLearned { character: luke });
        let texts = encounter_texts();
        let line = |missions: &MissionState, world: &GameWorld| {
            EncounterNotes::gather(world, &effects).messages(world, missions, 0, &texts)[0]
                .text
                .clone()
        };
        let mut missions = MissionState::new();
        let order = |missions: &mut MissionState, team: Vec<MissionMember>, to| {
            missions.dispatch(MissionRequest {
                kind: MissionKind::Move,
                faction: MissionFaction::Empire,
                team,
                decoys: Vec::new(),
                target_system: to,
                target_character: None,
                target_object: None,
                tick: 0,
            });
        };
        let both = vec![
            MissionMember::Character(vader),
            MissionMember::Character(luke),
        ];
        // Elsewhere, without Luke or without Vader: captured only.
        order(&mut missions, both.clone(), elsewhere);
        order(
            &mut missions,
            vec![MissionMember::Character(vader)],
            coruscant,
        );
        order(
            &mut missions,
            vec![
                MissionMember::Character(luke),
                MissionMember::Character(leia),
            ],
            coruscant,
        );
        assert!(line(&missions, &world).contains("Luke has been captured by Vader.  "));
        // To the Emperor's place with both aboard: taken to the Emperor.
        order(&mut missions, both, coruscant);
        assert!(line(&missions, &world)
            .contains("Luke has been captured by Vader and taken to the Emperor.  "));
        // An Emperor in an abode: the mission's abode is his container.
        let palace = world.abodes.insert(rebellion_core::world::Abode {
            dat_id: DatId::new(0x481),
            name: "Palace".into(),
            side: rebellion_core::dat::Faction::Neutral,
            special_forces: Vec::new(),
        });
        let lair = world.abodes.insert(rebellion_core::world::Abode {
            dat_id: DatId::new(0x482),
            name: "Lair".into(),
            side: rebellion_core::dat::Faction::Neutral,
            special_forces: Vec::new(),
        });
        world.characters[emperor].current_system = None;
        world.characters[emperor].current_abode = Some(palace);
        let mut abode_missions = MissionState::new();
        order(
            &mut abode_missions,
            vec![
                MissionMember::Character(vader),
                MissionMember::Character(luke),
            ],
            coruscant,
        );
        let id = abode_missions.missions()[0].id;
        abode_missions.aim_at_abode(id, lair);
        assert!(line(&abode_missions, &world).contains("Luke has been captured by Vader.  "));
        abode_missions.aim_at_abode(id, palace);
        assert!(line(&abode_missions, &world)
            .contains("Luke has been captured by Vader and taken to the Emperor.  "));
        // A dead Emperor takes no one.
        world.characters[emperor].is_killed = true;
        assert!(line(&missions, &world).contains("Luke has been captured by Vader.  "));
    }

    #[test]
    fn the_heritage_message_tells_luke_s_capture_and_vader_s_injury() {
        // FUN_0048dc50: Luke captive (+0xac bit 0) -> 0x71a3; Vader injured
        // (+0x94) -> 0x71a7; an injured, free Luke -> 0x71a4 and no escape.
        let mut world = GameWorld::default();
        let [luke, _, vader, _, _] = encounter_cast(&mut world);
        world.characters[luke].is_captive = true;
        world.characters[vader].injury = 20;
        let mut effects = met(luke, vader);
        effects.push(rebellion_core::missions::MissionEffect::HeritageLearned { character: luke });
        let texts = encounter_texts();

        let captured = EncounterNotes::gather(&world, &effects).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            0,
            &texts,
        );
        assert_eq!(
            captured[0].text,
            "Luke has learned that Vader is his father.  Luke has been captured by Vader.  \
             Vader was injured during the battle."
        );

        world.characters[luke].is_captive = false;
        world.characters[luke].injury = 5;
        world.characters[vader].injury = 0;
        world.characters[vader].is_captive = true;
        let injured = EncounterNotes::gather(&world, &effects).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            0,
            &texts,
        );
        assert_eq!(
            injured[0].text,
            "Luke has learned that Vader is his father.  Luke was injured during the battle.  \
             Darth Vader was captured by Luke."
        );
    }

    #[test]
    fn a_jedi_pair_without_the_heritage_bit_posts_the_confrontation() {
        // FUN_0048df20: 0x71a8 / 0x71a9 naming the Alliance and the Empire
        // character, a line per captive or injured one, else 0x71ae.
        let mut world = GameWorld::default();
        let [luke, _, vader, _, _] = encounter_cast(&mut world);
        let texts = encounter_texts();

        let calm = EncounterNotes::gather(&world, &met(luke, vader)).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            0,
            &texts,
        );
        assert_eq!(calm.len(), 1);
        assert_eq!(
            calm[0].title.as_deref(),
            Some("Luke Skywalker Confronts Darth Vader")
        );
        assert_eq!(
            calm[0].text,
            "Luke Skywalker has fought Darth Vader.  Both combatants escaped uninjured."
        );
        assert_eq!(calm[0].audience, RailAudience::Both);

        world.characters[luke].injury = 9;
        world.characters[vader].is_captive = true;
        // The member's order does not matter: each side files its own.
        let hurt = EncounterNotes::gather(&world, &met(vader, luke)).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            0,
            &texts,
        );
        assert_eq!(
            hurt[0].text,
            "Luke Skywalker has fought Darth Vader.  Luke Skywalker was injured.  \
             Darth Vader was captured."
        );
    }

    #[test]
    fn the_confrontation_background_follows_the_pair_and_luke_s_dagobah() {
        // FUN_0048df20: 0x41f / 0x420 for a non-Luke Alliance character
        // (Vader or not); Luke 0x423 / 0x425, or 0x424 / 0x426 once +0xb0
        // bit 8 (DagobahCompleted) is set.
        let mut world = GameWorld::default();
        let [luke, leia, vader, emperor, _] = encounter_cast(&mut world);
        let texts = encounter_texts();
        let background = |world: &GameWorld, a, e| {
            EncounterNotes::gather(world, &met(a, e)).messages(
                world,
                &rebellion_core::missions::MissionState::new(),
                0,
                &texts,
            )[0]
            .picture
            .expect("a picture")
            .background
        };
        assert_eq!(background(&world, leia, vader), 0x41f);
        assert_eq!(background(&world, leia, emperor), 0x420);
        assert_eq!(background(&world, luke, vader), 0x423);
        assert_eq!(background(&world, luke, emperor), 0x425);
        world.characters[luke].dagobah_completed = true;
        assert_eq!(background(&world, luke, vader), 0x424);
        assert_eq!(background(&world, luke, emperor), 0x426);
    }

    #[test]
    fn any_other_pair_posts_force_user_detects_enemy_to_each_side() {
        // FUN_0048e1d0: each side's own character, on (side != 1) + 0x412
        // with its portrait, has detected the other (0x71b0 / 0x71b1).
        let mut world = GameWorld::default();
        let [_, _, vader, _, minor] = encounter_cast(&mut world);

        let messages = EncounterNotes::gather(&world, &met(minor, vader)).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            0,
            &encounter_texts(),
        );

        assert_eq!(messages.len(), 2);
        let alliance = &messages[0];
        assert_eq!(alliance.audience, RailAudience::Alliance);
        assert_eq!(alliance.title.as_deref(), Some("Bria Tharen Detects Enemy"));
        assert_eq!(
            alliance.text,
            "Bria Tharen has detected Darth Vader because of a disturbance in the Force."
        );
        let picture = alliance.picture.expect("a picture");
        assert_eq!(picture.background, 0x412);
        assert_eq!(
            picture.foreground,
            character_portrait(DatId::new(0x340), false)
        );
        let empire = &messages[1];
        assert_eq!(empire.audience, RailAudience::Empire);
        assert_eq!(empire.title.as_deref(), Some("Darth Vader Detects Enemy"));
        let picture = empire.picture.expect("a picture");
        assert_eq!(picture.background, 0x413);
        assert_eq!(
            picture.foreground,
            character_portrait(DatId::new(0x281), true)
        );
    }

    #[test]
    fn an_encounter_begun_without_a_confrontation_still_posts() {
        // The keys' setter notifies 0x360 when Force detection sets them
        // (FUN_0055ff60), so a decoy's encounter posts on the day it
        // begins.
        let mut world = GameWorld::default();
        let [luke, _, vader, _, minor] = encounter_cast(&mut world);
        let texts = encounter_texts();
        let begun = |member, defender| {
            [rebellion_core::missions::MissionEffect::EncounterBegan {
                member,
                defender,
                day: 3,
            }]
        };
        let detected = EncounterNotes::gather(&world, &begun(minor, vader)).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            0,
            &texts,
        );
        assert_eq!(detected.len(), 2);
        let confronted = EncounterNotes::gather(&world, &begun(luke, vader)).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            0,
            &texts,
        );
        assert_eq!(
            confronted[0].title.as_deref(),
            Some("Luke Skywalker Confronts Darth Vader")
        );
        // And the confrontation's clearing (FUN_00560200) notifies alone on
        // a later day.
        let ended = [rebellion_core::missions::MissionEffect::EncounterEnded {
            member: luke,
            partner: vader,
        }];
        let later = EncounterNotes::gather(&world, &ended).messages(
            &world,
            &rebellion_core::missions::MissionState::new(),
            0,
            &texts,
        );
        assert_eq!(later.len(), 1);
    }

    #[test]
    fn the_final_battle_message_tells_luke_s_fate() {
        // FUN_0048e3c0: 0x71e0, then 0x71e1 with Luke free or 0x71e2 with
        // him captured (+0xac bit 0); background 0x428 once DagobahCompleted
        // (+0xb0 bit 8) is set, else 0x427.
        let mut world = GameWorld::default();
        let [luke, ..] = encounter_cast(&mut world);
        let texts: HashMap<u16, String> = [
            (0x71e0, "The Final Battle"),
            (0x71e1, "Luke confronted and overcame the Emperor."),
            (0x71e2, "The Emperor confronted Luke and captured him."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();

        let won = final_battle_message(&world, luke, 4, &texts).expect("a message");
        assert_eq!(won.title.as_deref(), Some("The Final Battle"));
        assert_eq!(won.text, "Luke confronted and overcame the Emperor.");
        assert_eq!(won.audience, RailAudience::Both);
        assert_eq!(won.picture.expect("a picture").background, 0x427);

        world.characters[luke].is_captive = true;
        world.characters[luke].dagobah_completed = true;
        let lost = final_battle_message(&world, luke, 4, &texts).expect("a message");
        assert_eq!(lost.text, "The Emperor confronted Luke and captured him.");
        assert_eq!(lost.picture.expect("a picture").background, 0x428);
    }

    #[test]
    fn a_traitor_discovery_names_both_and_the_other_side_for_the_discoverer_s_side() {
        // FUN_0048c9c0: 0x71e8 with the discoverer (1), 0x71e9 with the
        // traitor (2) and the other side (3); the discoverer's side,
        // background (side != 1) + 0x412, the discoverer's portrait.
        let texts: HashMap<u16, String> = [
            (0x71e8, "{1:1} Discovers Traitor"),
            (0x71e9, "Through the use of the Force, I have discovered that {2:1} has betrayed us to the {3:1}."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let luke = rebellion_core::world::Character {
            name: "Luke Skywalker".into(),
            dat_id: DatId::new(0x242),
            is_major: true,
            is_alliance: true,
            ..Default::default()
        };
        let traitor = rebellion_core::world::Character {
            name: "Bria Tharen".into(),
            is_alliance: true,
            ..Default::default()
        };
        let message = discovers_traitor_message(&luke, &traitor, 6, &texts).expect("message");
        assert_eq!(
            message.title.as_deref(),
            Some("Luke Skywalker Discovers Traitor")
        );
        assert_eq!(
            message.text,
            "Through the use of the Force, I have discovered that Bria Tharen has betrayed us to the Empire."
        );
        assert_eq!(message.audience, RailAudience::Alliance);
        let picture = message.picture.expect("a picture");
        assert_eq!(picture.background, 0x412);
        assert_eq!(picture.foreground, character_portrait(luke.dat_id, true));
        let vader = rebellion_core::world::Character {
            name: "Darth Vader".into(),
            is_empire: true,
            ..Default::default()
        };
        let message = discovers_traitor_message(&vader, &traitor, 6, &texts).expect("message");
        assert_eq!(message.audience, RailAudience::Empire);
        assert!(message.text.ends_with("to the Alliance."));
        assert_eq!(message.picture.map(|p| p.background), Some(0x413));
        assert!(discovers_traitor_message(&luke, &traitor, 6, &HashMap::new()).is_none());
    }

    #[test]
    fn a_rescue_attempt_names_the_rescuer_for_the_alliance_with_his_portrait() {
        // FUN_0048c4c0: 0x71ea / 0x71eb with the rescuer, background 0x412
        // and the portrait (FUN_004c5000), the Alliance only.
        let texts: HashMap<u16, String> = [
            (0x71ea, "{1:1} Rescue Attempt"),
            (0x71eb, "Han Solo has been captured by bounty hunters and taken to Jabba's palace.  I will be departing immediately to attempt a rescue."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let luke = rebellion_core::world::Character {
            name: "Luke Skywalker".into(),
            dat_id: DatId::new(0x242),
            is_major: true,
            ..Default::default()
        };
        let message = rescue_attempt_message(&luke, 5, &texts).expect("message");
        // Its class is kind 8 (vtable +0x10 0x48ad30): Display grey.
        assert!(message.plain);
        assert_eq!(
            message.title.as_deref(),
            Some("Luke Skywalker Rescue Attempt")
        );
        assert!(message.text.starts_with("Han Solo has been captured"));
        assert_eq!(message.audience, RailAudience::Alliance);
        let picture = message.picture.expect("a picture");
        assert_eq!(picture.background, 0x412);
        assert_eq!(picture.foreground, character_portrait(luke.dat_id, true));
        assert!(picture.foreground.is_some());
        assert!(rescue_attempt_message(&luke, 5, &HashMap::new()).is_none());
    }

    #[test]
    fn a_victory_conditions_change_queues_the_hq_and_coruscant_movies() {
        // FUN_0048e5a0 on bit 0x1 (+0x5c 0x73, MDATA.102), FUN_0048f790
        // while Coruscant is the Alliance's (bit 0x100; 0x74, MDATA.103);
        // their kind 6 (0x48d640) files them only as movies (0x48a149). A0
        // empire-clean/61-movie-coruscant-seized (a new Easy Empire game,
        // day 800): the movie captioned "The Alliance has seized the
        // Imperial capital system of Coruscant." after the battle there.
        let texts: HashMap<u16, String> = [
            (0x7188, "Alliance Headquarters Destroyed"),
            (
                0x7189,
                "The Empire has destroyed the Alliance Headquarters.",
            ),
            (0x7170, "Coruscant Captured"),
            (
                0x7171,
                "The Alliance has seized the Imperial capital system of Coruscant.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let movies = |word| {
            victory_conditions_movies(0, word, &texts)
                .into_iter()
                .map(|m| (m.movie, m.caption))
                .collect::<Vec<_>>()
        };
        assert!(movies(0x10).is_empty());
        assert_eq!(
            movies(0x1),
            [(
                102,
                "The Empire has destroyed the Alliance Headquarters.".to_owned()
            )]
        );
        assert_eq!(
            movies(0x100),
            [(
                103,
                "The Alliance has seized the Imperial capital system of Coruscant.".to_owned()
            )]
        );
        assert_eq!(
            movies(0x101).iter().map(|m| m.0).collect::<Vec<_>>(),
            [102, 103]
        );
        assert!(victory_conditions_movies(0, 0x101, &HashMap::new()).is_empty());
    }

    #[test]
    fn a_word_change_with_coruscant_already_held_queues_no_movie() {
        // A0 2026-11-23 edited saves part 13 (c-05, c-16..c-19): Coruscant
        // the Alliance's since day 75 (MDATA.103 then); Vader's capture on
        // day 181 ended the game (Emperor and Vader captive) and the
        // original went straight to MDATA.105, with no 103.
        let texts: HashMap<u16, String> = [
            (
                0x7171,
                "The Alliance has seized the Imperial capital system of Coruscant.",
            ),
            (
                0x7189,
                "The Empire has destroyed the Alliance Headquarters.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let held = 0x100 | 0x2000;
        let won = held | 0x1000 | 0x0100_0000 | 0x1000_0000;
        assert!(victory_conditions_movies(held, won, &texts).is_empty());
        assert!(victory_conditions_movies(0x1, 0x31, &texts).is_empty());
        assert_eq!(
            victory_conditions_movies(0x1, 0x101, &texts)
                .iter()
                .map(|m| m.movie)
                .collect::<Vec<_>>(),
            [103]
        );
    }

    #[test]
    fn the_emperor_arrives_at_coruscant_for_the_empire_on_its_picture() {
        // FUN_0048ce80: 0x71c8 / 0x71c9, background 0x42c, Empire only.
        let texts: HashMap<u16, String> = [
            (0x71c8, "Emperor Arrives at Coruscant"),
            (0x71c9, "I have returned to the Seat of Power at Coruscant."),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let message = emperor_arrives_message(3, &texts).expect("message");
        assert_eq!(
            message.title.as_deref(),
            Some("Emperor Arrives at Coruscant")
        );
        assert_eq!(
            message.text,
            "I have returned to the Seat of Power at Coruscant."
        );
        assert_eq!(message.audience, RailAudience::Empire);
        assert_eq!(message.picture.map(|p| p.background), Some(0x42c));
        // FUN_0048ce80's +0x28.
        assert_eq!(message.advisor_event, [0x1a; 2]);
        assert!(emperor_arrives_message(3, &HashMap::new()).is_none());
    }

    #[test]
    fn the_assassins_and_death_star_sabotage_messages_name_their_places() {
        // FUN_0048b050: 0x7208 / 0x7209 with the victim (1) and the system
        // (3), background 0x42e, the Alliance only. FUN_0048d470: 0x71bd /
        // 0x71be with the system (1), both sides.
        let texts: HashMap<u16, String> = [
            (0x7208, "{1:1} Killed"),
            (0x7209, "{1:1} was killed by Imperial Assassins at {3:1}."),
            (0x71bd, "Death Star Sabotaged"),
            (
                0x71be,
                "The Rebel Alliance has sabotaged the Death Star at {1:1}.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let dodonna = rebellion_core::world::Character {
            name: "Jan Dodonna".into(),
            ..Default::default()
        };
        let killed = assassins_message(&dodonna, "Yavin", 7, &texts).expect("message");
        // Its class is kind 8 (vtable +0x10 0x48ad30): Display grey.
        assert!(killed.plain);
        assert_eq!(killed.title.as_deref(), Some("Jan Dodonna Killed"));
        assert_eq!(
            killed.text,
            "Jan Dodonna was killed by Imperial Assassins at Yavin."
        );
        assert_eq!(killed.audience, RailAudience::Alliance);
        assert_eq!(killed.picture.map(|p| p.background), Some(0x42e));
        // FUN_0048d470's +0x5c 0x72 (MDATA.104), kind 6: a movie only.
        let sabotaged = death_star_sabotaged_movie("Endor", &texts).expect("movie");
        assert_eq!(sabotaged.movie, 104);
        assert_eq!(
            sabotaged.caption,
            "The Rebel Alliance has sabotaged the Death Star at Endor."
        );
        assert!(assassins_message(&dodonna, "Yavin", 7, &HashMap::new()).is_none());
        assert!(death_star_sabotaged_movie("Endor", &HashMap::new()).is_none());
    }

    #[test]
    fn jabba_delivers_prisoners_reads_its_two_texts_on_its_background() {
        // FUN_0048b6e0: TEXTSTRA 0x7200 / 0x7201 with no arguments, on
        // background 0x42a.
        let texts: HashMap<u16, String> = [
            (0x7200, "Jabba Delivers Prisoners"),
            (
                0x7201,
                "Jabba has deliverd Luke, Han, Chewbacca and Leia to Darth Vader.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let message = jabba_delivers_message(false, 4, &texts).expect("message");
        assert_eq!(message.title.as_deref(), Some("Jabba Delivers Prisoners"));
        assert_eq!(
            message.text,
            "Jabba has deliverd Luke, Han, Chewbacca and Leia to Darth Vader."
        );
        assert_eq!(message.picture.map(|p| p.background), Some(0x42a));
        assert_eq!(message.audience, RailAudience::Both);
        assert!(jabba_delivers_message(false, 4, &HashMap::new()).is_none());
    }

    #[test]
    fn jabba_delivers_prisoners_shows_0x42b_once_luke_left_dagobah() {
        // FUN_0048b6e0: background 0x42b (media 0x47a) when the reader
        // side's Luke (FUN_004f3e50) holds +0xb0 bit 3, DagobahCompleted
        // (FUN_0056f730), else 0x42a.
        let texts: HashMap<u16, String> = [(0x7200, "Title"), (0x7201, "Text")]
            .into_iter()
            .map(|(id, text)| (id, text.to_owned()))
            .collect();
        let background = |dagobah| {
            jabba_delivers_message(dagobah, 4, &texts)
                .and_then(|m| m.picture)
                .map(|p| p.background)
        };
        assert_eq!(background(true), Some(0x42b));
        assert_eq!(background(false), Some(0x42a));
    }

    #[test]
    fn jabba_captures_names_the_failed_rescuer_on_the_palace_picture() {
        // FUN_00490340 case 5: TEXTSTRA 0x7156 / 0x7157 with the
        // character's name (+0x30), background 0x429.
        let chewbacca = rebellion_core::world::Character {
            name: "Chewbacca".into(),
            ..Default::default()
        };
        let texts: HashMap<u16, String> = [
            (0x7156, "Jabba Captures {1:1}"),
            (
                0x7157,
                "{1:1} was captured by Jabba while attempting to rescue Han Solo.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let message = jabba_captures_message(&chewbacca, 9, &texts).expect("message");
        assert_eq!(message.title.as_deref(), Some("Jabba Captures Chewbacca"));
        assert_eq!(
            message.text,
            "Chewbacca was captured by Jabba while attempting to rescue Han Solo."
        );
        assert_eq!(message.picture.map(|p| p.background), Some(0x429));
        assert_eq!(message.tick, 9);
        // FUN_00490340: no major character, 0x15.
        assert_eq!(message.advisor_event, [0x15; 2]);
        assert!(jabba_captures_message(&chewbacca, 9, &HashMap::new()).is_none());
    }

    #[test]
    fn a_capture_reads_the_captor_to_its_own_side_and_the_place_to_the_other() {
        // FUN_00490340 cases 3 and 4: the captive's own side reads TEXTSTRA
        // 0x7158 / 0x7159 with the captor's side (FUN_0052d920 kind 1), the
        // other side 0x715a / 0x715b; the background (captive side != 1) +
        // 0x418; Emperor's speaker 0x22. A0 empire-clean/31-needa-captured
        // (a new Easy Empire game): the Empire reads "Needa was captured by
        // the Alliance at Umgul." over 0x419; messages-day633/
        // capture-palpatine, built for the Empire behind an Alliance
        // cockpit, reads the Emperor's the same way.
        let emperor = rebellion_core::world::Character {
            name: "Emperor Palpatine".into(),
            dat_id: rebellion_core::ids::DatId::new(0x3000_0280),
            is_major: true,
            is_empire: true,
            ..Default::default()
        };
        let texts: HashMap<u16, String> = [
            (0x7158, "{1:1} Captured"),
            (0x7159, "{1:1} was captured by the {3:1} at {2:1}."),
            (0x715a, "{1:1} Captured"),
            (0x715b, "{1:1} was captured at {2:1}."),
            (0x4d50, "Alliance"),
            (0x4d51, "Empire"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let corfai = rebellion_core::ids::SystemKey::default();
        let alliance = captured_message(
            Some(corfai),
            &emperor,
            true,
            "Corfai",
            CockpitFaction::Alliance,
            7,
            &texts,
        )
        .expect("message");
        assert_eq!(
            alliance.title.as_deref(),
            Some("Emperor Palpatine Captured")
        );
        assert_eq!(alliance.text, "Emperor Palpatine was captured at Corfai.");
        assert_eq!(alliance.picture.map(|p| p.background), Some(0x419));
        assert_eq!(alliance.audience, RailAudience::Alliance);
        assert_eq!(alliance.advisor_event, [0x22; 2]);
        assert_eq!(alliance.system, Some(corfai));
        let empire = captured_message(
            None,
            &emperor,
            true,
            "Corfai",
            CockpitFaction::Empire,
            7,
            &texts,
        )
        .expect("message");
        assert_eq!(
            empire.text,
            "Emperor Palpatine was captured by the Alliance at Corfai."
        );
        assert_eq!(empire.audience, RailAudience::Empire);
        // An Alliance captive takes 0x418, and the Empire as captor.
        let leia = rebellion_core::world::Character {
            name: "Leia".into(),
            is_alliance: true,
            ..Default::default()
        };
        let taken = captured_message(
            None,
            &leia,
            false,
            "Bespin",
            CockpitFaction::Empire,
            7,
            &texts,
        )
        .expect("message");
        assert_eq!(taken.text, "Leia was captured at Bespin.");
        assert_eq!(taken.picture.map(|p| p.background), Some(0x418));
        assert!(captured_message(
            None,
            &leia,
            false,
            "Bespin",
            CockpitFaction::Empire,
            7,
            &HashMap::new()
        )
        .is_none());
    }

    #[test]
    fn han_taken_by_the_bounty_hunters_gets_no_captured_message() {
        // FUN_00490340 (disassembly 0x4905d6..0x49069a): for a capture
        // (+0x98 == 0) outside Jabba's Palace, Han Solo (0x33000243) with
        // CapturedByBountyHunters (+0xb0 bit 2, FUN_00572700) jumps to
        // LAB_0049069a and clears +0x40, so no 0x1e0 message is shown. His
        // capture is reported by FUN_0048fa00's "Han Solo Captured by Bounty
        // Hunters" alone.
        let texts: HashMap<u16, String> = [
            (0x7158, "{1:1} Captured"),
            (0x7159, "{1:1} was captured by the {3:1} at {2:1}."),
            (0x715a, "{1:1} Captured"),
            (0x715b, "{1:1} was captured at {2:1}."),
            (0x4d50, "Alliance"),
            (0x4d51, "Empire"),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();
        let mut han = rebellion_core::world::Character {
            name: "Han Solo".into(),
            dat_id: rebellion_core::ids::DatId::new(0x3300_0243),
            is_major: true,
            is_alliance: true,
            is_captive: true,
            bounty_captured: true,
            ..Default::default()
        };
        for reader in [CockpitFaction::Alliance, CockpitFaction::Empire] {
            assert!(
                captured_message(None, &han, false, "Tatooine", reader, 7, &texts).is_none(),
                "{reader:?}"
            );
        }
        // Han taken by the Empire's own missions still reads cases 3 and 4.
        han.bounty_captured = false;
        let taken = captured_message(
            None,
            &han,
            false,
            "Yavin",
            CockpitFaction::Alliance,
            7,
            &texts,
        )
        .expect("message");
        assert_eq!(taken.text, "Han Solo was captured by the Empire at Yavin.");
    }

    #[test]
    fn the_bounty_attack_messages_follow_han_s_capture() {
        // FUN_0048fa00 on 0x212: captured, both read 0x716c/0x716d on
        // 0x41d; otherwise the Alliance reads 0x7168/0x7169 on 0x41c and the
        // Empire 0x716a/0x716b with Han's system on 0x41e.
        let mut world = GameWorld::default();
        let tatooine = world.systems.insert(rebellion_core::world::System {
            dat_id: DatId::new(0x9000_0001),
            name: "Tatooine".into(),
            exploration_status: rebellion_core::dat::ExplorationStatus::Explored,
            popularity_alliance: 0.5,
            popularity_empire: 0.5,
            is_populated: true,
            ..Default::default()
        });
        let han = world.characters.insert(rebellion_core::world::Character {
            dat_id: DatId::new(0x243),
            name: "Han Solo".into(),
            is_alliance: true,
            current_system: Some(tatooine),
            ..Default::default()
        });
        let texts: HashMap<u16, String> = [
            (0x7168, "Han Solo Attacked by Bounty Hunters"),
            (
                0x7169,
                "Han Solo was attacked by bounty hunters, who failed to capture him.",
            ),
            (0x716a, "Bounty Hunters Locate Solo"),
            (
                0x716b,
                "Bounty hunters have reported that Han Solo is located on {1:1}.",
            ),
            (0x716c, "Han Solo Captured by Bounty Hunters"),
            (
                0x716d,
                "Han Solo was captured by bounty hunters and taken to Jabba's Palace.",
            ),
        ]
        .into_iter()
        .map(|(id, text)| (id, text.to_owned()))
        .collect();

        let attacked = bounty_messages(&world, han, 3, &texts);
        assert_eq!(attacked.len(), 2);
        assert_eq!(attacked[0].audience, RailAudience::Alliance);
        assert_eq!(
            attacked[0].title.as_deref(),
            Some("Han Solo Attacked by Bounty Hunters")
        );
        assert_eq!(attacked[0].picture.expect("a picture").background, 0x41c);
        assert_eq!(attacked[1].audience, RailAudience::Empire);
        assert_eq!(
            attacked[1].text,
            "Bounty hunters have reported that Han Solo is located on Tatooine."
        );
        assert_eq!(attacked[1].picture.expect("a picture").background, 0x41e);
        // FUN_0048fa00's +0x28: 0x19 for the Alliance, 0x2d for the Empire.
        assert_eq!(attacked[0].advisor_event, [0x19; 2]);
        assert_eq!(attacked[1].advisor_event, [0x2d; 2]);

        // A0 2026-11-18-edited-saves-9 c-05 (beade2998fe9), c-10
        // (6e3778ef8d15): on a capture the Empire reads Captured by Bounty
        // Hunters and no Locate row; c-03 (3a7c88a53872) its Locate.
        world.characters[han].is_captive = true;
        let captured = bounty_messages(&world, han, 3, &texts);
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].audience, RailAudience::Both);
        assert_eq!(captured[0].picture.expect("a picture").background, 0x41d);
        assert_eq!(captured[0].advisor_event, [0x21; 2]);
    }

    #[test]
    fn the_majors_speak_by_their_own_codes_minors_by_none_and_others_by_0x15() {
        // FUN_0048db30 (and its copies, e.g. the mission report's on +0x74):
        // 0x240 Mon Mothma 0x17, 0x241 Leia 0x18, 0x242 Luke 0x16, 0x243
        // Han 0x19, 0x280 the Emperor 0x1a, 0x281 Vader 0x1b; no character
        // 0x15; another character none. FUN_00490340's capture codes:
        // Luke 0x1e, Mon Mothma 0x1f, Leia 0x20, Han 0x21, the Emperor 0x22,
        // Vader 0x23, anyone else 0x15.
        let person = |index: u32, is_major: bool| rebellion_core::world::Character {
            dat_id: DatId::new(index),
            is_major,
            ..Default::default()
        };
        for (index, speaker, captured) in [
            (0x240, 0x17, 0x1f),
            (0x241, 0x18, 0x20),
            (0x242, 0x16, 0x1e),
            (0x243, 0x19, 0x21),
            (0x280, 0x1a, 0x22),
            (0x281, 0x1b, 0x23),
        ] {
            let major = person(index, true);
            assert_eq!(character_speaker_event(Some(&major)), speaker, "{index:#x}");
            assert_eq!(captured_event(&major), captured, "{index:#x}");
            // A family byte on the record does not change it.
            let family = person(0x3000_0000 | index, true);
            assert_eq!(character_speaker_event(Some(&family)), speaker);
        }
        let minor = person(0x340, false);
        assert_eq!(character_speaker_event(Some(&minor)), 0);
        assert_eq!(captured_event(&minor), 0x15);
        assert_eq!(character_speaker_event(Some(&person(0x244, true))), 0);
        assert_eq!(captured_event(&person(0x244, true)), 0x15);
        assert_eq!(character_speaker_event(None), 0x15);
        let mut world = GameWorld::default();
        let leia = world.characters.insert(person(0x241, true));
        assert_eq!(speaker_event(&world, Some(leia)), 0x18);
        assert_eq!(speaker_event(&world, None), 0x15);
    }

    #[test]
    fn only_luke_and_vader_have_a_heritage_message() {
        // FUN_0048dc50 shows nothing (+0x40 = 0) unless +0x68 is Luke and
        // +0x6c Vader, even with bit 0 set.
        let mut world = GameWorld::default();
        let [luke, leia, vader, emperor, _] = encounter_cast(&mut world);
        let texts = encounter_texts();
        for (a, e) in [(leia, vader), (luke, emperor)] {
            let mut effects = met(a, e);
            effects
                .push(rebellion_core::missions::MissionEffect::HeritageLearned { character: luke });
            assert!(EncounterNotes::gather(&world, &effects)
                .messages(
                    &world,
                    &rebellion_core::missions::MissionState::new(),
                    0,
                    &texts
                )
                .is_empty());
        }
    }

    #[test]
    fn a_neutral_or_missing_side_shows_no_encounter_message() {
        // FUN_0048d9a0 sets +0x64 bit 0x10000000 for a character of neither
        // side; a builder with only one side's character shows nothing.
        let mut world = GameWorld::default();
        let [luke, _, vader, _, _] = encounter_cast(&mut world);
        let texts = encounter_texts();
        assert!(EncounterNotes::gather(&world, &[])
            .messages(
                &world,
                &rebellion_core::missions::MissionState::new(),
                0,
                &texts
            )
            .is_empty());
        world.characters[vader].is_empire = false;
        assert!(EncounterNotes::gather(&world, &met(luke, vader))
            .messages(
                &world,
                &rebellion_core::missions::MissionState::new(),
                0,
                &texts
            )
            .is_empty());
        let lone = [rebellion_core::missions::MissionEffect::HeritageLearned { character: luke }];
        assert!(EncounterNotes::gather(&world, &lone)
            .messages(
                &world,
                &rebellion_core::missions::MissionState::new(),
                0,
                &texts
            )
            .is_empty());
    }
}
