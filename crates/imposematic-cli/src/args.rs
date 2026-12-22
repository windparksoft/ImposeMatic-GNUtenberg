// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::{Path, PathBuf};

use imposematic_core::i18n::Language;
use imposematic_core::layout::{DEFAULT_SIGNATURE_SIZE, MAX_GRID};
use imposematic_core::project::is_project_path;
use imposematic_core::{
    BindingStyle, BleedMode, Duplex, FoldScheme, GridMode, ImpositionConfig, PaperSize,
    SheetOffset, paper,
};

pub const USAGE: &str = "\
Aufruf:
  imposematic <Eingabe>… --single [Optionen]
  imposematic <Eingabe>… --signatures 16,16,8 [Optionen]
  imposematic <Eingabe>… --auto [Größe] [Optionen]     (Auto-Split, Standard 8)
  imposematic <Eingabe>… --binding perfect [Optionen]  (Klebebindung)
  imposematic <Projekt.impo> [-o <pfad>] [--output-profile …] [--lang …]

Mehrere Eingaben ergeben eine Seitenliste in der angegebenen Reihenfolge:
  datei.pdf            alle Seiten
  datei.pdf:3          nur Seite 3
  datei.pdf:3-10       Seiten 3 bis 10 (auch absteigend: 10-3)
  datei.pdf:5-         ab Seite 5 bis zum Ende
  leer                 eine Leerseite

Eine Projektdatei (.impo, auch aus der Swift-Fassung) bringt Seitenliste und
Einstellungen mit; sie steht allein, daneben gelten nur -o, --output-profile und
--lang. Das Druck-PDF heißt dann <Projekt>_imposed.pdf und liegt neben dem Projekt.

Optionen:
  --thickness <mm>              Papierdicke für den Bundzuwachs (Standard 0.1)
  --duplex long-edge|short-edge Wendeachse beim Duplexdruck (Standard long-edge)
  --bleed auto|off|<mm>         Anschnitt (Standard auto)
  --no-marks                    keine Schnitt- und Falzmarken
  --no-fold-marks               nur Schnittmarken, keine Falzmarken
  --mark-offset <mm>            Abstand der Marken zur Seitenkante (Standard 3)
  --mark-length <mm>            Länge der Schnitt- und Falzmarken (Standard 3)
  --paper <BxH>|<Format>        Papierformat in mm (wie eingegeben) oder ein Name wie
                                A3 (legt sich wie der Bogen); Standard: automatisch
  --front-offset <x,y>          Versatz der Vorderseite in mm (+X rechts, +Y oben)
  --back-offset <x,y>           Versatz der Rückseite in mm
  --output-profile first|none|<datei.icc>|<Name>
                                Ausgabeprofil (Standard first: das des ersten PDFs);
                                ein Profil oder <Name> (ein installiertes CMYK-Profil)
                                gilt nur, wenn keines der PDFs ein eigenes trägt
  --list-profiles               installierte CMYK-Ausgabeprofile zeigen (Name, Datei)
  --cross-fold                  Kreuzfalz: 8 Seiten je Bogen, zweimal gefalzt
  --head-gap <mm>               Kopfsteg beim Kreuzfalz (Standard: 2 × Anschnitt)
  --signature-marks             Signaturmarke (Flattermarke) im Kopfsteg
  --signature-mark-opacity <v>  Deckkraft der Signaturmarke (0…1 oder %, Standard 0.7)
  --signature-mark-width <mm>   feste Breite der Signaturmarke (Standard: automatisch)
  --no-fold-cross               kein Falzkreuz in der Mitte des Kopfstegs
  --info-line                   Infozeile (Dateiname · Datum · Bogen) drucken
  --page-numbers                Seitenzahl je Seite drucken
  --info-offset <mm>            Abstand der Seiteninfos zur Seitenkante (Standard 5)
  --info-size <pt>              Schriftgröße der Seiteninfos (Standard 6)
  --binding saddle|perfect      Fadenheftung (Standard) oder Klebebindung
  --front-only                  nur Vorderseiten (Klebebindung, einseitiger Druck)
  --rtl                         Bindung rechts (Leserichtung rechts nach links), experimentell
  --nup <SxZ>|auto              Mehrfachnutzen, z. B. 2x2 (Spalten x Zeilen); auto:
                                so viele, wie aufs Papierformat passen
  --nup-mode repeat|stack       N-Up (Wiederholung) oder Cut & Stack (Standard repeat)
  --gutter <mm>                 Abstand zwischen den Nutzen (Standard 5)
  --no-unit-marks               keine innengerichteten Nutzen-Schnittmarken
  --lang de|en|ja               Sprache der Meldungen und der gedruckten Texte
  -o, --output <pfad>           Druck-PDF (Standard: <Name>_imposed.pdf)
  -h, --help                    diese Hilfe
  -V, --version                 Version

Installierte Profile stehen unter Windows in
%SystemRoot%\\System32\\spool\\drivers\\color, unter Linux in /usr/share/color/icc,
/usr/local/share/color/icc, ~/.local/share/icc und ~/.color/icc (mit Unterordnern);
IMPOSEMATIC_PROFILE_DIRS (eine Pfadliste) ersetzt diese Ordner.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileChoice {
    First,
    None,
    Given(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    Version,
    ListProfiles,
    Impose(Box<Options>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub inputs: Vec<String>,
    pub project: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub config: ImpositionConfig,
    pub auto_size: Option<usize>,
    pub profile: ProfileChoice,
    pub language: Option<Language>,
}

pub fn parse_signatures(text: &str) -> Vec<i64> {
    text.replace(' ', "")
        .split(',')
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn parse_offset(text: &str, option: &str) -> Result<SheetOffset, String> {
    let parts: Vec<Option<f64>> = text.split(',').map(|p| p.trim().parse().ok()).collect();
    match parts.as_slice() {
        [Some(x), Some(y)] => Ok(SheetOffset { x_mm: *x, y_mm: *y }),
        _ => Err(format!("{option} braucht x,y in mm, z. B. 0.5,-1")),
    }
}

fn parse_paper(text: &str) -> Option<PaperSize> {
    let lower = text.to_lowercase();
    let parts: Vec<&str> = lower.split('x').collect();
    if let [w, h] = parts.as_slice()
        && let (Ok(w), Ok(h)) = (w.trim().parse::<f64>(), h.trim().parse::<f64>())
        && w > 0.0
        && h > 0.0
    {
        return Some(PaperSize::Custom {
            width_mm: w,
            height_mm: h,
        });
    }
    paper::find(text).map(|f| PaperSize::Format {
        short_mm: f.short_mm,
        long_mm: f.long_mm,
    })
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    if args.is_empty() {
        return Err(
            "Aufruf: imposematic input.pdf --single | --signatures 16,16,8 [Optionen] (--help)"
                .to_string(),
        );
    }
    let mut options = Options {
        inputs: Vec::new(),
        project: None,
        output: None,
        config: ImpositionConfig::default(),
        auto_size: None,
        profile: ProfileChoice::First,
        language: None,
    };
    let mut signatures: Option<Vec<i64>> = None;
    let mut mode_set = false;
    let mut layout_options: Vec<String> = Vec::new();
    let config = &mut options.config;

    let mut i = 0;
    macro_rules! value {
        ($message:expr) => {{
            i += 1;
            match args.get(i) {
                Some(v) => v.as_str(),
                None => return Err($message.to_string()),
            }
        }};
    }
    macro_rules! number {
        ($message:expr, $check:expr) => {{
            let v: f64 = value!($message)
                .trim()
                .parse()
                .map_err(|_| $message.to_string())?;
            #[allow(clippy::redundant_closure_call)]
            if !($check)(v) || !v.is_finite() {
                return Err($message.to_string());
            }
            v
        }};
    }
    let any = |_: f64| true;

    while i < args.len() {
        let arg = args[i].as_str();
        if arg.starts_with('-')
            && !matches!(arg, "-" | "-o" | "--output" | "--output-profile" | "--lang")
        {
            layout_options.push(arg.to_string());
        }
        match arg {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--list-profiles" => return Ok(Command::ListProfiles),
            "--single" => {
                config.single = true;
                mode_set = true;
            }
            "--signatures" => {
                let list =
                    parse_signatures(value!("--signatures braucht einen Wert, z. B. 16,16,8"));
                if list.is_empty() {
                    return Err("--signatures: keine gültigen Zahlen".to_string());
                }
                signatures = Some(list);
                mode_set = true;
            }
            "--auto" => {
                match args.get(i + 1).and_then(|v| v.parse::<usize>().ok()) {
                    Some(size) => {
                        options.auto_size = Some(size);
                        i += 1;
                    }
                    None => options.auto_size = Some(DEFAULT_SIGNATURE_SIZE),
                }
                mode_set = true;
            }
            "--thickness" => {
                config.thickness_mm = number!("--thickness braucht eine Zahl (mm)", any);
            }
            "--duplex" => {
                config.duplex = Duplex::parse(value!("--duplex: long-edge oder short-edge"))
                    .ok_or("--duplex: long-edge oder short-edge")?;
            }
            "--bleed" => {
                config.bleed = match value!("--bleed braucht auto, off oder eine Zahl (mm)") {
                    "auto" => BleedMode::Auto,
                    "off" => BleedMode::Off,
                    other => BleedMode::Manual(
                        other
                            .parse()
                            .map_err(|_| "--bleed: auto, off oder Zahl (mm)".to_string())?,
                    ),
                };
            }
            "--no-marks" => {
                config.crop_marks = false;
                config.fold_marks = false;
                config.fold_cross = false;
            }
            "--no-fold-marks" => config.fold_marks = false,
            "--cross-fold" => config.fold_scheme = FoldScheme::Cross,
            "--head-gap" => {
                config.head_gap_mm =
                    Some(number!("--head-gap braucht eine Zahl >= 0 (mm)", |v| v >= 0.0));
            }
            "--signature-marks" => config.signature_marks = true,
            "--signature-mark-width" => {
                config.signature_mark_width_mm = Some(number!(
                    "--signature-mark-width braucht eine Zahl > 0 (mm)",
                    |v| v > 0.0
                ));
            }
            "--no-fold-cross" => config.fold_cross = false,
            "--signature-mark-opacity" => {
                let v = number!(
                    "--signature-mark-opacity braucht eine Zahl > 0 (0…1 oder Prozent)",
                    |v| v > 0.0
                );
                config.signature_mark_opacity = if v > 1.0 { v / 100.0 } else { v };
            }
            "--mark-offset" => {
                config.mark_offset_mm = number!("--mark-offset braucht eine Zahl (mm)", any);
            }
            "--mark-length" => {
                config.mark_length_mm =
                    number!("--mark-length braucht eine Zahl >= 0 (mm)", |v| v >= 0.0);
            }
            "--paper" => {
                let text = value!("--paper braucht BxH in mm oder einen Formatnamen");
                config.paper = parse_paper(text)
                    .ok_or("--paper: BxH in mm (z. B. 320x450) oder ein Format wie A3")?;
            }
            "--front-offset" => {
                config.front_offset =
                    parse_offset(value!("--front-offset braucht x,y in mm"), "--front-offset")?;
            }
            "--back-offset" => {
                config.back_offset =
                    parse_offset(value!("--back-offset braucht x,y in mm"), "--back-offset")?;
            }
            "--output-profile" => {
                options.profile = match value!(
                    "--output-profile: first, none, eine ICC-Datei oder ein installiertes Profil"
                ) {
                    "first" => ProfileChoice::First,
                    "none" => ProfileChoice::None,
                    given => ProfileChoice::Given(given.to_string()),
                };
            }
            "--info-line" => config.info_line = true,
            "--page-numbers" => config.page_numbers = true,
            "--info-offset" => {
                config.info_offset_mm = number!("--info-offset braucht eine Zahl (mm)", any);
            }
            "--info-size" => {
                config.info_font_size_pt =
                    number!("--info-size braucht eine Zahl > 0 (pt)", |v| v > 0.0);
            }
            "--binding" => {
                config.binding = match value!("--binding: saddle oder perfect") {
                    "saddle" => BindingStyle::Saddle,
                    "perfect" => BindingStyle::Perfect,
                    _ => return Err("--binding: saddle oder perfect".to_string()),
                };
            }
            "--rtl" => config.right_to_left = true,
            "--front-only" => config.single_sided = true,
            "--nup" => {
                let text = value!("--nup braucht Spalten x Zeilen, z. B. 2x2, oder auto");
                if text.eq_ignore_ascii_case("auto") {
                    config.grid.auto_count = true;
                } else {
                    let lower = text.to_lowercase();
                    let parts: Vec<Option<usize>> =
                        lower.split('x').map(|p| p.trim().parse().ok()).collect();
                    match parts.as_slice() {
                        [Some(c), Some(r)] if *c > MAX_GRID || *r > MAX_GRID => {
                            return Err(format!(
                                "--nup: höchstens {MAX_GRID} Spalten und {MAX_GRID} Zeilen"
                            ));
                        }
                        [Some(c), Some(r)] if *c >= 1 && *r >= 1 => {
                            config.grid.columns = *c;
                            config.grid.rows = *r;
                        }
                        _ => {
                            return Err(
                                "--nup braucht Spalten x Zeilen, z. B. 2x2, oder auto".to_string()
                            );
                        }
                    }
                }
                if config.grid.mode == GridMode::Off {
                    config.grid.mode = GridMode::NUp;
                }
            }
            "--nup-mode" => {
                config.grid.mode = match value!("--nup-mode: repeat oder stack") {
                    "repeat" => GridMode::NUp,
                    "stack" => GridMode::CutStack,
                    _ => return Err("--nup-mode: repeat oder stack".to_string()),
                };
            }
            "--gutter" => {
                let v = number!("--gutter braucht eine Zahl >= 0 (mm)", |v| v >= 0.0);
                config.grid.gutter_x_mm = v;
                config.grid.gutter_y_mm = v;
            }
            "--no-unit-marks" => config.grid.unit_marks = false,
            "--lang" => {
                let code = value!("--lang: de, en oder ja");
                options.language = Some(Language::from_code(code).ok_or("--lang: de, en oder ja")?);
            }
            "-o" | "--output" => {
                options.output = Some(PathBuf::from(value!("-o braucht einen Pfad")));
            }
            other if other.starts_with('-') && other != "-" => {
                return Err(format!("Unbekannte Option: {other}"));
            }
            input => options.inputs.push(input.to_string()),
        }
        i += 1;
    }

    if options.inputs.is_empty() {
        return Err("Keine Eingabedatei angegeben.".to_string());
    }
    if let Some(project) = options
        .inputs
        .iter()
        .find(|i| is_project_path(Path::new(i)))
    {
        if options.inputs.len() > 1 {
            return Err(format!(
                "Eine Projektdatei steht allein, ohne weitere Eingaben: {project}"
            ));
        }
        if !layout_options.is_empty() {
            return Err(format!(
                "Mit einer Projektdatei gelten ihre Einstellungen; erlaubt sind nur -o, \
                 --output-profile und --lang (nicht: {}).",
                layout_options.join(", ")
            ));
        }
        options.project = Some(PathBuf::from(project));
        return Ok(Command::Impose(Box::new(options)));
    }
    let config = &mut options.config;
    if config.grid.auto_count && config.paper == PaperSize::Auto {
        return Err("--nup auto braucht ein festes Papierformat (--paper).".to_string());
    }
    if config.binding == BindingStyle::Perfect {
        if mode_set {
            return Err(
                "--binding perfect braucht keine Signatur-Optionen (--single/--signatures/--auto)."
                    .to_string(),
            );
        }
        if config.fold_scheme == FoldScheme::Cross {
            return Err(
                "--cross-fold gilt nur für Fadenheftung, nicht für die Klebebindung.".to_string(),
            );
        }
    } else if config.single_sided {
        return Err("--front-only gilt nur für Klebebindung (--binding perfect).".to_string());
    } else {
        if !mode_set {
            return Err("Modus fehlt: --single, --signatures oder --auto verwenden.".to_string());
        }
        let modes = usize::from(config.single)
            + usize::from(signatures.is_some())
            + usize::from(options.auto_size.is_some());
        if modes != 1 {
            return Err(
                "--single, --signatures und --auto schließen sich gegenseitig aus.".to_string(),
            );
        }
    }
    if let Some(list) = signatures {
        if let Some(&bad) = list.iter().find(|&&s| s <= 0) {
            let message = match config.fold_scheme {
                FoldScheme::Simple => imposematic_core::LayoutError::InvalidSignatureSize(bad),
                FoldScheme::Cross => imposematic_core::LayoutError::InvalidCrossSignatureSize(bad),
            };
            return Err(message.to_string());
        }
        config.signatures = list.into_iter().map(|s| s as usize).collect();
    }
    Ok(Command::Impose(Box::new(options)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    fn options(text: &str) -> Options {
        match parse(&args(text)) {
            Ok(Command::Impose(options)) => *options,
            other => panic!("{text}: {other:?}"),
        }
    }

    fn error(text: &str) -> String {
        parse(&args(text)).unwrap_err()
    }

    #[test]
    fn modes() {
        assert!(options("a.pdf --single").config.single);
        assert_eq!(
            options("a.pdf --signatures 16,16,8").config.signatures,
            [16, 16, 8]
        );
        assert_eq!(options("a.pdf --auto").auto_size, Some(8));
        assert_eq!(options("a.pdf --auto 12").auto_size, Some(12));
        assert_eq!(options("a.pdf --auto --rtl").auto_size, Some(8));
        assert_eq!(
            options("a.pdf --binding perfect").config.binding,
            BindingStyle::Perfect
        );
        assert_eq!(
            error("a.pdf"),
            "Modus fehlt: --single, --signatures oder --auto verwenden."
        );
        assert_eq!(
            error("a.pdf --single --auto"),
            "--single, --signatures und --auto schließen sich gegenseitig aus."
        );
        assert!(error("a.pdf --binding perfect --single").starts_with("--binding perfect"));
        assert!(error("a.pdf --binding perfect --cross-fold").starts_with("--cross-fold"));
        assert!(error("a.pdf --single --front-only").starts_with("--front-only"));
        assert_eq!(error("--single"), "Keine Eingabedatei angegeben.");
        assert_eq!(error("a.pdf --single --frob"), "Unbekannte Option: --frob");
        assert_eq!(
            error("a.pdf --signatures -4,8"),
            "Signatur mit -4 Seiten: jede Signatur muss ein Vielfaches von 4 sein."
        );
        assert!(matches!(parse(&args("--help")), Ok(Command::Help)));
        assert!(matches!(
            parse(&args("--list-profiles")),
            Ok(Command::ListProfiles)
        ));
    }

    #[test]
    fn values() {
        let o = options(
            "a.pdf b.pdf:3-5 leer --single --thickness 0.2 --duplex short-edge --bleed 3 \
             --mark-offset 4 --mark-length 6 --paper A3 --front-offset 0.5,-1 --rtl \
             --cross-fold --head-gap 6 --signature-marks --signature-mark-opacity 40 \
             --no-fold-cross --info-line --page-numbers --info-offset 4 --info-size 7 \
             --output-profile none --lang en -o out.pdf",
        );
        assert_eq!(o.inputs, ["a.pdf", "b.pdf:3-5", "leer"]);
        let c = &o.config;
        assert_eq!(c.thickness_mm, 0.2);
        assert_eq!(c.duplex, Duplex::ShortEdge);
        assert_eq!(c.bleed, BleedMode::Manual(3.0));
        assert_eq!((c.mark_offset_mm, c.mark_length_mm), (4.0, 6.0));
        assert_eq!(
            c.paper,
            PaperSize::Format {
                short_mm: 297.0,
                long_mm: 420.0
            }
        );
        assert_eq!(
            c.front_offset,
            SheetOffset {
                x_mm: 0.5,
                y_mm: -1.0
            }
        );
        assert!(c.right_to_left && c.signature_marks && !c.fold_cross);
        assert_eq!(c.fold_scheme, FoldScheme::Cross);
        assert_eq!(c.head_gap_mm, Some(6.0));
        assert!((c.signature_mark_opacity - 0.4).abs() < 1e-12);
        assert!(c.info_line && c.page_numbers);
        assert_eq!((c.info_offset_mm, c.info_font_size_pt), (4.0, 7.0));
        assert_eq!(o.profile, ProfileChoice::None);
        assert_eq!(
            options("a.pdf --single --output-profile profil.icc").profile,
            ProfileChoice::Given("profil.icc".into())
        );
        let named = parse(&[
            "a.pdf".into(),
            "--single".into(),
            "--output-profile".into(),
            "ISO Coated v2 (ECI)".into(),
        ]);
        assert!(matches!(named, Ok(Command::Impose(n))
            if n.profile == ProfileChoice::Given("ISO Coated v2 (ECI)".into())));
        assert!(error("a.pdf --single --output-profile").starts_with("--output-profile"));
        assert_eq!(o.language, Some(Language::En));
        assert_eq!(o.output, Some(PathBuf::from("out.pdf")));

        let o = options("a.pdf --single --paper 320x450 --no-marks --bleed off");
        assert_eq!(
            o.config.paper,
            PaperSize::Custom {
                width_mm: 320.0,
                height_mm: 450.0
            }
        );
        assert!(!o.config.crop_marks && !o.config.fold_marks && !o.config.fold_cross);
        assert_eq!(o.config.bleed, BleedMode::Off);
        assert_eq!(
            error("a.pdf --single --paper A0"),
            "--paper: BxH in mm (z. B. 320x450) oder ein Format wie A3"
        );
        assert_eq!(
            error("a.pdf --single --thickness"),
            "--thickness braucht eine Zahl (mm)"
        );
    }

    #[test]
    fn project_input() {
        let o = options("Fest.impo -o out.pdf --lang ja --output-profile none");
        assert_eq!(o.project, Some(PathBuf::from("Fest.impo")));
        assert_eq!(o.output, Some(PathBuf::from("out.pdf")));
        assert_eq!(o.language, Some(Language::Ja));
        assert_eq!(o.profile, ProfileChoice::None);
        assert_eq!(
            options("Fest.IMPO").project,
            Some(PathBuf::from("Fest.IMPO"))
        );
        assert_eq!(options("a.pdf --single").project, None);
        assert_eq!(
            error("Fest.impo --single --no-marks"),
            "Mit einer Projektdatei gelten ihre Einstellungen; erlaubt sind nur -o, \
             --output-profile und --lang (nicht: --single, --no-marks)."
        );
        assert_eq!(
            error("Fest.impo a.pdf"),
            "Eine Projektdatei steht allein, ohne weitere Eingaben: Fest.impo"
        );
    }

    #[test]
    fn grid() {
        let o = options("a.pdf --auto 8 --nup 2x2 --nup-mode stack --gutter 8 --no-unit-marks");
        assert_eq!(o.config.grid.mode, GridMode::CutStack);
        assert_eq!((o.config.grid.columns, o.config.grid.rows), (2, 2));
        assert_eq!(o.config.grid.gutter_x_mm, 8.0);
        assert!(!o.config.grid.unit_marks);
        let o = options("a.pdf --single --nup 3x1");
        assert_eq!(o.config.grid.mode, GridMode::NUp);
        let o = options("a.pdf --binding perfect --paper SRA3 --nup auto");
        assert!(o.config.grid.auto_count);
        assert_eq!(
            error("a.pdf --single --nup auto"),
            "--nup auto braucht ein festes Papierformat (--paper)."
        );
        assert!(error("a.pdf --single --nup 0x2").starts_with("--nup braucht"));
        assert!(error("a.pdf --single --nup 99999999999x2").starts_with("--nup: höchstens 50"));
    }
}
