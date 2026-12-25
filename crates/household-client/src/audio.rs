//! The home's sounds through game-audio's director: kira natively, Web Audio in the browser. The
//! clips are generated tones and noise, and quiet ones: this is a home.

use game_audio::{AudioSettings, CueEvent, Director, DirectorConfig, SoundManifest};
use household_sim::catalogue::Movement;
use render_engine::glam::Vec3;

const MANIFEST: &str = r#"{
  "attenuation": { "min_distance": 8, "max_distance": 60 },
  "clips": [
    { "id": "click", "source": { "tone": { "frequency_hz": 520, "duration_ms": 22, "waveform": "triangle", "amplitude": 0.25 } } },
    { "id": "refuse", "source": { "tone": { "frequency_hz": 160, "duration_ms": 130, "waveform": "triangle", "amplitude": 0.4 } } },
    { "id": "order", "source": { "tone": { "frequency_hz": 660, "duration_ms": 60, "waveform": "sine", "amplitude": 0.35 } } },
    { "id": "coin", "source": { "tone": { "frequency_hz": 880, "duration_ms": 160, "waveform": "sine", "amplitude": 0.35 } } },
    { "id": "knock", "source": { "tone": { "frequency_hz": 190, "duration_ms": 70, "waveform": "noise", "amplitude": 0.5 } } },
    { "id": "chop", "source": { "tone": { "frequency_hz": 420, "duration_ms": 35, "waveform": "noise", "amplitude": 0.35 } } },
    { "id": "water", "source": { "tone": { "frequency_hz": 2600, "duration_ms": 650, "waveform": "noise", "amplitude": 0.12 } } },
    { "id": "sizzle", "source": { "tone": { "frequency_hz": 3800, "duration_ms": 520, "waveform": "noise", "amplitude": 0.09 } } },
    { "id": "murmur", "source": { "tone": { "frequency_hz": 210, "duration_ms": 170, "waveform": "sine", "amplitude": 0.22 } } },
    { "id": "well", "source": { "tone": { "frequency_hz": 523, "duration_ms": 220, "waveform": "sine", "amplitude": 0.25 } } },
    { "id": "badly", "source": { "tone": { "frequency_hz": 233, "duration_ms": 260, "waveform": "sine", "amplitude": 0.3 } } }
  ],
  "cues": [
    { "kind": "ui.click", "clips": ["click"], "max_voices": 2, "gain_db": -9, "cooldown_ms": 40 },
    { "kind": "ui.order", "clips": ["order"], "max_voices": 2, "gain_db": -9, "cooldown_ms": 60 },
    { "kind": "ui.refused", "clips": ["refuse"], "max_voices": 1, "gain_db": -7, "cooldown_ms": 150 },
    { "kind": "money", "clips": ["coin"], "max_voices": 1, "gain_db": -10, "cooldown_ms": 300 },
    { "kind": "built", "clips": ["knock"], "max_voices": 2, "gain_db": -5, "cooldown_ms": 60, "pitch_jitter": 0.2 },
    { "kind": "chop", "clips": ["chop"], "max_voices": 2, "gain_db": -8, "cooldown_ms": 120, "pitch_jitter": 0.2, "spatial": true },
    { "kind": "water", "clips": ["water"], "max_voices": 2, "gain_db": -8, "cooldown_ms": 500, "pitch_jitter": 0.1, "spatial": true },
    { "kind": "sizzle", "clips": ["sizzle"], "max_voices": 1, "gain_db": -8, "cooldown_ms": 480, "pitch_jitter": 0.1, "spatial": true },
    { "kind": "murmur", "clips": ["murmur"], "max_voices": 2, "gain_db": -9, "cooldown_ms": 170, "pitch_jitter": 0.35, "spatial": true },
    { "kind": "talk.well", "clips": ["well"], "max_voices": 1, "gain_db": -11, "cooldown_ms": 900 },
    { "kind": "talk.badly", "clips": ["badly"], "max_voices": 1, "gain_db": -9, "cooldown_ms": 900 }
  ]
}"#;

#[cfg(not(target_arch = "wasm32"))]
type Output = Option<game_audio::KiraBackend>;
#[cfg(target_arch = "wasm32")]
type Output = game_audio::WebAudioBackend;

pub struct Sounds {
    director: Director,
    output: Output,
    cues: u64,
}

/// What somebody is heard doing, and every how many seconds.
pub fn heard(movement: Movement) -> Option<(&'static str, f32)> {
    Some(match movement {
        Movement::Chop => ("chop", 0.42),
        Movement::Stir => ("sizzle", 0.6),
        Movement::Rinse | Movement::Shower | Movement::Water => ("water", 0.62),
        Movement::Talk | Movement::Quarrel => ("murmur", 0.34),
        _ => return None,
    })
}

impl Sounds {
    pub fn new() -> Self {
        let manifest = SoundManifest::from_json(MANIFEST).expect("the sound manifest parses");
        #[cfg(not(target_arch = "wasm32"))]
        let output = game_audio::KiraBackend::new()
            .inspect_err(|error| eprintln!("audio unavailable: {error}"))
            .ok();
        #[cfg(target_arch = "wasm32")]
        let output = game_audio::WebAudioBackend::new("");
        Self {
            director: Director::new(manifest, DirectorConfig::default()),
            output,
            cues: 0,
        }
    }

    pub fn set_volume(&mut self, master: f32) {
        self.director.apply_settings(AudioSettings {
            master,
            ..AudioSettings::default()
        });
    }

    /// Call from a user gesture: the browser starts audio only after one.
    pub fn unlock(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.output.unlock();
    }

    pub fn cue(&mut self, kind: &str, at: Option<Vec3>, now_ms: f64) {
        self.cues += 1;
        let mut event = CueEvent::new(format!("{kind}:{}", self.cues), kind);
        if let Some(at) = at {
            event = event.at(at.to_array());
        }
        self.director.trigger(&event, now_ms);
    }

    /// Plays what is due, heard from the camera.
    pub fn pump(&mut self, eye: Vec3, right: Vec3) {
        self.director.set_listener(eye.to_array(), right.to_array());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(output) = &mut self.output {
            self.director.pump(output);
        } else {
            self.director.drain();
        }
        #[cfg(target_arch = "wasm32")]
        self.director.pump(&mut self.output);
    }
}
