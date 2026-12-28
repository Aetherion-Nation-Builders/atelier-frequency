//! Atelier Frequency's own UI strings in Spanish (the brand layer, `docs/brand.md`).
//!
//! The catalog in `mod.rs` is upstream's file, keyed by SoundCraft's English strings; our renamed
//! strings live here so upstream catalog changes merge without conflicts. `localization.rs` looks
//! a string up here first, then in upstream's catalog. Keys must not repeat upstream's.

/// Returns the Spanish translation of one of our brand strings.
pub(super) fn translate(source: &str) -> Option<&'static str> {
    Some(match source {
        "Atelier Frequency" => "Atelier Frequency",
        "Atelier Frequency Nightly" => "Atelier Frequency Nightly",
        "About Atelier Frequency" => "Acerca de Atelier Frequency",
        "Atelier Frequency Preferences" => "Preferencias de Atelier Frequency",
        "Atelier Frequency Session" => "Sesión de Atelier Frequency",
        "Loading Atelier Frequency…" => "Abriendo Atelier Frequency…",
        "Atelier Frequency failed to start: {}" => "Atelier Frequency no pudo arrancar: {}",
        "The Nation's digital audio workstation. Built on SoundCraft by the ArtCraft team." => {
            "La estación de audio digital de la Nación, construida sobre SoundCraft, del equipo de ArtCraft."
        }
        "Join the Nation" => "Únete a la Nación",
        "Updated by Atelier Gate." => "Atelier Gate se encarga de actualizarlo.",
        "Use Reconnect audio device in Setup › Playback Engine, or restart Atelier Frequency." => {
            "Ve a Configuración › Motor de reproducción y elige volver a conectar el dispositivo de audio, o cierra y abre de nuevo Atelier Frequency."
        }
        "Atelier Frequency hit an internal error (see the log). Your changes were autosaved: save them, then restart Atelier Frequency." => {
            "Atelier Frequency tuvo un fallo interno (los detalles están en el registro). Hay una copia automática de tus cambios: guárdalos y vuelve a abrir Atelier Frequency."
        }
        "Atelier Frequency hit an internal error (see the log). Restart Atelier Frequency to be safe." => {
            "Atelier Frequency tuvo un fallo interno (los detalles están en el registro). Por precaución, vuelve a abrir Atelier Frequency."
        }
        // The plugin faces.
        "Low" => "Baja",
        "Low mid" => "Media baja",
        "Mid" => "Media",
        "High mid" => "Media alta",
        "Gain reduction" => "Reducción de ganancia",
        "Limiting" => "Limitando",
        "Range ±{db} dB" => "Rango ±{db} dB",
        "A band is past 12 dB, so the graph shows the whole range" => "Una banda supera los 12 dB, así que el gráfico muestra todo el rango",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    /// Our keys, as written above.
    const KEYS: [&str; 21] = [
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
            assert!(super::super::es_upstream::translate(key).is_none(), "{key:?} repeats an upstream catalog key");
        }
    }
}
