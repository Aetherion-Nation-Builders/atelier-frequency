//! Atelier Frequency's own UI strings in Simplified Chinese (the brand layer, `docs/brand.md`).
//!
//! The catalog in `mod.rs` is upstream's file, keyed by SoundCraft's English strings; our renamed
//! strings live here so upstream catalog changes merge without conflicts. `localization.rs` looks
//! a string up here first, then in upstream's catalog. Keys must not repeat upstream's.

/// Returns the Simplified Chinese translation of one of our brand strings.
pub(super) fn translate(source: &str) -> Option<&'static str> {
    Some(match source {
        "Atelier Frequency" => "Atelier Frequency",
        "Atelier Frequency Nightly" => "Atelier Frequency Nightly",
        "About Atelier Frequency" => "关于 Atelier Frequency",
        "Atelier Frequency Preferences" => "Atelier Frequency 偏好设置",
        "Atelier Frequency Session" => "Atelier Frequency 会话文件",
        "Loading Atelier Frequency…" => "Atelier Frequency 启动中…",
        "Atelier Frequency failed to start: {}" => "Atelier Frequency 无法启动：{}",
        "The Nation's digital audio workstation. Built on SoundCraft by the ArtCraft team." => {
            "属于 Nation 的数字音频工作站，基于 ArtCraft 团队的 SoundCraft 构建。"
        }
        "Join the Nation" => "加入 Nation",
        "Updated by Atelier Gate." => "由 Atelier Gate 负责更新。",
        "Use Reconnect audio device in Setup › Playback Engine, or restart Atelier Frequency." => {
            "请到“设置 › 播放引擎”里重新连接音频设备，或关闭后再次打开 Atelier Frequency。"
        }
        "Atelier Frequency hit an internal error (see the log). Your changes were autosaved: save them, then restart Atelier Frequency." => {
            "Atelier Frequency 出现内部故障（日志中有详情）。你的改动已有自动备份：请先保存，再重新打开 Atelier Frequency。"
        }
        "Atelier Frequency hit an internal error (see the log). Restart Atelier Frequency to be safe." => {
            "Atelier Frequency 出现内部故障（日志中有详情）。稳妥起见，请重新打开 Atelier Frequency。"
        }
        // The plugin faces.
        "Low" => "低频",
        "Low mid" => "中低频",
        "Mid" => "中频",
        "High mid" => "中高频",
        "High" => "高频",
        "Gain reduction" => "增益衰减",
        "Limiting" => "限幅中",
        "Range ±{db} dB" => "范围 ±{db} dB",
        "A band is past 12 dB, so the graph shows the whole range" => "有频段超过 12 dB，因此图表显示完整范围",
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
            assert!(super::super::zh_hans_upstream::translate(key).is_none(), "{key:?} repeats an upstream catalog key");
        }
    }
}
