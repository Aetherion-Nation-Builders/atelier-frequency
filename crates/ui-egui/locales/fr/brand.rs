//! Atelier Frequency's own UI strings in French (the brand layer, `docs/brand.md`).
//!
//! The catalog in `mod.rs` is upstream's file, keyed by SoundCraft's English strings; our renamed
//! strings live here so upstream catalog changes merge without conflicts. `localization.rs` looks
//! a string up here first, then in upstream's catalog. Keys must not repeat upstream's.

/// Returns the French translation of one of our brand strings.
pub(super) fn translate(source: &str) -> Option<&'static str> {
    Some(match source {
        "Atelier Frequency" => "Atelier Frequency",
        "Atelier Frequency Nightly" => "Atelier Frequency Nightly",
        "About Atelier Frequency" => "À propos d’Atelier Frequency",
        "Atelier Frequency Preferences" => "Préférences d’Atelier Frequency",
        "Atelier Frequency Session" => "Session Atelier Frequency",
        "Loading Atelier Frequency…" => "Ouverture d’Atelier Frequency…",
        "Atelier Frequency failed to start: {}" => "Atelier Frequency n’a pas pu démarrer : {}",
        "The Nation's digital audio workstation. Built on SoundCraft by the ArtCraft team." => {
            "La station audio numérique de la Nation, bâtie sur SoundCraft, de l’équipe ArtCraft."
        }
        "Join the Nation" => "Rejoindre la Nation",
        "Updated by Atelier Gate." => "Mis à jour par Atelier Gate.",
        "Use Reconnect audio device in Setup › Playback Engine, or restart Atelier Frequency." => {
            "Allez dans Configuration › Moteur de lecture et reconnectez le périphérique audio, ou relancez Atelier Frequency."
        }
        "Atelier Frequency hit an internal error (see the log). Your changes were autosaved: save them, then restart Atelier Frequency." => {
            "Atelier Frequency a subi une erreur interne (détails dans le journal). Une copie automatique de vos changements existe : enregistrez-les, puis relancez Atelier Frequency."
        }
        "Atelier Frequency hit an internal error (see the log). Restart Atelier Frequency to be safe." => {
            "Atelier Frequency a subi une erreur interne (détails dans le journal). Relancez Atelier Frequency par prudence."
        }
        // The plugin faces.
        "Low" => "Grave",
        "Low mid" => "Bas médium",
        "Mid" => "Médium",
        "High mid" => "Haut médium",
        "High" => "Aigu",
        "Gain reduction" => "Réduction de gain",
        "Limiting" => "Limitation active",
        "Range ±{db} dB" => "Plage ±{db} dB",
        "A band is past 12 dB, so the graph shows the whole range" => "Une bande dépasse 12 dB : le graphique affiche toute la plage",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    /// Our keys, as written above.
    const KEYS: [&str; 22] = [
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
        "Low",
        "Low mid",
        "Mid",
        "High mid",
        "High",
        "Gain reduction",
        "Limiting",
        "Range ±{db} dB",
        "A band is past 12 dB, so the graph shows the whole range",
    ];

    #[test]
    fn brand_strings_are_translated_and_do_not_shadow_upstream_rows() {
        for key in KEYS {
            let translation = super::translate(key).unwrap();
            assert_eq!(key.matches("{}").count(), translation.matches("{}").count(), "placeholders differ for {key:?}");
            assert!(!translation.contains("SoundCraft") || key.contains("SoundCraft"), "upstream name in {key:?}");
            assert!(super::super::fr_upstream::translate(key).is_none(), "{key:?} repeats an upstream catalog key");
        }
    }
}
