// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::sync::atomic::{AtomicU8, Ordering};

pub const APP_NAME: &str = "ImposeMatic GNUtenberg";

pub const FAMILY_NAME: &str = "ImposeMatic";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    De,
    En,
    Ja,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::De, Language::En, Language::Ja];

    pub fn code(self) -> &'static str {
        match self {
            Language::De => "de",
            Language::En => "en",
            Language::Ja => "ja",
        }
    }

    pub fn from_code(code: &str) -> Option<Language> {
        let code = code.trim().to_ascii_lowercase();
        let base = code.split(['_', '-', '.']).next().unwrap_or("");
        match base {
            "de" => Some(Language::De),
            "en" => Some(Language::En),
            "ja" => Some(Language::Ja),
            _ => None,
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Language::De => "Deutsch",
            Language::En => "English",
            Language::Ja => "日本語",
        }
    }
}

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

pub fn set_language(language: Language) {
    LANGUAGE.store(
        match language {
            Language::De => 0,
            Language::En => 1,
            Language::Ja => 2,
        },
        Ordering::Relaxed,
    );
}

thread_local! {
    static OVERRIDE: std::cell::Cell<Option<Language>> = const { std::cell::Cell::new(None) };
}

pub fn language() -> Language {
    if let Some(language) = OVERRIDE.with(|o| o.get()) {
        return language;
    }
    match LANGUAGE.load(Ordering::Relaxed) {
        1 => Language::En,
        2 => Language::Ja,
        _ => Language::De,
    }
}

pub fn with_language_override<T>(language: Language, body: impl FnOnce() -> T) -> T {
    let previous = OVERRIDE.with(|o| o.replace(Some(language)));
    let result = body();
    OVERRIDE.with(|o| o.set(previous));
    result
}

pub fn tr<S: Into<String>>(de: S, en: S, ja: S) -> String {
    match language() {
        Language::De => de.into(),
        Language::En => en.into(),
        Language::Ja => ja.into(),
    }
}

pub fn decimal_separator() -> char {
    if language() == Language::De { ',' } else { '.' }
}

pub fn decimal(value: f64, places: usize) -> String {
    let text = format!("{value:.places$}");
    if decimal_separator() == ',' {
        text.replace('.', ",")
    } else {
        text
    }
}

pub fn short_decimal(value: f64) -> String {
    let text = if value == value.round() {
        format!("{}", value as i64)
    } else {
        format!("{value:.1}")
    };
    if decimal_separator() == ',' {
        text.replace('.', ",")
    } else {
        text
    }
}

pub mod texts {
    use super::{FAMILY_NAME, tr};

    pub fn quoted(name: &str) -> String {
        tr(
            format!("„{name}“"),
            format!("“{name}”"),
            format!("“{name}”"),
        )
    }

    pub fn list<S: AsRef<str>>(items: &[S]) -> String {
        let separator = tr(", ", ", ", "、");
        items
            .iter()
            .map(|s| s.as_ref())
            .collect::<Vec<_>>()
            .join(&separator)
    }

    pub fn pages(count: usize) -> String {
        tr(
            format!("{count} {}", if count == 1 { "Seite" } else { "Seiten" }),
            format!("{count} {}", if count == 1 { "page" } else { "pages" }),
            format!("{count} ページ"),
        )
    }

    pub fn sheets(count: usize) -> String {
        tr(
            format!("{count} {}", if count == 1 { "Bogen" } else { "Bögen" }),
            format!("{count} {}", if count == 1 { "sheet" } else { "sheets" }),
            format!("シート {count} 枚"),
        )
    }

    pub fn print_sheets(count: usize) -> String {
        tr(
            format!(
                "{count} {}",
                if count == 1 {
                    "Druckbogen"
                } else {
                    "Druckbögen"
                }
            ),
            format!(
                "{count} {}",
                if count == 1 {
                    "press sheet"
                } else {
                    "press sheets"
                }
            ),
            format!("印刷用紙 {count} 枚"),
        )
    }

    pub fn leaves(count: usize) -> String {
        tr(
            format!("{count} {}", if count == 1 { "Blatt" } else { "Blätter" }),
            format!("{count} {}", if count == 1 { "leaf" } else { "leaves" }),
            format!("{count} 枚"),
        )
    }

    pub fn print_sheet(number: usize, total: usize) -> String {
        tr(
            format!("Druckbogen {number} von {total}"),
            format!("Press sheet {number} of {total}"),
            format!("印刷用紙 {number} / {total}"),
        )
    }

    pub fn sheet_in_signature(sheet: &str, total: &str) -> String {
        tr(
            format!("Bogen {sheet} von {total}"),
            format!("Sheet {sheet} of {total}"),
            format!("シート {sheet} / {total}"),
        )
    }

    pub fn signature(number: usize) -> String {
        tr(
            format!("Signatur {number}"),
            format!("Signature {number}"),
            format!("折丁 {number}"),
        )
    }

    pub fn leaf(number: usize, total: usize) -> String {
        tr(
            format!("Blatt {number} von {total}"),
            format!("Leaf {number} of {total}"),
            format!("{number} / {total} 枚目"),
        )
    }

    pub fn front() -> String {
        tr("Vorderseite", "Front", "表面")
    }

    pub fn back() -> String {
        tr("Rückseite", "Back", "裏面")
    }

    pub fn inserted_blank(position: usize) -> String {
        tr(
            format!("{position} · Leerseite"),
            format!("{position} · Blank page"),
            format!("{position} · 白ページ"),
        )
    }

    pub fn added_blank() -> String {
        tr(
            "Ergänzte Leerseite",
            "Added blank page",
            "自動追加の白ページ",
        )
    }

    pub fn blank() -> String {
        tr("leer", "blank", "白")
    }

    pub fn separations(list: &str) -> String {
        tr(
            format!("Farbauszüge: {list}"),
            format!("Separations: {list}"),
            format!("色版: {list}"),
        )
    }

    pub fn separations_all() -> String {
        separations(&tr("alle", "all", "すべて"))
    }

    pub fn process_color(index: usize) -> String {
        match index {
            0 => tr("Cyan", "Cyan", "シアン"),
            1 => tr("Magenta", "Magenta", "マゼンタ"),
            2 => tr("Gelb", "Yellow", "イエロー"),
            _ => tr("Schwarz", "Black", "ブラック"),
        }
    }

    pub fn cannot_open(path: &str) -> String {
        tr(
            format!("PDF kann nicht geöffnet werden: {path}"),
            format!("The PDF cannot be opened: {path}"),
            format!("PDF を開けません: {path}"),
        )
    }

    pub fn encrypted(file: &str) -> String {
        let q = quoted(file);
        tr(
            format!("{q} ist passwortgeschützt und kann nicht verarbeitet werden."),
            format!("{q} is password-protected and cannot be processed."),
            format!("{q}はパスワードで保護されているため、処理できません。"),
        )
    }

    pub fn missing_page(page: usize, file: &str, available: usize) -> String {
        let q = quoted(file);
        let have = pages(available);
        tr(
            format!("Seite {page} gibt es in {q} nicht mehr, die Datei hat {have}."),
            format!("Page {page} no longer exists in {q}; the file has {have}."),
            format!(
                "{q}に {page} ページ目はもうありません。このファイルは {available} ページです。"
            ),
        )
    }

    pub fn no_linked_pages() -> String {
        tr(
            "Die Liste enthält keine PDF-Seite.",
            "The list contains no PDF page.",
            "リストに PDF のページがありません。",
        )
    }

    pub fn unreadable_page(position: usize) -> String {
        tr(
            format!("Seite {position} der Liste lässt sich nicht ins Druck-PDF übernehmen."),
            format!("Page {position} of the list cannot be placed in the print PDF."),
            format!("リストの {position} ページ目を印刷用 PDF に配置できません。"),
        )
    }

    pub fn negative_thickness() -> String {
        tr(
            "Papierdicke darf nicht negativ sein.",
            "Paper thickness must not be negative.",
            "紙厚に負の値は指定できません。",
        )
    }

    pub fn negative_bleed() -> String {
        tr(
            "Anschnitt darf nicht negativ sein.",
            "Bleed must not be negative.",
            "塗り足しに負の値は指定できません。",
        )
    }

    pub fn cannot_create_output(path: &str) -> String {
        tr(
            format!("Das Druck-PDF kann nicht geschrieben werden: {path}"),
            format!("The print PDF cannot be written: {path}"),
            format!("印刷用 PDF を書き出せません: {path}"),
        )
    }

    pub fn empty_document() -> String {
        tr(
            "Das PDF hat keine Seiten.",
            "The PDF has no pages.",
            "この PDF にはページがありません。",
        )
    }

    pub fn no_signatures() -> String {
        tr(
            "Keine Signaturen angegeben.",
            "No signatures specified.",
            "折丁が指定されていません。",
        )
    }

    pub fn invalid_signature_size(size: i64) -> String {
        tr(
            format!("Signatur mit {size} Seiten: jede Signatur muss ein Vielfaches von 4 sein."),
            format!("Signature with {size} pages: every signature must be a multiple of 4."),
            format!("{size} ページの折丁: 折丁はすべて 4 の倍数にしてください。"),
        )
    }

    pub fn invalid_cross_signature_size(size: i64) -> String {
        tr(
            format!(
                "Signatur mit {size} Seiten: beim Kreuzfalz muss jede Signatur ein Vielfaches von 8 sein."
            ),
            format!(
                "Signature with {size} pages: with a cross fold, every signature must be a multiple of 8."
            ),
            format!("{size} ページの折丁: 十字折りでは、折丁はすべて 8 の倍数にしてください。"),
        )
    }

    pub fn signature_too_large(size: usize, max: usize) -> String {
        tr(
            format!("Signatur mit {size} Seiten: Eine Signatur fasst höchstens {max} Seiten."),
            format!("Signature with {size} pages: a signature holds at most {max} pages."),
            format!("{size} ページの折丁: 1 折丁は最大 {max} ページです。"),
        )
    }

    pub fn insufficient_capacity(total: usize, needed: usize) -> String {
        let missing = needed.saturating_sub(total);
        tr(
            format!(
                "Die Signaturen fassen {total} Seiten, nötig sind {needed}. Es fehlen mindestens {missing} Seiten."
            ),
            format!(
                "The signatures hold {total} pages, but {needed} are needed. At least {missing} {} missing.",
                if missing == 1 { "page is" } else { "pages are" }
            ),
            format!(
                "折丁に入るのは {total} ページですが、{needed} ページ必要です。少なくとも {missing} ページ足りません。"
            ),
        )
    }

    pub fn cannot_read(file: &str) -> String {
        let q = quoted(file);
        tr(
            format!("{q} kann nicht gelesen werden."),
            format!("{q} cannot be read."),
            format!("{q}を読み込めません。"),
        )
    }

    pub fn not_a_project(file: &str) -> String {
        let q = quoted(file);
        tr(
            format!("{q} ist kein {FAMILY_NAME}-Projekt."),
            format!("{q} is not a valid {FAMILY_NAME} project."),
            format!("{q}は {FAMILY_NAME} のプロジェクトではありません。"),
        )
    }

    pub fn newer_version(file: &str, version: i64, readable: i64) -> String {
        let q = quoted(file);
        tr(
            format!(
                "{q} wurde mit einer neueren Version von {FAMILY_NAME} gesichert (Dateiformat {version}, diese Version liest bis {readable}) und kann hier nicht geöffnet werden."
            ),
            format!(
                "{q} was saved with a newer version of {FAMILY_NAME} (file format {version}; this version reads up to {readable}) and cannot be opened here."
            ),
            format!(
                "{q}は新しいバージョンの {FAMILY_NAME} で保存されているため、開けません（ファイル形式 {version}、このバージョンで読めるのは {readable} まで）。"
            ),
        )
    }

    pub fn damaged(file: &str) -> String {
        let q = quoted(file);
        tr(
            format!("{q} ist beschädigt und kann nicht geöffnet werden."),
            format!("{q} is damaged and cannot be opened."),
            format!("{q}は壊れているため、開けません。"),
        )
    }

    pub fn cannot_write(file: &str, reason: &str) -> String {
        let q = quoted(file);
        tr(
            format!("{q} konnte nicht gesichert werden: {reason}"),
            format!("{q} could not be saved: {reason}"),
            format!("{q}を保存できませんでした: {reason}"),
        )
    }

    pub fn enter_thickness() -> String {
        tr(
            "Gültige Papierdicke (mm) eingeben",
            "Enter a valid paper thickness (mm)",
            "有効な紙厚（mm）を入力してください",
        )
    }

    pub fn enter_mark_length() -> String {
        tr(
            "Gültige Länge der Marken (mm) eingeben",
            "Enter a valid mark length (mm)",
            "トンボの有効な長さ（mm）を入力してください",
        )
    }

    pub fn enter_paper_size() -> String {
        tr(
            "Gültiges Papierformat (mm) eingeben",
            "Enter a valid paper size (mm)",
            "有効な用紙サイズ（mm）を入力してください",
        )
    }

    pub fn enter_offset() -> String {
        tr(
            "Gültigen Versatz (mm) eingeben",
            "Enter a valid offset (mm)",
            "有効なオフセット（mm）を入力してください",
        )
    }

    pub fn enter_mark_distance() -> String {
        tr(
            "Gültigen Abstand der Marken zur Seitenkante (mm) eingeben",
            "Enter a valid distance from the marks to the page edge (mm)",
            "トンボとページ端の有効な距離（mm）を入力してください",
        )
    }

    pub fn enter_info_distance() -> String {
        tr(
            "Gültigen Abstand der Seiteninfos zur Seitenkante (mm) eingeben",
            "Enter a valid distance from the page info to the page edge (mm)",
            "ページ情報とページ端の有効な距離（mm）を入力してください",
        )
    }

    pub fn enter_font_size() -> String {
        tr(
            "Gültige Schriftgröße (pt) eingeben",
            "Enter a valid font size (pt)",
            "有効な文字サイズ（pt）を入力してください",
        )
    }

    pub fn enter_opacity() -> String {
        tr(
            "Deckkraft zwischen 1 und 100 % eingeben",
            "Enter an opacity between 1 and 100%",
            "不透明度は 1〜100% の範囲で入力してください",
        )
    }

    pub fn enter_signature_mark_width() -> String {
        tr(
            "Gültige Breite der Signaturmarke (mm) eingeben",
            "Enter a valid width for the collating mark (mm)",
            "丁合マークの有効な幅（mm）を入力してください",
        )
    }

    pub fn enter_head_gap() -> String {
        tr(
            "Gültigen Kopfsteg (mm) eingeben",
            "Enter a valid head gap (mm)",
            "有効な天の間隔（mm）を入力してください",
        )
    }

    pub fn enter_column_gap() -> String {
        tr(
            "Gültigen Spaltenabstand (mm) eingeben",
            "Enter a valid column gap (mm)",
            "有効な列の間隔（mm）を入力してください",
        )
    }

    pub fn enter_row_gap() -> String {
        tr(
            "Gültigen Zeilenabstand (mm) eingeben",
            "Enter a valid row gap (mm)",
            "有効な行の間隔（mm）を入力してください",
        )
    }

    pub fn enter_bleed() -> String {
        tr(
            "Gültigen Anschnitt (mm) eingeben",
            "Enter a valid bleed (mm)",
            "有効な塗り足し（mm）を入力してください",
        )
    }

    pub fn parenthesized(text: &str) -> String {
        tr(
            format!(" ({text})"),
            format!(" ({text})"),
            format!("（{text}）"),
        )
    }

    pub fn no_profile() -> String {
        tr("kein Profil", "no profile", "プロファイルなし")
    }

    pub fn different_profiles<S: AsRef<str>>(groups: &[(Option<String>, Vec<S>)]) -> String {
        let list = groups
            .iter()
            .map(|(profile, files)| {
                let name = profile.clone().unwrap_or_else(no_profile);
                name + &parenthesized(&self::list(files))
            })
            .collect::<Vec<_>>()
            .join(" · ");
        tr(
            format!(
                "Unterschiedliche Ausgabeprofile: {list}. Das Druck-PDF übernimmt das \
                 Ausgabeprofil des ersten PDFs, ohne PDF/X-Kennzeichnung."
            ),
            format!(
                "Different output profiles: {list}. The print PDF takes the output \
                 profile of the first PDF, without a PDF/X label."
            ),
            format!(
                "出力プロファイルが異なります: {list}。印刷用 PDF には、\
                 最初の PDF の出力プロファイルが使われ、PDF/X の表示は付きません。"
            ),
        )
    }

    pub fn format_group(id: &str) -> String {
        match id {
            "din" => tr("DIN A", "ISO A", "A 判"),
            "iso-b" => tr("DIN B", "ISO B", "B 判（ISO）"),
            "jis" => tr("JIS B", "JIS B", "B 判（JIS）"),
            "us" => tr("USA", "US", "米国"),
            "other" => tr("Sonstige", "Other", "その他"),
            other => other.to_string(),
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::{Language, set_language};
    use std::sync::{Mutex, MutexGuard};

    static LOCK: Mutex<()> = Mutex::new(());

    pub struct LanguageGuard {
        _lock: MutexGuard<'static, ()>,
    }

    impl Drop for LanguageGuard {
        fn drop(&mut self) {
            set_language(Language::De);
        }
    }

    pub fn with_language(language: Language) -> LanguageGuard {
        let lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_language(language);
        LanguageGuard { _lock: lock }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::with_language;
    use super::*;

    #[test]
    fn language_codes() {
        assert_eq!(Language::from_code("de_DE.UTF-8"), Some(Language::De));
        assert_eq!(Language::from_code("en-US"), Some(Language::En));
        assert_eq!(Language::from_code("ja"), Some(Language::Ja));
        assert_eq!(Language::from_code("fr"), None);
    }

    #[test]
    fn three_languages() {
        let _g = with_language(Language::De);
        assert_eq!(texts::pages(1), "1 Seite");
        assert_eq!(texts::quoted("a.pdf"), "„a.pdf“");
        assert_eq!(decimal(2.5, 1), "2,5");
        drop(_g);
        let _g = with_language(Language::En);
        assert_eq!(texts::pages(3), "3 pages");
        assert_eq!(texts::quoted("a.pdf"), "“a.pdf”");
        assert_eq!(decimal(2.5, 1), "2.5");
        assert_eq!(
            texts::insufficient_capacity(32, 33),
            "The signatures hold 32 pages, but 33 are needed. At least 1 page is missing."
        );
        drop(_g);
        let _g = with_language(Language::Ja);
        assert_eq!(texts::list(&["a", "b"]), "a、b");
        assert_eq!(texts::print_sheet(7, 10), "印刷用紙 7 / 10");
        assert_eq!(
            texts::separations(&texts::list(&[
                texts::process_color(0),
                texts::process_color(3)
            ])),
            "色版: シアン、ブラック"
        );
    }
}
