//! Atelier Frequency's own UI strings in German (the brand layer, `docs/brand.md`).
//!
//! The catalog in `mod.rs` is upstream's file, keyed by SoundCraft's English strings; our renamed
//! strings live here so upstream catalog changes merge without conflicts. `localization.rs` looks
//! a string up here first, then in upstream's catalog. Keys must not repeat upstream's. Written
//! from the meaning of the English strings.

/// Returns the German translation of one of our brand strings.
pub(super) fn translate(source: &str) -> Option<&'static str> {
    Some(match source {
        "Atelier Frequency" => "Atelier Frequency",
        "Atelier Frequency Nightly" => "Atelier Frequency Nightly",
        "About Atelier Frequency" => "Über Atelier Frequency",
        "Atelier Frequency Preferences" => "Atelier Frequency-Einstellungen",
        "Atelier Frequency Session" => "Atelier Frequency-Session",
        "Loading Atelier Frequency…" => "Atelier Frequency wird geladen …",
        "Atelier Frequency failed to start: {}" => "Atelier Frequency konnte nicht starten: {}",
        "The Nation's digital audio workstation. Built on SoundCraft by the ArtCraft team." => {
            "Die digitale Audio-Workstation der Nation, aufgebaut auf SoundCraft vom ArtCraft-Team."
        }
        "Join the Nation" => "Komm zur Nation",
        "Updated by Atelier Gate." => "Wird von Atelier Gate aktualisiert.",
        "Use Reconnect audio device in Setup › Playback Engine, or restart Atelier Frequency." => {
            "Verbinde das Audiogerät unter Setup › Wiedergabe-Engine neu oder starte Atelier Frequency neu."
        }
        "Atelier Frequency hit an internal error (see the log). Your changes were autosaved: save them, then restart Atelier Frequency." => {
            "In Atelier Frequency ist ein interner Fehler aufgetreten (siehe Protokoll). Deine Änderungen wurden automatisch gesichert: Speichere sie und starte Atelier Frequency dann neu."
        }
        "Atelier Frequency hit an internal error (see the log). Restart Atelier Frequency to be safe." => {
            "In Atelier Frequency ist ein interner Fehler aufgetreten (siehe Protokoll). Starte Atelier Frequency sicherheitshalber neu."
        }
        // The compressor's face.
        "Gain reduction" => "Pegelreduktion",
        "Limiting" => "Limiter aktiv",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    /// Our keys, as written above.
    const KEYS: [&str; 15] = [
        "Atelier Frequency",
        "Atelier Frequency Nightly",
        "About Atelier Frequency",
        "Atelier Frequency Preferences",
        "Atelier Frequency Session",
        "Loading Atelier Frequency…",
        "Atelier Frequency failed to start: {}",
        "The Nation's digital audio workstation. Built on SoundCraft by the ArtCraft team.",
        "Join the Nation",
        "Updated by Atelier Gate.",
        "Use Reconnect audio device in Setup › Playback Engine, or restart Atelier Frequency.",
        "Atelier Frequency hit an internal error (see the log). Your changes were autosaved: save them, then restart Atelier Frequency.",
        "Atelier Frequency hit an internal error (see the log). Restart Atelier Frequency to be safe.",
        "Gain reduction",
        "Limiting",
    ];

    #[test]
    fn brand_strings_are_translated_and_do_not_shadow_upstream_rows() {
        for key in KEYS {
            let translation = super::translate(key).unwrap();
            assert_eq!(key.matches("{}").count(), translation.matches("{}").count(), "placeholders differ for {key:?}");
            assert!(!translation.contains("SoundCraft") || key.contains("SoundCraft"), "upstream name in {key:?}");
            assert!(super::super::de_upstream::translate(key).is_none(), "{key:?} repeats an upstream catalog key");
        }
    }
}
