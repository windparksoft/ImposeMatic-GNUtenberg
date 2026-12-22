// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use imposematic_core::i18n::{APP_NAME, FAMILY_NAME, texts, tr};

pub fn auto() -> String {
    tr("Auto", "Auto", "自動")
}
pub fn off() -> String {
    tr("Aus", "Off", "オフ")
}
pub fn manual() -> String {
    tr("Manuell", "Manual", "手動")
}
pub fn ok() -> String {
    "OK".to_string()
}
pub fn cancel() -> String {
    tr("Abbrechen", "Cancel", "キャンセル")
}
pub fn update() -> String {
    tr("Aktualisieren", "Update", "更新")
}
pub fn width() -> String {
    tr("Breite", "Width", "幅")
}
pub fn blank_page() -> String {
    tr("Leerseite", "Blank page", "白ページ")
}
pub fn pdf_links() -> String {
    tr("PDF Links", "PDF Links", "PDF リンク")
}
pub fn show_in_folder() -> String {
    tr("Im Ordner zeigen", "Show in Folder", "フォルダに表示")
}

pub fn drop_here() -> String {
    tr(
        "PDF hierher ziehen",
        "Drag a PDF here",
        "PDF をここにドラッグ",
    )
}
pub fn or_choose() -> String {
    tr("oder auswählen", "or choose a file", "またはファイルを選択")
}
pub fn new_project() -> String {
    tr("Neu", "New", "新規")
}
pub fn open() -> String {
    tr("Öffnen…", "Open…", "開く…")
}
pub fn open_recent() -> String {
    tr("Benutzte Dokumente", "Open Recent", "最近使った項目を開く")
}
pub fn clear_recent() -> String {
    tr("Einträge löschen", "Clear Menu", "メニューを消去")
}
pub fn save() -> String {
    tr("Sichern", "Save", "保存")
}
pub fn save_as() -> String {
    tr("Sichern unter…", "Save As…", "別名で保存…")
}
pub fn export_menu() -> String {
    tr(
        "Druck-PDF exportieren…",
        "Export Print PDF…",
        "印刷用 PDF を書き出す…",
    )
}
pub fn menu() -> String {
    tr("Menü", "Menu", "メニュー")
}
pub fn shortcut(key: &str, shift: bool) -> String {
    if cfg!(target_os = "macos") {
        return format!("{}⌘{key}", if shift { "⇧" } else { "" });
    }
    let (ctrl, shift_name) = (tr("Strg", "Ctrl", "Ctrl"), tr("Umschalt", "Shift", "Shift"));
    if shift {
        format!("{ctrl}+{shift_name}+{key}")
    } else {
        format!("{ctrl}+{key}")
    }
}
pub fn untitled() -> String {
    tr("Ohne Titel", "Untitled", "名称未設定")
}
pub fn project_file_type() -> String {
    tr(
        format!("{FAMILY_NAME}-Projekt"),
        format!("{FAMILY_NAME} Project"),
        format!("{FAMILY_NAME} プロジェクト"),
    )
}
pub fn remove_pdf() -> String {
    tr("PDF entfernen", "Remove PDF", "PDF を取り除く")
}
pub fn remove_all_pdfs() -> String {
    tr(
        "Alle PDFs entfernen",
        "Remove all PDFs",
        "すべての PDF を取り除く",
    )
}
pub fn links_subtitle() -> String {
    tr(
        "Reihenfolge, Leerseiten, mehrere PDFs",
        "Order, blank pages, multiple PDFs",
        "順序、白ページ、複数の PDF",
    )
}
pub fn links_changed_short() -> String {
    tr(
        "Dateien geändert, jetzt aktualisieren",
        "Files changed, update now",
        "ファイルが変更されました。更新してください",
    )
}
pub fn links_help() -> String {
    let key = shortcut("L", false);
    tr(
        format!("Seiten ordnen, Leerseiten einfügen, weitere PDFs hinzufügen ({key})"),
        format!("Arrange pages, insert blank pages, add more PDFs ({key})"),
        format!("ページの並べ替え、白ページの挿入、PDF の追加（{key}）"),
    )
}
pub fn file_and_more(file: &str, more: usize) -> String {
    tr(
        format!("{file} + {more} weitere"),
        format!("{file} + {more} more"),
        format!("{file} ほか {more} 件"),
    )
}
pub fn only_blank_pages() -> String {
    tr("Nur Leerseiten", "Blank pages only", "白ページのみ")
}

pub fn bleed_amount(mm: &str) -> String {
    tr(
        format!("{mm} mm Anschnitt"),
        format!("{mm} mm bleed"),
        format!("塗り足し {mm} mm"),
    )
}
pub fn no_bleed() -> String {
    tr("kein Anschnitt", "no bleed", "塗り足しなし")
}

pub fn binding_and_fold() -> String {
    tr("Bindung & Falz", "Binding & Fold", "製本と折り")
}
pub fn zine() -> String {
    tr("Zine", "Zine", "ZINE")
}
pub fn sewn() -> String {
    tr("Fadenheftung", "Sewn binding", "糸かがり綴じ")
}
pub fn perfect() -> String {
    tr("Klebebindung", "Perfect binding", "無線綴じ")
}

pub fn zine_hint() -> String {
    tr(
        "Eine Signatur aus ineinandergesteckten Bögen, im Falz geheftet",
        "One signature of nested sheets, stitched through the fold",
        "重ねたシートを 1 つの折丁にまとめ、折り目で綴じます",
    )
}
pub fn sewn_hint() -> String {
    tr(
        "Mehrere Signaturen, mit Faden zum Buchblock geheftet",
        "Several signatures, sewn with thread into a book block",
        "複数の折丁を糸でかがり、1 冊にまとめます",
    )
}
pub fn perfect_hint() -> String {
    tr(
        "Einzelblätter, am Rücken verklebt",
        "Single leaves, glued at the spine",
        "1 枚ずつの紙を背で糊付けします",
    )
}

pub fn odd_page_count() -> String {
    tr(
        "1 Leerseite wird ergänzt, weil die Anzahl der Seiten ungerade ist.",
        "1 blank page is added because the number of pages is odd.",
        "ページ数が奇数のため、白ページを 1 ページ追加します。",
    )
}

pub fn single_fold() -> String {
    tr("Einfachfalz", "Single fold", "二つ折り")
}
pub fn cross_fold() -> String {
    tr("Kreuzfalz", "Cross fold", "十字折り")
}
pub fn fronts_only() -> String {
    tr("Nur Vorderseiten", "Front sides only", "表面のみ")
}
pub fn fronts_only_subtitle() -> String {
    tr(
        "einseitiger Druck, jede Seite ein Blatt",
        "Single-sided printing, one leaf per page",
        "片面印刷、1 ページにつき 1 枚",
    )
}

pub fn pages_per_sheet(count: usize) -> String {
    tr(
        format!("{count} Seiten je Bogen"),
        format!("{count} pages per sheet"),
        format!("1 シートに {count} ページ"),
    )
}
pub fn fold_once() -> String {
    tr(
        "Einmal längs am Bund falzen.",
        "Fold once lengthwise at the spine.",
        "背の位置で縦に 1 回折ります。",
    )
}
pub fn fold_twice() -> String {
    tr(
        "Erst quer am Kopf, dann längs am Bund falzen.",
        "Fold across at the head first, then lengthwise at the spine.",
        "まず天で横に折り、次に背で縦に折ります。",
    )
}

pub fn signatures() -> String {
    tr("Signaturen", "Signatures", "折丁")
}
pub fn per_signature_prefix() -> String {
    tr("à", "", "各")
}
pub fn per_signature_suffix() -> String {
    tr("Seiten", "pages each", "ページ")
}
pub fn signature_pages_unit() -> String {
    tr("Seiten", "pages", "ページ")
}
pub fn auto_split() -> String {
    tr("Auto-Split", "Auto-Split", "自動分割")
}
pub fn auto_split_hint(cross: bool) -> String {
    if cross {
        tr(
            "Seiten je Signatur für den Auto-Split (Vielfaches von 8)",
            "Pages per signature for Auto-Split (multiple of 8)",
            "自動分割での 1 折丁あたりのページ数（8 の倍数）",
        )
    } else {
        tr(
            "Seiten je Signatur für den Auto-Split",
            "Pages per signature for Auto-Split",
            "自動分割での 1 折丁あたりのページ数",
        )
    }
}

pub fn per_signature_invalid(multiple: usize) -> String {
    tr(
        format!("Die Seiten je Signatur müssen ein Vielfaches von {multiple} sein."),
        format!("The pages per signature must be a multiple of {multiple}."),
        format!("1 折丁あたりのページ数は {multiple} の倍数にしてください。"),
    )
}
pub fn cross_needs_eight() -> String {
    tr(
        "Beim Kreuzfalz trägt ein Bogen 8 Seiten, jede Signatur muss ein Vielfaches von 8 sein.",
        "With a cross fold, a sheet carries 8 pages; every signature must be a multiple of 8.",
        "十字折りでは 1 シートが 8 ページになるため、折丁はすべて 8 の倍数にしてください。",
    )
}
pub fn blanks_for_multiple(blanks: usize, page_count: usize, multiple: usize) -> String {
    tr(
        if blanks == 1 {
            format!(
                "1 Leerseite wird ergänzt, weil die Anzahl der Seiten ({page_count}) nicht durch {multiple} teilbar ist."
            )
        } else {
            format!(
                "{blanks} Leerseiten werden ergänzt, weil die Anzahl der Seiten ({page_count}) nicht durch {multiple} teilbar ist."
            )
        },
        if blanks == 1 {
            format!(
                "1 blank page is added because the number of pages ({page_count}) is not divisible by {multiple}."
            )
        } else {
            format!(
                "{blanks} blank pages are added because the number of pages ({page_count}) is not divisible by {multiple}."
            )
        },
        format!(
            "ページ数（{page_count}）が {multiple} で割り切れないため、白ページを {blanks} ページ追加します。"
        ),
    )
}
pub fn blanks_for_capacity(blanks: usize, capacity: usize) -> String {
    let (de, en) = if blanks == 1 {
        ("Leerseite", "page")
    } else {
        ("Leerseiten", "pages")
    };
    tr(
        format!("{blanks} weitere {de}, weil die Signaturen {capacity} Seiten fassen."),
        format!("{blanks} more blank {en} because the signatures hold {capacity} pages."),
        format!("折丁に {capacity} ページ入るため、さらに白ページを {blanks} ページ追加します。"),
    )
}
pub fn uneven_signatures(sheet_pages: usize) -> String {
    tr(
        format!(
            "Signaturen sollten sich idealerweise nur um einen Bogen ({sheet_pages} Seiten) unterscheiden. Die hervorgehobene Signatur weicht stärker ab."
        ),
        format!(
            "Ideally, signatures differ by no more than one sheet ({sheet_pages} pages). The highlighted signature deviates more."
        ),
        format!(
            "折丁どうしの差は、できれば 1 シート（{sheet_pages} ページ）までにしてください。強調表示の折丁は、それより差が大きくなっています。"
        ),
    )
}
pub fn remove_signature() -> String {
    tr("Signatur entfernen", "Remove signature", "折丁を削除")
}
pub fn drag_to_reorder() -> String {
    tr(
        "Zum Umsortieren ziehen",
        "Drag to reorder",
        "ドラッグして並べ替え",
    )
}
pub fn add_signature() -> String {
    tr("Signatur hinzufügen", "Add signature", "折丁を追加")
}

pub fn dimensions() -> String {
    tr("Maße", "Dimensions", "寸法")
}
pub fn paper_size() -> String {
    tr("Papierformat", "Paper size", "用紙サイズ")
}
pub fn bleed() -> String {
    tr("Anschnitt", "Bleed", "塗り足し")
}
pub fn paper_thickness() -> String {
    tr("Papierdicke", "Paper thickness", "紙厚")
}
pub fn for_creep() -> String {
    tr("für Bundzuwachs", "For creep", "クリープ補正用")
}

pub fn no_head_gap() -> String {
    tr(
        "Ohne Kopfsteg liegt der Falz auf der Seitenkante, beim Beschnitt verkürzt sich \
         die Seitenhöhe. Inhalt und Anschnitt am Kopf entsprechend anlegen.",
        "Without a head gap, the fold lies on the page edge, and trimming shortens the \
         page height. Set up content and bleed at the head accordingly.",
        "天の間隔がないと折り目がページの端に重なり、断裁でページの高さが\
         短くなります。天側の内容と塗り足しは、それを見込んで作成してください。",
    )
}

pub fn content_larger_than_sheet() -> String {
    tr(
        "Der Inhalt ist größer als der Druckbogen. Das Druck-PDF endet an der Papierkante.",
        "The content is larger than the press sheet. The print PDF ends at the paper edge.",
        "内容が印刷用紙より大きくなっています。印刷用 PDF は用紙の端で切れます。",
    )
}

pub fn marks() -> String {
    tr("Marken", "Marks", "トンボ")
}
pub fn crop_marks() -> String {
    tr("Schnittmarken", "Crop marks", "断裁トンボ")
}
pub fn fold_marks() -> String {
    tr("Falzmarken", "Fold marks", "折りトンボ")
}

pub fn fold_marks_subtitle(cross: bool) -> String {
    if cross {
        tr(
            "gestrichelt, an Kopf und Bund",
            "Dashed, at head and spine",
            "破線、天と背の位置",
        )
    } else {
        tr(
            "gestrichelt, am Bund",
            "Dashed, at the spine",
            "破線、背の位置",
        )
    }
}

pub fn experimental() -> String {
    tr("Experimentell", "Experimental", "試験機能")
}
pub fn duplex_flip() -> String {
    tr("Duplex-Wenden", "Duplex flip", "両面印刷の反転")
}
pub fn duplex_flip_subtitle() -> String {
    tr(
        "Wendeachse beim Duplexdruck",
        "Flip axis for duplex printing",
        "両面印刷で裏返す辺",
    )
}
pub fn long_edge() -> String {
    tr("Lange Kante", "Long edge", "長辺")
}
pub fn short_edge() -> String {
    tr("Kurze Kante", "Short edge", "短辺")
}
pub fn right_binding() -> String {
    tr("Bindung rechts", "Right binding", "右綴じ")
}
pub fn right_binding_subtitle() -> String {
    tr(
        "Leserichtung von rechts nach links",
        "Reading direction right to left",
        "右から左へ読み進める向き",
    )
}

pub fn head_gap() -> String {
    tr("Kopfsteg", "Head gap", "天の間隔")
}
pub fn head_gap_auto_subtitle() -> String {
    tr("2 × Anschnitt", "2 × bleed", "塗り足し × 2")
}

pub fn fold_cross() -> String {
    tr("Falzkreuz", "Fold cross", "折り十字")
}
pub fn fold_cross_subtitle() -> String {
    tr(
        "Mitte des Kopfstegs, wenn Platz ist",
        "Center of the head gap, if there is room",
        "天の間隔の中央（余裕がある場合）",
    )
}
pub fn signature_mark() -> String {
    tr("Signaturmarke", "Collating mark", "丁合マーク")
}
pub fn signature_mark_subtitle() -> String {
    tr(
        "Flattermarke im Kopfsteg",
        "Stepped mark in the head gap",
        "天の間隔に入れる背標",
    )
}
pub fn opacity() -> String {
    tr("Deckkraft", "Opacity", "不透明度")
}
pub fn distance() -> String {
    tr("Abstand", "Distance", "距離")
}
pub fn to_page_edge() -> String {
    tr("zur Seitenkante", "To page edge", "ページ端から")
}
pub fn length() -> String {
    tr("Länge", "Length", "長さ")
}

pub fn page_info() -> String {
    tr("Seiteninfos", "Page info", "ページ情報")
}
pub fn print_page_info() -> String {
    tr(
        "Auf den Bogen drucken",
        "Print on the sheet",
        "シートに印刷",
    )
}
pub fn print_page_info_subtitle() -> String {
    tr(
        "Dateiname · Datum · Seitenzahl",
        "File name · Date · Page number",
        "ファイル名 · 日付 · ページ番号",
    )
}
pub fn info_line() -> String {
    tr(
        "Infozeile am Rand",
        "Info line in the margin",
        "余白の情報行",
    )
}
pub fn page_numbers() -> String {
    tr(
        "Seitenzahl je Seite",
        "Page number on each page",
        "各ページのページ番号",
    )
}
pub fn font_size() -> String {
    tr("Schriftgröße", "Font size", "文字サイズ")
}

pub fn custom_paper() -> String {
    tr("Eigenes Format", "Custom size", "カスタムサイズ")
}
pub fn width_by_height() -> String {
    tr("Breite × Höhe", "Width × height", "幅 × 高さ")
}
pub fn height() -> String {
    tr("Höhe", "Height", "高さ")
}

pub fn multiple_up() -> String {
    tr("Mehrfachnutzen", "Multi-up", "多面付け")
}
pub fn n_up() -> String {
    tr("N-Up", "N-Up", "N-Up")
}
pub fn n_up_hint() -> String {
    tr(
        "Jeder Nutzen auf dem Druckbogen trägt dieselben Seiten.",
        "Every unit on the press sheet carries the same pages.",
        "印刷用紙のすべての面に同じページを配置します。",
    )
}
pub fn cut_and_stack() -> String {
    tr("Cut & Stack", "Cut & Stack", "Cut & Stack")
}
pub fn cut_and_stack_hint() -> String {
    tr(
        "Nach dem Schneiden ergeben die Stapel übereinandergelegt die Reihenfolge.",
        "After cutting, the stacks placed on top of each other give the order.",
        "断裁後、束を重ねるとページ順になります。",
    )
}
pub fn count_automatically() -> String {
    tr(
        "Anzahl automatisch",
        "Count automatically",
        "面数を自動設定",
    )
}
pub fn count_automatically_subtitle() -> String {
    tr(
        "so viele, wie aufs Papierformat passen",
        "As many as fit on the paper size",
        "用紙サイズに収まるだけ",
    )
}
pub fn only_with_fixed_paper() -> String {
    tr(
        "nur mit festem Papierformat",
        "Only with a fixed paper size",
        "用紙サイズを指定した場合のみ",
    )
}
pub fn units() -> String {
    tr("Nutzen", "Units", "面数")
}
pub fn columns_by_rows() -> String {
    tr("Spalten × Zeilen", "Columns × rows", "列 × 行")
}
pub fn columns() -> String {
    tr("Spalten", "Columns", "列")
}
pub fn rows() -> String {
    tr("Zeilen", "Rows", "行")
}
pub fn column_gap() -> String {
    tr("Spaltenabstand", "Column gap", "列の間隔")
}
pub fn row_gap() -> String {
    tr("Zeilenabstand", "Row gap", "行の間隔")
}
pub fn unit_marks() -> String {
    tr(
        "Nutzen-Schnittmarken",
        "Unit crop marks",
        "面ごとの断裁トンボ",
    )
}
pub fn unit_marks_subtitle() -> String {
    tr(
        "innengerichtet, je Nutzen",
        "Pointing inward, on each unit",
        "内向き、各面に",
    )
}

pub fn offset() -> String {
    tr("Versatz", "Offset", "オフセット")
}
pub fn offset_subtitle() -> String {
    tr(
        "+X rechts, +Y oben (mm)",
        "+X right, +Y up (mm)",
        "+X 右、+Y 上（mm）",
    )
}

pub fn no_pdf_loaded() -> String {
    tr(
        "Kein PDF geladen",
        "No PDF loaded",
        "PDF が読み込まれていません",
    )
}
pub fn links_problem(problem: &str) -> String {
    format!("{}: {problem}", pdf_links())
}
pub fn links_changed() -> String {
    tr(
        "PDF Links: Dateien wurden geändert, jetzt aktualisieren",
        "PDF Links: files have changed, update now",
        "PDF リンク: ファイルが変更されました。更新してください",
    )
}
pub fn links_updated() -> String {
    tr(
        "PDF Links aktualisiert, jetzt die Vorschau prüfen und erneut exportieren",
        "PDF Links updated; check the preview and export again",
        "PDF リンクを更新しました。プレビューを確認して、もう一度書き出してください",
    )
}
pub fn assigned(assigned: usize, total: usize) -> String {
    let missing = total.saturating_sub(assigned);
    tr(
        format!("{assigned} von {total} Seiten zugewiesen, {missing} fehlen"),
        format!("{assigned} of {total} pages assigned, {missing} missing"),
        format!("{total} ページ中 {assigned} ページを割り当て済み、{missing} ページ不足"),
    )
}
pub fn perfect_binding_part() -> String {
    tr("Klebebindung", "perfect binding", "無線綴じ")
}
pub fn cross_fold_part() -> String {
    tr("Kreuzfalz", "cross fold", "十字折り")
}
pub fn single_sided() -> String {
    tr("einseitig", "single-sided", "片面")
}
pub fn double_sided() -> String {
    tr("doppelseitig", "double-sided", "両面")
}
pub fn copies(count: usize) -> String {
    tr(
        format!("{count} Exemplare"),
        if count == 1 {
            format!("{count} copy")
        } else {
            format!("{count} copies")
        },
        format!("{count} 部"),
    )
}
pub fn blanks(count: usize) -> String {
    tr(
        format!("{count} leer"),
        format!("{count} blank"),
        format!("白ページ {count}"),
    )
}
pub fn export() -> String {
    tr(
        "Druck-PDF exportieren",
        "Export Print PDF",
        "印刷用 PDF を書き出す",
    )
}
pub fn exporting_button() -> String {
    tr("Wird exportiert…", "Exporting…", "書き出し中…")
}
pub fn exporting() -> String {
    tr(
        "Druck-PDF wird exportiert…",
        "Exporting the print PDF…",
        "印刷用 PDF を書き出しています…",
    )
}
pub fn exported(
    file: &str,
    print_sheets: usize,
    size: &str,
    signatures: &[usize],
    leaves: usize,
    bleed: &str,
) -> String {
    let sizes = texts::list(
        &signatures
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
    );
    let sheets = texts::print_sheets(print_sheets);
    let leaves = texts::leaves(leaves);
    if signatures.is_empty() {
        tr(
            format!(
                "Exportiert: {file} · {sheets} je {size} (Klebebindung, {leaves}, Anschnitt: {bleed} mm)"
            ),
            format!(
                "Exported: {file} · {sheets} at {size} (perfect binding, {leaves}, bleed: {bleed} mm)"
            ),
            format!(
                "書き出し完了: {file} · {sheets}、各 {size}（無線綴じ、{leaves}、塗り足し: {bleed} mm）"
            ),
        )
    } else {
        tr(
            format!(
                "Exportiert: {file} · {sheets} je {size} (Signaturen: {sizes}, Anschnitt: {bleed} mm)"
            ),
            format!(
                "Exported: {file} · {sheets} at {size} (signatures: {sizes}, bleed: {bleed} mm)"
            ),
            format!(
                "書き出し完了: {file} · {sheets}、各 {size}（折丁: {sizes}、塗り足し: {bleed} mm）"
            ),
        )
    }
}
pub fn error(message: &str) -> String {
    tr(
        format!("Fehler: {message}"),
        format!("Error: {message}"),
        format!("エラー: {message}"),
    )
}
pub fn does_not_fit(format: &str) -> String {
    tr(
        format!("passt nicht auf {format}"),
        format!("does not fit {format}"),
        format!("{format} に収まりません"),
    )
}
pub fn does_not_fit_help() -> String {
    tr(
        "Der Druckbogen passt auf keines der Papierformate, die in den Einstellungen \
         gewählt sind. Das Druck-PDF lässt sich trotzdem exportieren.",
        "The press sheet does not fit any of the paper sizes selected in Settings. The \
         print PDF can still be exported.",
        "印刷用紙が、設定で選択したどの用紙サイズにも収まりません。\
         印刷用 PDF はそのまま書き出せます。",
    )
}
pub fn content_too_large() -> String {
    tr(
        "Inhalt größer als der Druckbogen",
        "content larger than the press sheet",
        "内容が印刷用紙より大きい",
    )
}
pub fn content_too_large_help() -> String {
    tr(
        "Der Inhalt ragt über das gewählte Papierformat hinaus. Das Druck-PDF endet an der Papierkante.",
        "The content extends beyond the selected paper size. The print PDF ends at the paper edge.",
        "内容が選択した用紙サイズからはみ出しています。印刷用 PDF は用紙の端で切れます。",
    )
}
pub fn not_a_pdf(file: &str, more: usize) -> String {
    let q = texts::quoted(file);
    if more == 0 {
        tr(
            format!("{q} ist kein PDF"),
            format!("{q} is not a PDF"),
            format!("{q} は PDF ではありません"),
        )
    } else {
        tr(
            format!("{q} und {more} weitere sind keine PDFs"),
            format!("{q} and {more} more are not PDFs"),
            format!("{q} ほか {more} 件は PDF ではありません"),
        )
    }
}

pub fn sheet_preview() -> String {
    tr("Bogen-Vorschau", "Sheet Preview", "シートプレビュー")
}
pub fn preview_after_loading() -> String {
    tr(
        "Vorschau erscheint nach dem Laden",
        "The preview appears once a PDF is loaded",
        "PDF を読み込むとプレビューが表示されます",
    )
}
pub fn reset_zoom() -> String {
    let key = shortcut("0", false);
    tr(
        format!("Doppelklick oder {key}: Zoom zurücksetzen"),
        format!("Double-click or {key}: reset zoom"),
        format!("ダブルクリックまたは {key}: ズームをリセット"),
    )
}
pub fn signature_of(number: usize, total: usize) -> String {
    tr(
        format!("Signatur {number} von {total}"),
        format!("Signature {number} of {total}"),
        format!("折丁 {number} / {total}"),
    )
}
pub fn percent(value: i64) -> String {
    tr(
        format!("{value} %"),
        format!("{value}%"),
        format!("{value}%"),
    )
}
pub fn page_label(number: usize) -> String {
    tr(
        format!("S. {number}"),
        format!("p. {number}"),
        format!("p. {number}"),
    )
}
pub fn zoom_out() -> String {
    tr("Verkleinern", "Zoom Out", "縮小")
}
pub fn zoom_in() -> String {
    tr("Vergrößern", "Zoom In", "拡大")
}
pub fn previous_signature() -> String {
    tr("Vorige Signatur", "Previous Signature", "前の折丁")
}
pub fn next_signature() -> String {
    tr("Nächste Signatur", "Next Signature", "次の折丁")
}
pub fn previous_print_sheet() -> String {
    tr("Voriger Druckbogen", "Previous Press Sheet", "前の印刷用紙")
}
pub fn next_print_sheet() -> String {
    tr("Nächster Druckbogen", "Next Press Sheet", "次の印刷用紙")
}
pub fn pdfium_missing() -> String {
    tr(
        "PDFium nicht gefunden: die Vorschau zeigt nur die Anordnung der Seiten",
        "PDFium not found: the preview shows only the page arrangement",
        "PDFium が見つからないため、プレビューにはページの配置だけを表示します",
    )
}

pub fn links_window_title(project: Option<&str>) -> String {
    match project {
        Some(project) => format!("{} — {project}", pdf_links()),
        None => pdf_links(),
    }
}
pub fn update_help() -> String {
    tr(
        "Alle verknüpften PDFs neu einlesen, die Reihenfolge der Liste bleibt",
        "Reload all linked PDFs; the order of the list is kept",
        "リンクしたすべての PDF を読み込み直します。リストの順序は変わりません",
    )
}
pub fn add_pdf() -> String {
    "PDF".to_string()
}
pub fn add_pdf_help() -> String {
    tr(
        "PDFs hinter der markierten Zeile hinzufügen, sonst am Ende",
        "Add PDFs after the selected row, otherwise at the end",
        "選択した行の後ろに PDF を追加（選択がなければ末尾）",
    )
}
pub fn blank_page_button() -> String {
    tr("Leerseite", "Blank Page", "白ページ")
}
pub fn blank_page_help() -> String {
    tr(
        "Leerseite hinter der markierten Zeile einfügen, sonst am Ende",
        "Insert a blank page after the selected row, otherwise at the end",
        "選択した行の後ろに白ページを挿入（選択がなければ末尾）",
    )
}
pub fn remove() -> String {
    tr("Entfernen", "Remove", "削除")
}
pub fn remove_help() -> String {
    tr(
        "Markierte Zeilen aus der Liste entfernen",
        "Remove the selected rows from the list",
        "選択した行をリストから削除",
    )
}
pub fn undo_help() -> String {
    let key = shortcut("Z", false);
    tr(
        format!("Widerrufen ({key})"),
        format!("Undo ({key})"),
        format!("取り消す（{key}）"),
    )
}
pub fn reference(width: &str, height: &str, bleed: &str) -> String {
    let bleed = bleed_amount(bleed);
    tr(
        format!("Referenz {width} × {height} mm · {bleed}"),
        format!("Reference {width} × {height} mm · {bleed}"),
        format!("基準 {width} × {height} mm · {bleed}"),
    )
}
pub fn drop_pdfs() -> String {
    tr(
        "PDFs hierher ziehen",
        "Drag PDFs here",
        "PDF をここにドラッグ",
    )
}
pub fn or_add_pdfs() -> String {
    tr(
        "oder über „+ PDF“ hinzufügen",
        "or add them with “+ PDF”",
        "または“+ PDF”で追加",
    )
}
pub fn links_summary(pages: usize, files: usize) -> String {
    let pdfs = if files == 1 { "PDF" } else { "PDFs" };
    tr(
        format!("{} · {files} {pdfs}", texts::pages(pages)),
        format!("{} · {files} {pdfs}", texts::pages(pages)),
        format!("{} · PDF {files} 個", texts::pages(pages)),
    )
}
pub fn no_pages() -> String {
    tr("Keine Seiten", "No pages", "ページなし")
}

fn quoted_names(names: &[String]) -> String {
    texts::list(&names.iter().map(|n| texts::quoted(n)).collect::<Vec<_>>())
}
pub fn not_found(names: &[String]) -> String {
    let names = quoted_names(names);
    tr(
        format!("{names} nicht gefunden"),
        format!("{names} not found"),
        format!("{names}が見つかりません"),
    )
}
pub fn not_readable(names: &[String]) -> String {
    let names = quoted_names(names);
    tr(
        format!("{names} nicht lesbar"),
        format!("{names} cannot be read"),
        format!("{names}を読み込めません"),
    )
}
pub fn rows_without_page(count: usize) -> String {
    tr(
        format!(
            "{count} {} auf nicht mehr vorhandene Seiten",
            if count == 1 {
                "Zeile zeigt"
            } else {
                "Zeilen zeigen"
            }
        ),
        format!(
            "{count} {} to pages that no longer exist",
            if count == 1 {
                "row points"
            } else {
                "rows point"
            }
        ),
        format!("{count} 行が、存在しなくなったページを指しています"),
    )
}
pub fn blocked_with_hint(problem: &str) -> String {
    tr(
        format!("{problem}. Rechtsklick auf eine betroffene Zeile → „Neu verknüpfen…“."),
        format!("{problem}. Right-click an affected row → “Relink…”."),
        format!("{problem}。該当する行を右クリック →“再リンク…”。"),
    )
}
pub fn changed_since_loading(names: &[String]) -> String {
    tr(
        format!(
            "Geändert seit dem Einlesen: {}. „Aktualisieren“ liest alle Dateien neu ein.",
            names.join(", ")
        ),
        format!(
            "Changed since loading: {}. “Update” reloads all files.",
            names.join(", ")
        ),
        format!(
            "読み込み後に変更されています: {}。“更新”ですべてのファイルを読み込み直します。",
            texts::list(names)
        ),
    )
}
pub fn updated_nothing_changed() -> String {
    tr(
        "Aktualisiert, keine Datei hat sich geändert.",
        "Updated; no file has changed.",
        "更新しました。変更されたファイルはありません。",
    )
}
pub fn updated_where_reachable() -> String {
    tr(
        "Aktualisiert, soweit die Dateien erreichbar sind.",
        "Updated, as far as the files could be reached.",
        "アクセスできるファイルを更新しました。",
    )
}
pub fn updated_file_unchanged(file: &str) -> String {
    let q = texts::quoted(file);
    tr(
        format!("Aktualisiert, {q} hat sich nicht geändert."),
        format!("Updated; {q} has not changed."),
        format!("更新しました。{q}に変更はありません。"),
    )
}
pub fn updated(changes: &[(String, Vec<String>)]) -> String {
    let lines: Vec<String> = changes
        .iter()
        .map(|(file, what)| {
            let q = texts::quoted(file);
            let what = texts::list(what);
            tr(
                format!("{q}: {what}."),
                format!("{q}: {what}."),
                format!("{q}: {what}。"),
            )
        })
        .collect();
    tr(
        format!("Aktualisiert. {}", lines.join(" ")),
        format!("Updated. {}", lines.join(" ")),
        format!("更新しました。{}", lines.join("")),
    )
}
pub fn page_count_now(now: usize, before: usize) -> String {
    tr(
        format!("jetzt {now} statt {before} Seiten"),
        format!("now {now} instead of {before} pages"),
        format!("{before} ページから {now} ページに変更"),
    )
}
pub fn page_size_changed() -> String {
    tr(
        "Seitenformat geändert",
        "page size changed",
        "ページサイズが変更",
    )
}
pub fn bleed_changed() -> String {
    tr("Anschnitt geändert", "bleed changed", "塗り足しが変更")
}
pub fn profile_changed() -> String {
    tr(
        "Ausgabeprofil geändert",
        "output profile changed",
        "出力プロファイルが変更",
    )
}
pub fn content_changed() -> String {
    tr("Inhalt geändert", "content changed", "内容が変更")
}
pub fn new_pages(file: &str, count: usize, pages: &str) -> String {
    let q = texts::quoted(file);
    tr(
        if count == 1 {
            format!("{q} hat 1 neue Seite ({pages}), die noch nicht in der Liste steht.")
        } else {
            format!("{q} hat {count} neue Seiten ({pages}), die noch nicht in der Liste stehen.")
        },
        if count == 1 {
            format!("{q} has 1 new page ({pages}) that is not in the list yet.")
        } else {
            format!("{q} has {count} new pages ({pages}) that are not in the list yet.")
        },
        format!("{q}に、まだリストにない新しいページが {count} ページあります（{pages}）。"),
    )
}
pub fn insert() -> String {
    tr("Einfügen", "Insert", "挿入")
}
pub fn hide_note() -> String {
    tr("Hinweis ausblenden", "Hide this note", "この通知を閉じる")
}
pub fn siblings_linked(names: &[String]) -> String {
    tr(
        format!(
            "Im selben Ordner gefunden und gleich mit verknüpft: {}.",
            names.join(", ")
        ),
        format!(
            "Found in the same folder and relinked as well: {}.",
            names.join(", ")
        ),
        format!(
            "同じフォルダで見つかったため、あわせて再リンクしました: {}。",
            texts::list(names)
        ),
    )
}

pub fn file_not_found(path: &str) -> String {
    tr(
        format!("Datei nicht gefunden: {path}"),
        format!("File not found: {path}"),
        format!("ファイルが見つかりません: {path}"),
    )
}
pub fn file_changed() -> String {
    tr(
        "Die Datei wurde geändert. „Aktualisieren“ liest die Datei neu ein.",
        "The file has changed. “Update” reloads the file.",
        "ファイルが変更されています。“更新”でファイルを読み込み直します。",
    )
}
pub fn page_gone(page: usize, available: usize) -> String {
    let pages = texts::pages(available);
    tr(
        format!("Seite {page} gibt es in dieser Datei nicht mehr, die Datei hat {pages}."),
        format!("Page {page} no longer exists in this file; the file has {pages}."),
        format!(
            "このファイルに {page} ページ目はもうありません。このファイルは {available} ページです。"
        ),
    )
}
pub fn page_size_differs(
    width: &str,
    height: &str,
    reference_width: &str,
    reference_height: &str,
    scale: &str,
) -> String {
    tr(
        format!(
            "Seitenformat {width} × {height} mm statt {reference_width} × {reference_height} mm, wird auf {scale} eingepasst."
        ),
        format!(
            "Page size {width} × {height} mm instead of {reference_width} × {reference_height} mm; scaled to {scale} to fit."
        ),
        format!(
            "ページサイズが {reference_width} × {reference_height} mm ではなく {width} × {height} mm のため、{scale} に拡大・縮小して配置します。"
        ),
    )
}
pub fn bleed_differs(have: &str, need: &str) -> String {
    tr(
        format!("Anschnitt {have} mm statt {need} mm."),
        format!("Bleed {have} mm instead of {need} mm."),
        format!("塗り足しが {need} mm ではなく {have} mm です。"),
    )
}
pub fn percent_text(value: &str) -> String {
    tr(
        format!("{value} %"),
        format!("{value}%"),
        format!("{value}%"),
    )
}

pub fn preview() -> String {
    tr("Vorschau", "Preview", "プレビュー")
}
pub fn rows_selected(count: usize) -> String {
    tr(
        format!("{count} Zeilen markiert"),
        format!("{count} rows selected"),
        format!("{count} 行を選択中"),
    )
}
pub fn select_one_row() -> String {
    tr(
        "Für die Vorschau nur eine Zeile markieren.",
        "Select a single row to see the preview.",
        "プレビューするには 1 行だけ選択してください。",
    )
}
pub fn select_a_row() -> String {
    tr(
        "Zeile markieren, um die Vorschau der Seite zu sehen.",
        "Select a row to see the preview of the page.",
        "行を選択すると、そのページのプレビューが表示されます。",
    )
}
pub fn stays_unprinted() -> String {
    tr(
        "Bleibt unbedruckt.",
        "Stays unprinted.",
        "何も印刷されません。",
    )
}
pub fn pdf_page_of(page: usize, total: usize) -> String {
    tr(
        format!("PDF-Seite {page} von {total}"),
        format!("PDF page {page} of {total}"),
        format!("PDF ページ {page} / {total}"),
    )
}
pub fn size_and_bleed(width: &str, height: &str, bleed: &str) -> String {
    tr(
        format!("{width} × {height} mm · Anschnitt {bleed}"),
        format!("{width} × {height} mm · bleed {bleed}"),
        format!("{width} × {height} mm · 塗り足し {bleed}"),
    )
}
pub fn no_preview() -> String {
    tr("Keine Vorschau", "No preview", "プレビューなし")
}

pub fn column_number() -> String {
    tr("Nr.", "No.", "番号")
}
pub fn column_file() -> String {
    tr("Datei", "File", "ファイル")
}
pub fn column_page() -> String {
    tr("PDF-Seite", "PDF page", "ページ")
}
pub fn column_height() -> String {
    tr("Höhe", "Height", "高さ")
}
pub fn duplicate() -> String {
    tr("Duplizieren", "Duplicate", "複製")
}
pub fn remove_from_list() -> String {
    tr("Aus Liste entfernen", "Remove from List", "リストから削除")
}
pub fn relink_ellipsis() -> String {
    tr("Neu verknüpfen…", "Relink…", "再リンク…")
}

pub fn add() -> String {
    tr("Hinzufügen", "Add", "追加")
}
pub fn choose_replacement(file: &str) -> String {
    let q = texts::quoted(file);
    tr(
        format!("Neue Datei für {q} wählen"),
        format!("Choose a new file for {q}"),
        format!("{q}の代わりにするファイルを選択"),
    )
}

pub fn undo_item(action: Option<&str>) -> String {
    match action {
        Some(action) => tr(
            format!("Widerrufen: {action}"),
            format!("Undo {action}"),
            format!("取り消す: {action}"),
        ),
        None => tr("Widerrufen", "Undo", "取り消す"),
    }
}
pub fn undo_load() -> String {
    tr("PDF laden", "Load PDF", "PDF の読み込み")
}
pub fn undo_add() -> String {
    tr("PDF hinzufügen", "Add PDF", "PDF の追加")
}
pub fn undo_insert_blank() -> String {
    tr("Leerseite einfügen", "Insert Blank Page", "白ページの挿入")
}
pub fn undo_remove() -> String {
    tr(
        "Aus Liste entfernen",
        "Remove from List",
        "リストからの削除",
    )
}
pub fn undo_duplicate() -> String {
    tr("Duplizieren", "Duplicate", "複製")
}
pub fn undo_move() -> String {
    tr("Verschieben", "Move", "移動")
}
pub fn undo_relink() -> String {
    tr("Neu verknüpfen", "Relink", "再リンク")
}
pub fn undo_clear() -> String {
    tr("Liste leeren", "Clear List", "リストの消去")
}
pub fn undo_insert_new_pages() -> String {
    tr(
        "Neue Seiten einfügen",
        "Insert New Pages",
        "新しいページの挿入",
    )
}

pub fn output_profile() -> String {
    tr("Ausgabeprofil", "Output profile", "出力プロファイル")
}
pub fn same_as_first_pdf() -> String {
    tr("Wie erstes PDF", "Same as first PDF", "最初の PDF と同じ")
}
pub fn no_profile() -> String {
    tr("Keines", "None", "なし")
}
pub fn choose_profile() -> String {
    tr("Profil wählen…", "Choose Profile…", "プロファイルを選択…")
}
pub fn ask_before_export() -> String {
    tr(
        "Vor dem Export fragen",
        "Ask before export",
        "書き出し前に確認",
    )
}
pub fn colors_footnote() -> String {
    tr(
        "Farben, Bilder und Schriften der PDFs bleiben beim Export unverändert, \
         ein Ausgabeprofil rechnet keine Farben um. Ein gewähltes Ausgabeprofil \
         gilt nur, wenn keines der PDFs ein eigenes trägt. Eine \
         PDF/X-Kennzeichnung bleibt erhalten, wenn alle PDFs dieselbe \
         Kennzeichnung und dasselbe Ausgabeprofil tragen.",
        "Colors, images and fonts of the PDFs stay unchanged on export; an output \
         profile does not convert colors. A chosen output profile only applies if \
         none of the PDFs carries one of its own. A PDF/X label is kept if all \
         PDFs carry the same label and the same output profile.",
        "PDF のカラー、画像、フォントは書き出しで変更されません。\
         出力プロファイルによる色の変換も行いません。\
         選択した出力プロファイルは、どの PDF にも出力プロファイルがない場合にのみ使われます。\
         すべての PDF が同じ PDF/X 規格と同じ出力プロファイルの場合、\
         PDF/X の表示は引き継がれます。",
    )
}
pub fn export_title() -> String {
    tr(
        "Druck-PDF exportieren",
        "Export Print PDF",
        "印刷用 PDF を書き出す",
    )
}
pub fn export_button() -> String {
    tr("Exportieren", "Export", "書き出す")
}

pub fn export_running_title() -> String {
    tr(
        "Das Druck-PDF wird noch exportiert",
        "The print PDF is still being exported",
        "印刷用 PDF を書き出しています",
    )
}
pub fn export_running_text() -> String {
    tr(
        "Beim Beenden bricht der Export ab. Eine vorhandene Datei bleibt, wie sie ist.",
        "Quitting cancels the export. An existing file stays as it is.",
        "終了すると、書き出しは中止されます。既存のファイルは変更されません。",
    )
}
pub fn keep_exporting() -> String {
    tr(
        "Weiter exportieren",
        "Continue Exporting",
        "書き出しを続ける",
    )
}
pub fn quit_anyway() -> String {
    tr("Trotzdem beenden", "Quit Anyway", "終了する")
}

pub fn settings() -> String {
    tr("Einstellungen", "Settings", "設定")
}
pub fn settings_menu() -> String {
    tr("Einstellungen…", "Settings…", "設定…")
}

pub fn general() -> String {
    tr("Allgemein", "General", "一般")
}
pub fn formats() -> String {
    tr("Formate", "Paper Sizes", "用紙サイズ")
}
pub fn export_pane() -> String {
    tr("Export", "Export", "書き出し")
}
pub fn advanced() -> String {
    tr("Erweitert", "Advanced", "詳細")
}

pub fn display() -> String {
    tr("Darstellung", "Display", "表示")
}
pub fn appearance() -> String {
    tr("Erscheinungsbild", "Appearance", "外観モード")
}
pub fn system() -> String {
    tr("System", "System", "システム")
}
pub fn light() -> String {
    tr("Hell", "Light", "ライト")
}
pub fn dark() -> String {
    tr("Dunkel", "Dark", "ダーク")
}
pub fn language() -> String {
    tr("Sprache", "Language", "言語")
}

pub fn new_projects() -> String {
    tr("Neue Projekte", "New Projects", "新規プロジェクト")
}
pub fn new_projects_footnote() -> String {
    let (use_current, binding, dimensions, marks, page_info, multiple_up, experimental) = (
        use_current(),
        binding_and_fold(),
        dimensions(),
        marks(),
        page_info(),
        multiple_up(),
        experimental(),
    );
    tr(
        format!(
            "„{use_current}“ macht die Werte des vorderen Fensters zum Standard für neue \
             Projekte: alle Einstellungen aus {binding}, {dimensions}, {marks}, \
             {page_info}, {multiple_up} und {experimental}, dazu die Seiten je Signatur \
             für den Auto-Split. Die Aufteilung der Signaturen wird nicht übernommen."
        ),
        format!(
            "“{use_current}” makes the values of the frontmost window the default for new \
             projects: all settings from {binding}, {dimensions}, {marks}, {page_info}, \
             {multiple_up} and {experimental}, plus the pages per signature for \
             Auto-Split. The division into signatures is not carried over."
        ),
        format!(
            "“{use_current}”を押すと、最前面のウインドウの値が新規プロジェクトの\
             デフォルトになります。対象は“{binding}”“{dimensions}”“{marks}”\
             “{page_info}”“{multiple_up}”“{experimental}”のすべての設定と、\
             自動分割での 1 折丁あたりのページ数です。折丁の割り振りは引き継がれません。"
        ),
    )
}
pub fn sidebar_settings() -> String {
    tr(
        "Einstellungen der Seitenleiste",
        "Sidebar settings",
        "サイドバーの設定",
    )
}
pub fn factory_defaults() -> String {
    tr("Werkseinstellungen", "Factory defaults", "出荷時の設定")
}
pub fn custom_default() -> String {
    tr("Eigener Standard", "Custom default", "カスタムのデフォルト")
}
pub fn use_current() -> String {
    tr("Aktuelle übernehmen", "Use Current", "現在の設定を使用")
}
pub fn reset() -> String {
    tr("Zurücksetzen", "Reset", "リセット")
}

pub fn support_note() -> String {
    tr(
        format!(
            "Wer {APP_NAME} und windpark unterstützen möchte, findet unsere Publikationen \
             auf {WEBSITE}."
        ),
        format!(
            "If you would like to support {APP_NAME} and windpark, you will find our \
             publications at {WEBSITE}."
        ),
        format!(
            "{APP_NAME} と windpark を応援していただける方は、{WEBSITE} で\
             出版物をお求めいただけます。"
        ),
    )
}
pub const WEBSITE: &str = "www.windparkbooks.de";
pub const WEBSITE_URL: &str = "https://www.windparkbooks.de";

pub fn formats_intro() -> String {
    tr(
        "Die Statusleiste nennt das kleinste gewählte Papierformat, auf das der \
         Druckbogen passt, und warnt, wenn er auf keines passt. Die gewählten Formate \
         stehen auch in der Seitenleiste unter „Papierformat“.",
        "The status bar names the smallest selected paper size that the press sheet \
         fits on, and warns if it fits none. The selected sizes are also offered in the \
         sidebar under “Paper size”.",
        "ステータスバーには、選択した用紙サイズのうち印刷用紙が収まる最小のものが\
         表示されます。どれにも収まらない場合は警告が出ます。選択したサイズは、\
         サイドバーの “用紙サイズ” にも表示されます。",
    )
}
pub fn dimensions_in_mm() -> String {
    tr("Maße in mm.", "Dimensions in mm.", "寸法の単位は mm です。")
}
pub fn format_check() -> String {
    tr(
        "Formatprüfung in Statusleiste und Seitenleiste",
        "Format check in status bar and sidebar",
        "ステータスバーとサイドバーでサイズを確認",
    )
}
pub fn add_format() -> String {
    tr(
        "Eigenes Format hinzufügen",
        "Add custom size",
        "カスタムサイズを追加",
    )
}
pub fn remove_format() -> String {
    tr("Format entfernen", "Remove size", "サイズを削除")
}

pub fn colors() -> String {
    tr("Farben", "Colors", "カラー")
}
pub fn print_pdf() -> String {
    tr("Druck-PDF", "Print PDF", "印刷用 PDF")
}
pub fn location() -> String {
    tr("Speicherort", "Location", "保存先")
}
pub fn beside_project() -> String {
    tr(
        "Neben dem Projekt",
        "Next to the project",
        "プロジェクトと同じ場所",
    )
}
pub fn subfolder_beside_project() -> String {
    tr(
        "Unterordner neben dem Projekt",
        "Subfolder next to the project",
        "プロジェクトと同じ場所のサブフォルダ",
    )
}
pub fn fixed_folder() -> String {
    tr("Fester Ordner", "Fixed folder", "指定したフォルダ")
}
pub fn subfolder_name() -> String {
    tr("Name des Unterordners", "Subfolder name", "サブフォルダ名")
}
pub fn default_subfolder() -> String {
    tr("Druck", "Print", "印刷")
}
pub fn file_name_label() -> String {
    tr("Dateiname", "File name", "ファイル名")
}
pub fn sample_name() -> String {
    tr("Name", "Name", "名前")
}
pub fn date_time_first() -> String {
    tr(
        "Datum und Uhrzeit voran",
        "Date and time first",
        "日付と時刻を先頭に",
    )
}
pub fn date_first() -> String {
    tr("Datum voran", "Date first", "日付を先頭に")
}
pub fn date_time_last() -> String {
    tr(
        "Datum und Uhrzeit am Ende",
        "Date and time last",
        "日付と時刻を末尾に",
    )
}
pub fn no_date() -> String {
    tr(
        "Ohne Datum und Uhrzeit",
        "No date or time",
        "日付と時刻なし",
    )
}
pub fn after_export() -> String {
    tr("Nach dem Export", "After export", "書き出し後")
}
pub fn do_nothing() -> String {
    tr("Nichts weiter", "Do nothing", "何もしない")
}
pub fn open_pdf() -> String {
    tr("PDF öffnen", "Open PDF", "PDF を開く")
}

pub fn projects() -> String {
    tr("Projekte", "Projects", "プロジェクト")
}
pub fn beside_first_pdf() -> String {
    tr(
        "Neben dem ersten PDF",
        "Next to the first PDF",
        "最初の PDF と同じ場所",
    )
}

pub fn choose_ellipsis() -> String {
    tr("Wählen…", "Choose…", "選択…")
}
pub fn no_folder_chosen() -> String {
    tr(
        "Kein Ordner gewählt",
        "No folder chosen",
        "フォルダが選択されていません",
    )
}
pub fn folder_not_found(fallback: &str) -> String {
    let q = texts::quoted(fallback);
    tr(
        format!("Ordner nicht gefunden, es gilt {q}"),
        format!("Folder not found; {q} applies"),
        format!("フォルダが見つかりません。{q}が適用されます"),
    )
}

pub fn about_pane() -> String {
    tr("Über", "About", "情報")
}
pub fn about_website() -> String {
    tr("Website", "Website", "ウェブサイト")
}
pub fn about_text() -> String {
    tr(
        "Ausschießen für Zines und Bücher. Aus den Seiten eines oder mehrerer PDFs \
         werden Druckbögen für Zine, Fadenheftung oder Klebebindung, mit Anschnitt, \
         Marken und Mehrfachnutzen. Die Vorschau zeigt jeden Druckbogen mit Vorder- \
         und Rückseite, bevor das Druck-PDF exportiert wird.",
        "Imposition for zines and books. The pages of one or more PDFs become press \
         sheets for a zine, sewn binding or perfect binding, with bleed, marks and \
         multi-up. The preview shows every press sheet, front and back, before the \
         print PDF is exported.",
        "ZINE と本のための面付けツールです。1 つまたは複数の PDF のページを、\
         ZINE、糸かがり綴じ、無線綴じ用の印刷用紙に面付けします。塗り足し、トンボ、\
         多面付けにも対応しています。印刷用 PDF を書き出す前に、すべての印刷用紙の\
         表面と裏面をプレビューで確認できます。",
    )
}
pub fn about_license() -> String {
    tr(
        "Freie Software unter der GNU General Public License, Version 3 oder später.",
        "Free software under the GNU General Public License, version 3 or later.",
        "GNU 一般公衆利用許諾書（バージョン 3 以降）のもとで配布されるフリーソフトウェアです。",
    )
}
pub fn about_developer() -> String {
    tr("Entwickelt von", "Developed by", "開発")
}
pub fn about_licenses() -> String {
    tr("Lizenzen", "Licenses", "ライセンス")
}
pub fn about_egui_fonts() -> String {
    tr("egui-Schriften", "egui fonts", "egui のフォント")
}
pub fn about_rust_libraries() -> String {
    tr("Rust-Bibliotheken", "Rust libraries", "Rust ライブラリ")
}
pub fn update_label() -> String {
    tr("Neue Version", "New version", "新しいバージョン")
}
pub fn update_check() -> String {
    tr("Nachsehen", "Check", "確認する")
}
pub fn update_asking() -> String {
    tr("Sehe nach …", "Checking …", "確認中…")
}
pub fn update_newer(version: &str) -> String {
    tr(
        format!("{version} ist da, herunterladen"),
        format!("{version} is available, download"),
        format!("{version} が公開されています。ダウンロード"),
    )
}
pub fn update_current() -> String {
    tr(
        "Das ist die neueste",
        "This is the latest",
        "最新のバージョンです",
    )
}
pub fn update_unseen() -> String {
    tr(
        "Nicht zu erreichen, noch einmal",
        "Not reachable, try again",
        "接続できません。もう一度",
    )
}
pub const DEVELOPER: &str = "windpark soft";
pub const DEVELOPER_URL: &str = "https://github.com/windparksoft";

pub fn replace_links_title() -> String {
    tr(
        "PDF Links ersetzen?",
        "Replace PDF Links?",
        "PDF リンクを置き換えますか？",
    )
}
pub fn replace_links_text(count: usize) -> String {
    tr(
        format!(
            "Die Liste der PDF Links wurde von Hand zusammengestellt. {} sie ersetzen oder an ihr Ende angehängt werden.",
            if count == 1 {
                "Das PDF kann"
            } else {
                "Die PDFs können"
            }
        ),
        format!(
            "The list of PDF Links was put together by hand. {} can replace it or be appended to its end.",
            if count == 1 { "The PDF" } else { "The PDFs" }
        ),
        "PDF リンクのリストは手作業で組まれています。PDF でリストを置き換えるか、リストの末尾に追加できます。"
            .to_string(),
    )
}
pub fn replace() -> String {
    tr("Ersetzen", "Replace", "置き換える")
}
pub fn append() -> String {
    tr("Anhängen", "Append", "末尾に追加")
}
pub fn fewer_pages_title(files: &[String]) -> String {
    match files {
        [file] => {
            let q = texts::quoted(file);
            tr(
                format!("{q} hat weniger Seiten als vorher"),
                format!("{q} has fewer pages than before"),
                format!("{q}のページ数が以前より減っています"),
            )
        }
        _ => tr(
            "Verknüpfte PDFs haben weniger Seiten als vorher",
            "Linked PDFs have fewer pages than before",
            "リンクした PDF のページ数が以前より減っています",
        ),
    }
}
pub fn fewer_pages_line(file: &str, now: usize, before: usize) -> String {
    format!("{file}: {}", page_count_now(now, before))
}
pub fn fewer_pages_text() -> String {
    tr(
        "Die Reihenfolge der Liste bleibt. Zeilen, die auf nicht mehr vorhandene Seiten zeigen, bleiben stehen und werden als fehlend markiert.",
        "The order of the list is kept. Rows that point to pages that no longer exist remain and are marked as missing.",
        "リストの順序は変わりません。存在しなくなったページを指す行はそのまま残り、不足として表示されます。",
    )
}
pub fn cannot_export_title() -> String {
    tr(
        "Das Druck-PDF kann nicht exportiert werden",
        "The print PDF cannot be exported",
        "印刷用 PDF を書き出せません",
    )
}
pub fn cannot_export_text(problem: &str) -> String {
    tr(
        format!(
            "{problem}.\n\nIm Fenster „PDF Links“ lassen sich die betroffenen Zeilen neu verknüpfen oder entfernen."
        ),
        format!(
            "{problem}.\n\nIn the “PDF Links” window, the affected rows can be relinked or removed."
        ),
        format!(
            "{problem}。\n\n“PDF リンク”ウインドウで、該当する行を再リンクするか削除できます。"
        ),
    )
}
pub fn open_pdf_links() -> String {
    tr("PDF Links öffnen", "Open PDF Links", "PDF リンクを開く")
}
pub fn files_changed_title(files: &[String]) -> String {
    match files {
        [file] => {
            let q = texts::quoted(file);
            tr(
                format!("{q} wurde geändert"),
                format!("{q} has changed"),
                format!("{q}が変更されています"),
            )
        }
        _ => {
            let count = files.len();
            tr(
                format!("{count} verknüpfte PDFs wurden geändert"),
                format!("{count} linked PDFs have changed"),
                format!("リンクした PDF が {count} 個変更されています"),
            )
        }
    }
}
pub fn cannot_link_title(count: usize) -> String {
    if count == 1 {
        tr(
            "Das PDF konnte nicht verknüpft werden",
            "The PDF could not be linked",
            "PDF をリンクできませんでした",
        )
    } else {
        tr(
            format!("{count} PDFs konnten nicht verknüpft werden"),
            format!("{count} PDFs could not be linked"),
            format!("{count} 個の PDF をリンクできませんでした"),
        )
    }
}
pub fn cannot_relink_title() -> String {
    tr(
        "Das PDF konnte nicht neu verknüpft werden",
        "The PDF could not be relinked",
        "PDF を再リンクできませんでした",
    )
}
pub fn cannot_relink_text(new: &str, new_pages: usize, old: &str, old_pages: usize) -> String {
    let (qn, qo) = (texts::quoted(new), texts::quoted(old));
    let (pn, po) = (texts::pages(new_pages), texts::pages(old_pages));
    tr(
        format!(
            "{qn} hat {pn}, {qo} hat {po}. Neu verknüpfen lässt sich nur ein PDF mit gleicher Anzahl der Seiten.\n\nÜber „+ PDF“ lässt es sich als neues PDF hinzufügen."
        ),
        format!(
            "{qn} has {pn}, {qo} has {po}. Only a PDF with the same number of pages can be relinked.\n\nUse “+ PDF” to add it as a new PDF."
        ),
        format!(
            "{qn}は {new_pages} ページ、{qo}は {old_pages} ページです。再リンクできるのは、ページ数が同じ PDF だけです。\n\n“+ PDF”を使うと、新しい PDF として追加できます。"
        ),
    )
}

pub fn save_changes_title(project: Option<&str>) -> String {
    match project {
        Some(name) => {
            let q = texts::quoted(name);
            tr(
                format!("Änderungen an {q} sichern?"),
                format!("Save changes to {q}?"),
                format!("{q}への変更を保存しますか？"),
            )
        }
        None => tr(
            "Dieses Projekt sichern?",
            "Save this project?",
            "このプロジェクトを保存しますか？",
        ),
    }
}
pub fn save_changes_text(saved: bool) -> String {
    if saved {
        tr(
            "Die Änderungen gehen sonst verloren.",
            "Your changes will be lost if you don’t save them.",
            "保存しないと、変更内容は失われます。",
        )
    } else {
        tr(
            "Die Liste der PDF Links und alle Einstellungen gehen sonst verloren.",
            "The list of PDF Links and all settings will be lost if you don’t save them.",
            "保存しないと、PDF リンクのリストとすべての設定が失われます。",
        )
    }
}
pub fn save_ellipsis() -> String {
    tr("Sichern…", "Save…", "保存…")
}
pub fn dont_save() -> String {
    tr("Nicht sichern", "Don’t Save", "保存しない")
}
pub fn cannot_save_project() -> String {
    tr(
        "Das Projekt konnte nicht gesichert werden",
        "The project could not be saved",
        "プロジェクトを保存できませんでした",
    )
}
pub fn cannot_open_project() -> String {
    tr(
        "Das Projekt konnte nicht geöffnet werden",
        "The project could not be opened",
        "プロジェクトを開けませんでした",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use imposematic_core::i18n::{Language, with_language_override};

    fn names() -> Vec<String> {
        vec!["a.pdf".to_string(), "b.pdf".to_string()]
    }

    type Sample = (&'static str, fn() -> String);

    fn all_texts() -> Vec<Sample> {
        vec![
            ("auto", auto),
            ("off", off),
            ("manual", manual),
            ("ok", ok),
            ("cancel", cancel),
            ("update", update),
            ("width", width),
            ("blank_page", blank_page),
            ("pdf_links", pdf_links),
            ("show_in_folder", show_in_folder),
            ("drop_here", drop_here),
            ("or_choose", or_choose),
            ("new_project", new_project),
            ("open", open),
            ("open_recent", open_recent),
            ("clear_recent", clear_recent),
            ("save", save),
            ("save_as", save_as),
            ("export_menu", export_menu),
            ("menu", menu),
            ("untitled", untitled),
            ("project_file_type", project_file_type),
            ("remove_pdf", remove_pdf),
            ("remove_all_pdfs", remove_all_pdfs),
            ("links_subtitle", links_subtitle),
            ("links_changed_short", links_changed_short),
            ("links_help", links_help),
            ("only_blank_pages", only_blank_pages),
            ("no_bleed", no_bleed),
            ("binding_and_fold", binding_and_fold),
            ("zine", zine),
            ("sewn", sewn),
            ("perfect", perfect),
            ("zine_hint", zine_hint),
            ("sewn_hint", sewn_hint),
            ("perfect_hint", perfect_hint),
            ("odd_page_count", odd_page_count),
            ("single_fold", single_fold),
            ("cross_fold", cross_fold),
            ("fronts_only", fronts_only),
            ("fronts_only_subtitle", fronts_only_subtitle),
            ("fold_once", fold_once),
            ("fold_twice", fold_twice),
            ("signatures", signatures),
            ("per_signature_prefix", per_signature_prefix),
            ("per_signature_suffix", per_signature_suffix),
            ("signature_pages_unit", signature_pages_unit),
            ("auto_split", auto_split),
            ("cross_needs_eight", cross_needs_eight),
            ("remove_signature", remove_signature),
            ("drag_to_reorder", drag_to_reorder),
            ("add_signature", add_signature),
            ("dimensions", dimensions),
            ("paper_size", paper_size),
            ("bleed", bleed),
            ("paper_thickness", paper_thickness),
            ("for_creep", for_creep),
            ("no_head_gap", no_head_gap),
            ("content_larger_than_sheet", content_larger_than_sheet),
            ("marks", marks),
            ("crop_marks", crop_marks),
            ("fold_marks", fold_marks),
            ("experimental", experimental),
            ("duplex_flip", duplex_flip),
            ("duplex_flip_subtitle", duplex_flip_subtitle),
            ("long_edge", long_edge),
            ("short_edge", short_edge),
            ("right_binding", right_binding),
            ("right_binding_subtitle", right_binding_subtitle),
            ("head_gap", head_gap),
            ("head_gap_auto_subtitle", head_gap_auto_subtitle),
            ("fold_cross", fold_cross),
            ("fold_cross_subtitle", fold_cross_subtitle),
            ("signature_mark", signature_mark),
            ("signature_mark_subtitle", signature_mark_subtitle),
            ("opacity", opacity),
            ("distance", distance),
            ("to_page_edge", to_page_edge),
            ("length", length),
            ("page_info", page_info),
            ("print_page_info", print_page_info),
            ("print_page_info_subtitle", print_page_info_subtitle),
            ("info_line", info_line),
            ("page_numbers", page_numbers),
            ("font_size", font_size),
            ("custom_paper", custom_paper),
            ("width_by_height", width_by_height),
            ("height", height),
            ("multiple_up", multiple_up),
            ("n_up", n_up),
            ("n_up_hint", n_up_hint),
            ("cut_and_stack", cut_and_stack),
            ("cut_and_stack_hint", cut_and_stack_hint),
            ("count_automatically", count_automatically),
            ("count_automatically_subtitle", count_automatically_subtitle),
            ("only_with_fixed_paper", only_with_fixed_paper),
            ("units", units),
            ("columns_by_rows", columns_by_rows),
            ("columns", columns),
            ("rows", rows),
            ("column_gap", column_gap),
            ("row_gap", row_gap),
            ("unit_marks", unit_marks),
            ("unit_marks_subtitle", unit_marks_subtitle),
            ("offset", offset),
            ("offset_subtitle", offset_subtitle),
            ("no_pdf_loaded", no_pdf_loaded),
            ("links_changed", links_changed),
            ("links_updated", links_updated),
            ("perfect_binding_part", perfect_binding_part),
            ("cross_fold_part", cross_fold_part),
            ("single_sided", single_sided),
            ("double_sided", double_sided),
            ("export", export),
            ("exporting_button", exporting_button),
            ("exporting", exporting),
            ("does_not_fit_help", does_not_fit_help),
            ("content_too_large", content_too_large),
            ("content_too_large_help", content_too_large_help),
            ("sheet_preview", sheet_preview),
            ("preview_after_loading", preview_after_loading),
            ("reset_zoom", reset_zoom),
            ("zoom_out", zoom_out),
            ("zoom_in", zoom_in),
            ("previous_signature", previous_signature),
            ("next_signature", next_signature),
            ("previous_print_sheet", previous_print_sheet),
            ("next_print_sheet", next_print_sheet),
            ("pdfium_missing", pdfium_missing),
            ("update_help", update_help),
            ("add_pdf", add_pdf),
            ("add_pdf_help", add_pdf_help),
            ("blank_page_button", blank_page_button),
            ("blank_page_help", blank_page_help),
            ("remove", remove),
            ("remove_help", remove_help),
            ("undo_help", undo_help),
            ("drop_pdfs", drop_pdfs),
            ("or_add_pdfs", or_add_pdfs),
            ("no_pages", no_pages),
            ("updated_nothing_changed", updated_nothing_changed),
            ("updated_where_reachable", updated_where_reachable),
            ("page_size_changed", page_size_changed),
            ("bleed_changed", bleed_changed),
            ("profile_changed", profile_changed),
            ("content_changed", content_changed),
            ("insert", insert),
            ("hide_note", hide_note),
            ("file_changed", file_changed),
            ("preview", preview),
            ("select_one_row", select_one_row),
            ("select_a_row", select_a_row),
            ("stays_unprinted", stays_unprinted),
            ("no_preview", no_preview),
            ("column_number", column_number),
            ("column_file", column_file),
            ("column_page", column_page),
            ("column_height", column_height),
            ("duplicate", duplicate),
            ("remove_from_list", remove_from_list),
            ("relink_ellipsis", relink_ellipsis),
            ("add", add),
            ("undo_load", undo_load),
            ("undo_add", undo_add),
            ("undo_insert_blank", undo_insert_blank),
            ("undo_remove", undo_remove),
            ("undo_duplicate", undo_duplicate),
            ("undo_move", undo_move),
            ("undo_relink", undo_relink),
            ("undo_clear", undo_clear),
            ("undo_insert_new_pages", undo_insert_new_pages),
            ("output_profile", output_profile),
            ("same_as_first_pdf", same_as_first_pdf),
            ("no_profile", no_profile),
            ("choose_profile", choose_profile),
            ("ask_before_export", ask_before_export),
            ("colors_footnote", colors_footnote),
            ("export_title", export_title),
            ("export_button", export_button),
            ("export_running_title", export_running_title),
            ("export_running_text", export_running_text),
            ("keep_exporting", keep_exporting),
            ("quit_anyway", quit_anyway),
            ("settings", settings),
            ("settings_menu", settings_menu),
            ("general", general),
            ("formats", formats),
            ("export_pane", export_pane),
            ("advanced", advanced),
            ("display", display),
            ("appearance", appearance),
            ("system", system),
            ("light", light),
            ("dark", dark),
            ("language", language),
            ("new_projects", new_projects),
            ("new_projects_footnote", new_projects_footnote),
            ("sidebar_settings", sidebar_settings),
            ("factory_defaults", factory_defaults),
            ("custom_default", custom_default),
            ("use_current", use_current),
            ("reset", reset),
            ("support_note", support_note),
            ("formats_intro", formats_intro),
            ("dimensions_in_mm", dimensions_in_mm),
            ("format_check", format_check),
            ("add_format", add_format),
            ("remove_format", remove_format),
            ("colors", colors),
            ("print_pdf", print_pdf),
            ("location", location),
            ("beside_project", beside_project),
            ("subfolder_beside_project", subfolder_beside_project),
            ("fixed_folder", fixed_folder),
            ("subfolder_name", subfolder_name),
            ("default_subfolder", default_subfolder),
            ("file_name_label", file_name_label),
            ("sample_name", sample_name),
            ("date_time_first", date_time_first),
            ("date_first", date_first),
            ("date_time_last", date_time_last),
            ("no_date", no_date),
            ("after_export", after_export),
            ("do_nothing", do_nothing),
            ("open_pdf", open_pdf),
            ("projects", projects),
            ("beside_first_pdf", beside_first_pdf),
            ("choose_ellipsis", choose_ellipsis),
            ("no_folder_chosen", no_folder_chosen),
            ("about_pane", about_pane),
            ("about_website", about_website),
            ("about_text", about_text),
            ("about_license", about_license),
            ("about_developer", about_developer),
            ("about_licenses", about_licenses),
            ("update_label", update_label),
            ("update_check", update_check),
            ("update_asking", update_asking),
            ("update_newer", || update_newer("0.2.0")),
            ("update_current", update_current),
            ("update_unseen", update_unseen),
            ("about_egui_fonts", about_egui_fonts),
            ("about_rust_libraries", about_rust_libraries),
            ("replace_links_title", replace_links_title),
            ("replace", replace),
            ("append", append),
            ("fewer_pages_text", fewer_pages_text),
            ("cannot_export_title", cannot_export_title),
            ("open_pdf_links", open_pdf_links),
            ("cannot_relink_title", cannot_relink_title),
            ("save_ellipsis", save_ellipsis),
            ("dont_save", dont_save),
            ("cannot_save_project", cannot_save_project),
            ("cannot_open_project", cannot_open_project),
            ("shortcut", || shortcut("S", true)),
            ("file_and_more", || file_and_more("a.pdf", 2)),
            ("bleed_amount", || bleed_amount("3")),
            ("pages_per_sheet", || pages_per_sheet(8)),
            ("auto_split_hint", || auto_split_hint(true)),
            ("per_signature_invalid", || per_signature_invalid(8)),
            ("blanks_for_multiple", || blanks_for_multiple(2, 18, 4)),
            ("blanks_for_capacity", || blanks_for_capacity(1, 24)),
            ("uneven_signatures", || uneven_signatures(4)),
            ("fold_marks_subtitle", || fold_marks_subtitle(true)),
            ("links_problem", || links_problem("x")),
            ("assigned", || assigned(16, 20)),
            ("copies", || copies(4)),
            ("blanks", || blanks(2)),
            ("exported", || {
                exported("a.pdf", 5, "420 × 297 mm", &[16, 8], 0, "3")
            }),
            ("error", || error("x")),
            ("does_not_fit", || does_not_fit("A4")),
            ("not_a_pdf", || not_a_pdf("a.txt", 2)),
            ("signature_of", || signature_of(2, 3)),
            ("percent", || percent(100)),
            ("page_label", || page_label(8)),
            ("links_window_title", || links_window_title(Some("Heft"))),
            ("reference", || reference("148", "210", "3")),
            ("links_summary", || links_summary(12, 2)),
            ("not_found", || not_found(&names())),
            ("not_readable", || not_readable(&names())),
            ("rows_without_page", || rows_without_page(2)),
            ("blocked_with_hint", || blocked_with_hint("x")),
            ("changed_since_loading", || changed_since_loading(&names())),
            ("updated_file_unchanged", || updated_file_unchanged("a.pdf")),
            ("updated", || {
                updated(&[("a.pdf".to_string(), vec![content_changed()])])
            }),
            ("page_count_now", || page_count_now(12, 16)),
            ("new_pages", || new_pages("a.pdf", 3, "5–7")),
            ("siblings_linked", || siblings_linked(&names())),
            ("file_not_found", || file_not_found("/a.pdf")),
            ("page_gone", || page_gone(9, 8)),
            ("page_size_differs", || {
                page_size_differs("148", "210", "150", "212", "98,7")
            }),
            ("bleed_differs", || bleed_differs("0", "3")),
            ("percent_text", || percent_text("98,7")),
            ("rows_selected", || rows_selected(3)),
            ("pdf_page_of", || pdf_page_of(2, 8)),
            ("size_and_bleed", || size_and_bleed("148", "210", "3")),
            ("choose_replacement", || choose_replacement("a.pdf")),
            ("undo_item", || undo_item(Some("x"))),
            ("folder_not_found", || folder_not_found("x")),
            ("replace_links_text", || replace_links_text(2)),
            ("fewer_pages_title", || fewer_pages_title(&names())),
            ("fewer_pages_line", || fewer_pages_line("a.pdf", 12, 16)),
            ("cannot_export_text", || cannot_export_text("x")),
            ("files_changed_title", || files_changed_title(&names())),
            ("cannot_link_title", || cannot_link_title(2)),
            ("cannot_relink_text", || {
                cannot_relink_text("a.pdf", 8, "b.pdf", 12)
            }),
            ("save_changes_title", || save_changes_title(Some("Heft"))),
            ("save_changes_text", || save_changes_text(true)),
        ]
    }

    const SAME_IN_JAPANESE: &[&str] = &[
        "ok",
        "n_up",
        "cut_and_stack",
        "add_pdf",
        "shortcut",
        "percent",
        "percent_text",
        "page_label",
    ];

    #[test]
    fn every_text_in_three_languages() {
        let mut untranslated = Vec::new();
        for (name, text) in all_texts() {
            let [de, en, ja] = Language::ALL.map(|l| with_language_override(l, text));
            let may_be_empty = name == "per_signature_prefix";
            assert!(
                !de.trim().is_empty()
                    && !ja.trim().is_empty()
                    && (may_be_empty || !en.trim().is_empty()),
                "{name}: leer"
            );
            if !SAME_IN_JAPANESE.contains(&name) && (ja == de || ja == en) {
                untranslated.push(format!("{name}: {ja}"));
            }
        }
        assert!(
            untranslated.is_empty(),
            "nicht übersetzt: {untranslated:#?}"
        );
    }

    #[test]
    fn all_texts_are_listed() {
        let source = include_str!("texts.rs");
        let source = &source[..source.find("#[cfg(test)]").expect("Testmodul")];
        let listed: std::collections::HashSet<&str> =
            all_texts().iter().map(|(name, _)| *name).collect();
        let mut missing = Vec::new();
        for line in source.lines() {
            if let Some(rest) = line.strip_prefix("pub fn ") {
                let name = rest.split('(').next().unwrap_or(rest);
                if !listed.contains(name) {
                    missing.push(name);
                }
            }
        }
        assert!(missing.is_empty(), "fehlen in all_texts(): {missing:?}");
        assert_eq!(listed.len(), all_texts().len(), "doppelt in all_texts()");
    }

    #[test]
    fn three_languages() {
        let samples: Vec<fn() -> String> = vec![
            links_subtitle,
            links_changed,
            links_updated,
            update_help,
            add_pdf_help,
            blank_page_help,
            remove_help,
            undo_help,
            drop_pdfs,
            or_add_pdfs,
            no_pages,
            file_changed,
            select_a_row,
            stays_unprinted,
            no_preview,
            show_in_folder,
            replace_links_title,
            fewer_pages_text,
            cannot_export_title,
            open_pdf_links,
            cannot_relink_title,
            undo_insert_new_pages,
            odd_page_count,
            cross_needs_eight,
            remove_signature,
            drag_to_reorder,
            add_signature,
            content_larger_than_sheet,
            duplex_flip_subtitle,
            exporting_button,
            exporting,
            content_too_large_help,
            zoom_out,
            zoom_in,
            previous_signature,
            next_signature,
            previous_print_sheet,
            next_print_sheet,
            new_project,
            open_recent,
            clear_recent,
            save,
            save_as,
            export_menu,
            menu,
            untitled,
            project_file_type,
            save_ellipsis,
            dont_save,
            cannot_save_project,
            cannot_open_project,
            output_profile,
            same_as_first_pdf,
            no_profile,
            choose_profile,
            ask_before_export,
            colors_footnote,
            export_title,
            export_button,
            export_running_title,
            export_running_text,
            keep_exporting,
            quit_anyway,
        ];
        for sample in samples {
            let de = with_language_override(Language::De, sample);
            let en = with_language_override(Language::En, sample);
            let ja = with_language_override(Language::Ja, sample);
            assert!(!de.is_empty() && de != en && en != ja && de != ja, "{de}");
        }
        with_language_override(Language::De, || {
            assert_eq!(
                links_window_title(Some("Festschrift")),
                "PDF Links — Festschrift"
            );
            assert_eq!(links_window_title(None), "PDF Links");
            assert_eq!(links_summary(1, 1), "1 Seite · 1 PDF");
            assert_eq!(links_summary(12, 2), "12 Seiten · 2 PDFs");
            assert_eq!(
                reference("148", "210", "3"),
                "Referenz 148 × 210 mm · 3 mm Anschnitt"
            );
            assert_eq!(
                links_problem("„a.pdf“ nicht gefunden"),
                "PDF Links: „a.pdf“ nicht gefunden"
            );
            assert_eq!(
                not_a_pdf("a.txt", 2),
                "„a.txt“ und 2 weitere sind keine PDFs"
            );
            assert_eq!(
                fewer_pages_title(&["a.pdf".to_string()]),
                "„a.pdf“ hat weniger Seiten als vorher"
            );
            assert_eq!(undo_item(Some("Verschieben")), "Widerrufen: Verschieben");
            assert_eq!(page_label(8), "S. 8");
            assert_eq!(
                blanks_for_multiple(2, 18, 4),
                "2 Leerseiten werden ergänzt, weil die Anzahl der Seiten (18) nicht durch 4 teilbar ist."
            );
            assert_eq!(
                blanks_for_capacity(1, 24),
                "1 weitere Leerseite, weil die Signaturen 24 Seiten fassen."
            );
            assert_eq!(fold_marks_subtitle(false), "gestrichelt, am Bund");
            assert_eq!(
                save_changes_title(Some("Festschrift")),
                "Änderungen an „Festschrift“ sichern?"
            );
            assert_eq!(save_changes_title(None), "Dieses Projekt sichern?");
            if cfg!(target_os = "macos") {
                assert_eq!(shortcut("S", true), "⇧⌘S");
                assert_eq!(undo_help(), "Widerrufen (⌘Z)");
            } else {
                assert_eq!(shortcut("S", true), "Strg+Umschalt+S");
                assert_eq!(undo_help(), "Widerrufen (Strg+Z)");
                assert_eq!(
                    links_help(),
                    "Seiten ordnen, Leerseiten einfügen, weitere PDFs hinzufügen (Strg+L)"
                );
            }
            assert!(colors_footnote().contains("um. Ein gewähltes Ausgabeprofil gilt nur"));
            assert!(colors_footnote().contains("trägt. Eine PDF/X-Kennzeichnung"));
        });
        with_language_override(Language::Ja, || {
            assert_eq!(links_window_title(Some("記念誌")), "PDF リンク — 記念誌");
            assert_eq!(links_summary(12, 2), "12 ページ · PDF 2 個");
            assert!(colors_footnote().contains("ません。出力プロファイル"));
            assert!(colors_footnote().contains("場合、PDF/X の表示"));
        });
        with_language_override(Language::En, || {
            assert_eq!(undo_item(Some("Move")), "Undo Move");
            assert_eq!(
                files_changed_title(&["a".to_string(), "b".to_string()]),
                "2 linked PDFs have changed"
            );
        });
    }
}
