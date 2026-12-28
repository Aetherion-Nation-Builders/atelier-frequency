//! Atelier Frequency's own UI strings in Finnish (the brand layer, `docs/brand.md`).
//!
//! The catalog in `mod.rs` is upstream's file, keyed by SoundCraft's English strings; our renamed
//! strings live here so upstream catalog changes merge without conflicts. `localization.rs` looks
//! a string up here first, then in upstream's catalog. Keys must not repeat upstream's. Written
//! from the meaning of the English strings.

/// Returns the Finnish translation of one of our brand strings.
pub(super) fn translate(source: &str) -> Option<&'static str> {
    Some(match source {
        "Atelier Frequency" => "Atelier Frequency",
        "Atelier Frequency Nightly" => "Atelier Frequency Nightly",
        "About Atelier Frequency" => "Tietoja: Atelier Frequency",
        "Atelier Frequency Preferences" => "Atelier Frequencyn asetukset",
        "Atelier Frequency Session" => "Atelier Frequency -istunto",
        "Loading Atelier Frequency…" => "Ladataan Atelier Frequencyä…",
        "Atelier Frequency failed to start: {}" => "Atelier Frequency ei käynnistynyt: {}",
        "The Nation's digital audio workstation. Built on SoundCraft by the ArtCraft team." => {
            "Kansakunnan digitaalinen äänityöasema, rakennettu ArtCraft-tiimin SoundCraftin pohjalle."
        }
        "Join the Nation" => "Liity Kansakuntaan",
        "Updated by Atelier Gate." => "Atelier Gate päivittää tämän.",
        "Use Reconnect audio device in Setup › Playback Engine, or restart Atelier Frequency." => {
            "Yhdistä äänilaite uudelleen kohdassa Asetukset › Toistomoottori tai käynnistä Atelier Frequency uudelleen."
        }
        "Atelier Frequency hit an internal error (see the log). Your changes were autosaved: save them, then restart Atelier Frequency." => {
            "Atelier Frequencyssä tapahtui sisäinen virhe (katso loki). Muutoksesi tallentuivat automaattisesti: tallenna ne ja käynnistä Atelier Frequency sitten uudelleen."
        }
        "Atelier Frequency hit an internal error (see the log). Restart Atelier Frequency to be safe." => {
            "Atelier Frequencyssä tapahtui sisäinen virhe (katso loki). Käynnistä Atelier Frequency varmuuden vuoksi uudelleen."
        }
        // The compressor's face.
        "Gain reduction" => "Vaimennus",
        "Limiting" => "Rajoitus päällä",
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
            assert!(super::super::fi_upstream::translate(key).is_none(), "{key:?} repeats an upstream catalog key");
        }
    }
}
