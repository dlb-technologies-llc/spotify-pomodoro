//! The notes that make up each chime. The app turns these into sound.

use crate::settings::ChimeSound;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    Triangle,
    Square,
}

/// One note: its pitch in hertz, when it starts and how long it rings, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub frequency: f32,
    pub at: f32,
    pub length: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chime {
    pub wave: Wave,
    pub tones: &'static [Tone],
}

impl Chime {
    /// Loudest sample level for this chime at full volume.
    pub fn peak(&self) -> f32 {
        if self.wave == Wave::Square { 0.25 } else { 0.9 }
    }

    /// Seconds until the last note has died away.
    pub fn duration(&self) -> f32 {
        self.tones
            .iter()
            .map(|tone| tone.at + tone.length)
            .fold(0.0, f32::max)
    }
}

const fn tone(frequency: f32, at: f32, length: f32) -> Tone {
    Tone {
        frequency,
        at,
        length,
    }
}

const BELL: &[Tone] = &[tone(880.0, 0.0, 0.4), tone(660.0, 0.15, 0.45)];
const SOFT: &[Tone] = &[tone(523.25, 0.0, 0.7), tone(392.0, 0.35, 0.9)];
const DIGITAL: &[Tone] = &[
    tone(1046.5, 0.0, 0.08),
    tone(1046.5, 0.16, 0.08),
    tone(1046.5, 0.32, 0.08),
];

/// The notes for a chime, or `None` for the silent setting.
pub fn chime(sound: ChimeSound) -> Option<Chime> {
    let (wave, tones) = match sound {
        ChimeSound::Bell => (Wave::Sine, BELL),
        ChimeSound::Soft => (Wave::Triangle, SOFT),
        ChimeSound::Digital => (Wave::Square, DIGITAL),
        ChimeSound::None => return None,
    };
    Some(Chime { wave, tones })
}
