//! Decides where mic audio and translated audio go for each outgoing mode.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutgoingMode {
    Off,
    Text,
    Voice,
}

/// How the user's speech reaches the translator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TalkMode {
    /// Always listening; speech is cut at pauses.
    #[default]
    Auto,
    /// Only while the user has pressed "Talk" (noisy rooms): nothing else is translated.
    PushToTalk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Routing {
    pub mic_to_output: bool,
    pub mic_to_translator: bool,
    pub translation_to_output: bool,
    /// Push-to-talk released: keep the translator fed, but with digital silence instead of the
    /// mic. Apple dictation only finalizes once it receives audio past the cut, so sending
    /// nothing would hold the last sentence until the user talks again.
    pub translator_silent: bool,
}

#[derive(Debug, Clone)]
pub struct OutgoingRouter {
    pub mode: OutgoingMode,
    pub muted: bool,
    pub my_lang: String,
    pub their_lang: String,
    pub blackhole_available: bool,
    /// False while no translation session runs: the mic is then passed straight
    /// through so a meeting using the virtual mic never goes silent.
    pub session_active: bool,
    /// User setting: forward the mic while idle (FR-OUT-8). Default on.
    pub passthrough_when_idle: bool,
    pub talk_mode: TalkMode,
    /// Push-to-talk is pressed.
    pub talking: bool,
}

impl OutgoingRouter {
    pub fn decide(&self) -> Routing {
        let r = |o, g, t| Routing {
            mic_to_output: o,
            mic_to_translator: g,
            translation_to_output: t,
            translator_silent: false,
        };
        if self.muted {
            return r(false, false, false);
        }
        if !self.session_active {
            return r(self.blackhole_available && self.passthrough_when_idle, false, false);
        }
        let silent = self.talk_mode == TalkMode::PushToTalk && !self.talking;
        let with = |mut x: Routing| {
            x.translator_silent = silent && x.mic_to_translator;
            x
        };
        match self.effective_mode() {
            OutgoingMode::Off => r(true, false, false),
            OutgoingMode::Text => with(r(self.blackhole_available, true, false)),
            OutgoingMode::Voice => with(r(false, true, true)),
        }
    }

    pub fn effective_mode(&self) -> OutgoingMode {
        if self.muted {
            self.mode
        } else if !self.session_active {
            OutgoingMode::Off
        } else if !self.blackhole_available {
            OutgoingMode::Text
        } else if self.my_lang == self.their_lang {
            OutgoingMode::Off
        } else {
            self.mode
        }
    }

    /// Returns true when queued translation audio must be cancelled.
    pub fn set_mode(&mut self, mode: OutgoingMode) -> bool {
        let was_playing = self.decide().translation_to_output;
        self.mode = mode;
        was_playing && !self.decide().translation_to_output
    }

    /// Returns true when queued translation audio must be cancelled.
    pub fn set_muted(&mut self, muted: bool) -> bool {
        let was_playing = self.decide().translation_to_output;
        self.muted = muted;
        was_playing && !self.decide().translation_to_output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use OutgoingMode::*;

    fn r(mode: OutgoingMode, muted: bool, my: &str, their: &str, bh: bool) -> OutgoingRouter {
        OutgoingRouter {
            mode,
            muted,
            my_lang: my.into(),
            their_lang: their.into(),
            blackhole_available: bh,
            session_active: true,
            passthrough_when_idle: true,
            talk_mode: TalkMode::Auto,
            talking: false,
        }
    }
    fn rt(o: bool, g: bool, t: bool) -> Routing {
        Routing { mic_to_output: o, mic_to_translator: g, translation_to_output: t, translator_silent: false }
    }
    fn silent(o: bool, t: bool) -> Routing {
        Routing { mic_to_output: o, mic_to_translator: true, translation_to_output: t, translator_silent: true }
    }

    #[test]
    fn routing_table() {
        for m in [Off, Text, Voice] {
            let x = r(m, true, "id", "ja", true);
            assert_eq!(x.decide(), rt(false, false, false), "muted {m:?}");
            assert_eq!(x.effective_mode(), m);
        }
        for m in [Off, Text, Voice] {
            let x = r(m, false, "id", "ja", false);
            assert_eq!(x.decide(), rt(false, true, false), "no blackhole {m:?}");
            assert_eq!(x.effective_mode(), Text);
        }
        let same = r(Voice, false, "ja", "ja", true);
        assert_eq!(same.decide(), rt(true, false, false));
        assert_eq!(same.effective_mode(), Off);
        assert_eq!(r(Off, false, "id", "ja", true).decide(), rt(true, false, false));
        assert_eq!(r(Text, false, "id", "ja", true).decide(), rt(true, true, false));
        assert_eq!(r(Voice, false, "id", "ja", true).decide(), rt(false, true, true));
        assert_eq!(r(Voice, false, "id", "ja", true).effective_mode(), Voice);
    }

    #[test]
    fn no_session_passes_mic_through() {
        let mut x = r(Voice, false, "id", "ja", true);
        x.session_active = false;
        assert_eq!(x.decide(), rt(true, false, false));
        assert_eq!(x.effective_mode(), Off);
        x.blackhole_available = false;
        assert_eq!(x.decide(), rt(false, false, false));
        x.blackhole_available = true;
        x.muted = true;
        assert_eq!(x.decide(), rt(false, false, false));
    }

    #[test]
    fn push_to_talk_translates_only_while_pressed() {
        let mut x = r(Voice, false, "id", "ja", true);
        x.talk_mode = TalkMode::PushToTalk;
        assert_eq!(x.decide(), silent(false, true), "voice mode: silence instead of the room, speech still plays");
        x.talking = true;
        assert_eq!(x.decide(), rt(false, true, true));
        let mut t = r(Text, false, "id", "ja", true);
        t.talk_mode = TalkMode::PushToTalk;
        assert_eq!(t.decide(), silent(true, false), "text mode keeps the original voice");
        t.talking = true;
        assert_eq!(t.decide(), rt(true, true, false));
    }

    #[test]
    fn idle_passthrough_can_be_turned_off() {
        let mut x = r(Voice, false, "id", "ja", true);
        x.session_active = false;
        x.passthrough_when_idle = false;
        assert_eq!(x.decide(), rt(false, false, false));
        x.session_active = true;
        assert_eq!(x.decide(), rt(false, true, true), "setting only affects idle");
    }

    #[test]
    fn leaving_voice_requests_cancel() {
        let mut x = r(Voice, false, "id", "ja", true);
        assert!(x.set_mode(Off));
        let mut x = r(Voice, false, "id", "ja", true);
        assert!(x.set_mode(Text));
        let mut x = r(Text, false, "id", "ja", true);
        assert!(!x.set_mode(Voice));
        let mut x = r(Voice, false, "id", "ja", true);
        assert!(x.set_muted(true));
        assert!(!x.set_muted(false));
    }

    #[test]
    fn mode_serializes_lowercase() {
        assert_eq!(serde_json::to_string(&Voice).unwrap(), "\"voice\"");
    }
}
