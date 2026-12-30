//! 界面语言：简体中文 / English。
//!
//! The companion app is written with English literals; `tr("...")` looks each literal up in the
//! Simplified-Chinese table ([`crate::i18n_zh::ZH`]) when the UI language is Chinese and returns
//! the original text otherwise. The table lives in `i18n_zh.rs` so it is easy to review and extend.
//!
//! 默认跟随系统：中文 Windows / `zh_*` 区域 → 简体中文，其余 → English。可在设置里用
//! `ui_language` = `"auto"` / `"zh-CN"` / `"en"` 覆盖。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiLanguage {
    English,
    Chinese,
}

const UNSET: u8 = 0;
const EN: u8 = 1;
const ZH: u8 = 2;

static CURRENT: AtomicU8 = AtomicU8::new(UNSET);

/// 操作系统界面语言：中文系统 → 简体中文。
pub fn system_language() -> UiLanguage {
    #[cfg(windows)]
    {
        // GetUserDefaultUILanguage: primary language id 0x04 = 中文（zh / zh-CN / zh-TW ...）。
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let lang = unsafe { GetUserDefaultUILanguage() } & 0x3FF;
        return if lang == 0x04 { UiLanguage::Chinese } else { UiLanguage::English };
    }
    #[cfg(not(windows))]
    {
        let locale = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LC_MESSAGES"))
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_default()
            .to_ascii_lowercase();
        if locale.starts_with("zh") { UiLanguage::Chinese } else { UiLanguage::English }
    }
}

/// Parse the `ui_language` setting. `None` for `"auto"` or anything unknown.
pub fn parse_setting(setting: &str) -> Option<UiLanguage> {
    match setting.trim().to_ascii_lowercase().as_str() {
        "zh" | "zh-cn" | "zh_cn" | "zh-hans" | "chinese" | "中文" | "简体中文" => Some(UiLanguage::Chinese),
        "en" | "en-us" | "en_us" | "english" => Some(UiLanguage::English),
        _ => None,
    }
}

/// Call once at startup with `AppConfig::ui_language`.
pub fn init(setting: &str) {
    set(parse_setting(setting).unwrap_or_else(system_language));
}

pub fn set(lang: UiLanguage) {
    CURRENT.store(
        match lang {
            UiLanguage::Chinese => ZH,
            UiLanguage::English => EN,
        },
        Ordering::Relaxed,
    );
}

/// 当前界面语言。`init()` 之前（例如单元测试）默认 English，保证英文断言不受系统语言影响；
/// 运行时由 `main()` 以 `ui_language = auto` 初始化，`auto` 才会去读系统语言。
pub fn current() -> UiLanguage {
    match CURRENT.load(Ordering::Relaxed) {
        ZH => UiLanguage::Chinese,
        _ => UiLanguage::English,
    }
}

pub fn is_chinese() -> bool {
    current() == UiLanguage::Chinese
}

/// 该中文界面文案（当前语言为中文时）。
pub fn zh(s: &str) -> Option<&'static str> {
    if !is_chinese() {
        return None;
    }
    let table = table();
    table.get(s).copied().or_else(|| {
        let trimmed = s.trim();
        (trimmed.len() != s.len()).then(|| table.get(trimmed).copied()).flatten()
    })
}

/// 界面文案：中文界面返回译文，其他语言原样返回。
pub fn tr(s: &str) -> String {
    zh(s).map(str::to_string).unwrap_or_else(|| s.to_string())
}

/// 界面文案的静态版本：只接受字符串字面量；中文界面返回翻译表中的 `&'static str`，否则原样返回。
/// 用于 `measure_text(&str)`、`label(&'static str)` 这类要求借用或 `'static` 的调用点。
pub fn tr_static(s: &'static str) -> &'static str {
    zh(s).unwrap_or(s)
}

/// 设置页里的语言名称（始终用该语言自己的写法）。
pub fn language_label(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::English => "English",
        UiLanguage::Chinese => "简体中文",
    }
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
        let mut map = HashMap::with_capacity(crate::i18n_zh::ZH.len());
        for (en, zh) in crate::i18n_zh::ZH {
            map.insert(*en, *zh);
        }
        map
    });
    &TABLE
}

/// Number of translated UI strings (used by tests and the About page).
pub fn translated_count() -> usize {
    crate::i18n_zh::ZH.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_and_detection_roundtrip() {
        assert_eq!(parse_setting("zh-CN"), Some(UiLanguage::Chinese));
        assert_eq!(parse_setting("en"), Some(UiLanguage::English));
        assert_eq!(parse_setting("auto"), None);
        assert_eq!(language_label(UiLanguage::Chinese), "简体中文");
    }

    #[test]
    fn english_mode_returns_the_original_text() {
        set(UiLanguage::English);
        assert_eq!(tr("Settings"), "Settings");
        assert!(!is_chinese());
    }

    #[test]
    fn chinese_mode_translates_known_strings() {
        set(UiLanguage::Chinese);
        assert_eq!(tr("Settings"), "设置");
        assert_eq!(tr("not a known string"), "not a known string");
        assert!(translated_count() > 0);
        set(UiLanguage::English);
    }
}