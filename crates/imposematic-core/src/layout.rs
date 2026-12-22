// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::fmt;

use crate::i18n::texts;

pub const ALLOWED_SIGNATURE_SIZES: [usize; 8] = [4, 8, 12, 16, 20, 24, 28, 32];

pub const DEFAULT_SIGNATURE_SIZE: usize = 8;

pub const MAX_SIGNATURE_SIZE: usize = 9_600;

pub const MAX_GRID: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutError {
    EmptyDocument,
    NoSignatures,
    InvalidSignatureSize(i64),
    InvalidCrossSignatureSize(i64),
    SignatureTooLarge(usize),
    InsufficientCapacity { total: usize, needed: usize },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            LayoutError::EmptyDocument => texts::empty_document(),
            LayoutError::NoSignatures => texts::no_signatures(),
            LayoutError::InvalidSignatureSize(s) => texts::invalid_signature_size(*s),
            LayoutError::InvalidCrossSignatureSize(s) => texts::invalid_cross_signature_size(*s),
            LayoutError::SignatureTooLarge(s) => texts::signature_too_large(*s, MAX_SIGNATURE_SIZE),
            LayoutError::InsufficientCapacity { total, needed } => {
                texts::insufficient_capacity(*total, *needed)
            }
        };
        f.write_str(&text)
    }
}

impl std::error::Error for LayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FoldScheme {
    #[default]
    Simple,
    Cross,
}

impl FoldScheme {
    pub fn pages_per_sheet(self) -> usize {
        match self {
            FoldScheme::Simple => 4,
            FoldScheme::Cross => 8,
        }
    }

    pub fn page_multiple(self) -> usize {
        self.pages_per_sheet()
    }

    fn invalid_size(self, size: i64) -> LayoutError {
        match self {
            FoldScheme::Simple => LayoutError::InvalidSignatureSize(size),
            FoldScheme::Cross => LayoutError::InvalidCrossSignatureSize(size),
        }
    }
}

pub fn pad_to_multiple_of_four(n: usize) -> usize {
    n.div_ceil(4) * 4
}

pub fn pad_to_multiple_of_two(n: usize) -> usize {
    n.div_ceil(2) * 2
}

pub fn pad_to_multiple_of_eight(n: usize) -> usize {
    n.div_ceil(8) * 8
}

pub fn pad_to_scheme(n: usize, scheme: FoldScheme) -> usize {
    match scheme {
        FoldScheme::Simple => pad_to_multiple_of_four(n),
        FoldScheme::Cross => pad_to_multiple_of_eight(n),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Front,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub page: Option<usize>,
    pub side: Side,
    pub creep: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputSheet {
    pub signature: usize,
    pub sheet: usize,
    pub face: Face,
    pub left: Cell,
    pub right: Cell,
}

pub fn resolve_signatures(
    page_count: usize,
    single: bool,
    signatures: &[usize],
    scheme: FoldScheme,
) -> Result<Vec<usize>, LayoutError> {
    if page_count == 0 {
        return Err(LayoutError::EmptyDocument);
    }
    if single {
        return Ok(vec![pad_to_scheme(page_count, scheme)]);
    }
    if signatures.is_empty() {
        return Err(LayoutError::NoSignatures);
    }
    let multiple = scheme.page_multiple();
    if let Some(&bad) = signatures
        .iter()
        .find(|&&s| s == 0 || !s.is_multiple_of(multiple))
    {
        return Err(scheme.invalid_size(bad as i64));
    }
    if let Some(&large) = signatures.iter().find(|&&s| s > MAX_SIGNATURE_SIZE) {
        return Err(LayoutError::SignatureTooLarge(large));
    }
    let total: usize = signatures.iter().sum();
    if total < page_count {
        return Err(LayoutError::InsufficientCapacity {
            total,
            needed: page_count,
        });
    }
    Ok(signatures.to_vec())
}

fn signature_sheets(size: usize, base: usize, right_to_left: bool) -> Vec<OutputSheet> {
    let mut sheets = Vec::with_capacity(size / 2);
    for j in 0..size / 4 {
        let (mut front_left, mut front_right) = (size - 2 * j, 2 * j + 1);
        let (mut back_left, mut back_right) = (2 * j + 2, size - 2 * j - 1);
        if right_to_left {
            std::mem::swap(&mut front_left, &mut front_right);
            std::mem::swap(&mut back_left, &mut back_right);
        }
        let cell = |rel: usize, side: Side| Cell {
            page: Some(base + rel),
            side,
            creep: j,
        };
        sheets.push(OutputSheet {
            signature: 0,
            sheet: j,
            face: Face::Front,
            left: cell(front_left, Side::Left),
            right: cell(front_right, Side::Right),
        });
        sheets.push(OutputSheet {
            signature: 0,
            sheet: j,
            face: Face::Back,
            left: cell(back_left, Side::Left),
            right: cell(back_right, Side::Right),
        });
    }
    sheets
}

fn blank_if_padding(cell: Cell, original_page_count: usize) -> Cell {
    match cell.page {
        Some(page) if page > original_page_count => Cell { page: None, ..cell },
        _ => cell,
    }
}

pub fn build_layout(
    signatures: &[usize],
    original_page_count: usize,
    right_to_left: bool,
) -> Vec<OutputSheet> {
    let mut layout = Vec::new();
    let mut base = 0;
    for (index, &size) in signatures.iter().enumerate() {
        for s in signature_sheets(size, base, right_to_left) {
            layout.push(OutputSheet {
                signature: index,
                left: blank_if_padding(s.left, original_page_count),
                right: blank_if_padding(s.right, original_page_count),
                ..s
            });
        }
        base += size;
    }
    layout
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewSheet {
    pub signature: usize,
    pub sheet_in_signature: usize,
    pub front_left: Option<usize>,
    pub front_right: Option<usize>,
    pub back_left: Option<usize>,
    pub back_right: Option<usize>,
}

pub fn build_preview_sheets(
    signatures: &[usize],
    original_page_count: usize,
    right_to_left: bool,
) -> Vec<PreviewSheet> {
    build_layout(signatures, original_page_count, right_to_left)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| PreviewSheet {
            signature: pair[0].signature,
            sheet_in_signature: pair[0].sheet,
            front_left: pair[0].left.page,
            front_right: pair[0].right.page,
            back_left: pair[1].left.page,
            back_right: pair[1].right.page,
        })
        .collect()
}

pub fn auto_split_signatures(
    page_count: usize,
    signature_size: usize,
    scheme: FoldScheme,
) -> Result<Vec<usize>, LayoutError> {
    let multiple = scheme.page_multiple();
    if signature_size == 0 || !signature_size.is_multiple_of(multiple) {
        return Err(scheme.invalid_size(signature_size as i64));
    }
    let mut remaining = pad_to_scheme(page_count, scheme);
    let mut result = Vec::new();
    while remaining > signature_size {
        result.push(signature_size);
        remaining -= signature_size;
    }
    if remaining > 0 {
        result.push(pad_to_scheme(remaining, scheme));
    }
    Ok(result)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BindingStyle {
    #[default]
    Saddle,
    Perfect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerfectSheet {
    pub sheet: usize,
    pub front: Option<usize>,
    pub back: Option<usize>,
}

pub fn build_perfect_layout(page_count: usize, single_sided: bool) -> Vec<PerfectSheet> {
    if page_count == 0 {
        return Vec::new();
    }
    if single_sided {
        return (0..page_count)
            .map(|j| PerfectSheet {
                sheet: j,
                front: Some(j + 1),
                back: None,
            })
            .collect();
    }
    let within = |p: usize| (p <= page_count).then_some(p);
    (0..pad_to_multiple_of_two(page_count) / 2)
        .map(|j| PerfectSheet {
            sheet: j,
            front: within(2 * j + 1),
            back: within(2 * j + 2),
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GridMode {
    #[default]
    Off,
    NUp,
    CutStack,
}

pub fn grid_assignments(
    unit_count: usize,
    mode: GridMode,
    cell_count: usize,
) -> Vec<Vec<Option<usize>>> {
    if unit_count == 0 {
        return Vec::new();
    }
    let k = cell_count.max(1);
    match mode {
        GridMode::Off => (0..unit_count).map(|u| vec![Some(u)]).collect(),
        GridMode::NUp => (0..unit_count).map(|u| vec![Some(u); k]).collect(),
        GridMode::CutStack => {
            let n = unit_count.div_ceil(k);
            (0..n)
                .map(|j| {
                    (0..k)
                        .map(|p| {
                            let unit = p * n + j;
                            (unit < unit_count).then_some(unit)
                        })
                        .collect()
                })
                .collect()
        }
    }
}

pub fn mirrored_cell_index(cell: usize, columns: usize) -> usize {
    if columns == 0 {
        return cell;
    }
    let row = cell / columns;
    let col = cell % columns;
    row * columns + (columns - 1 - col)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossCell {
    pub page: Option<usize>,
    pub row: usize,
    pub column: usize,
    pub creep: usize,
}

impl CrossCell {
    pub fn rotated(&self) -> bool {
        self.row == 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossFoldSheet {
    pub signature: usize,
    pub packet: usize,
    pub front: [CrossCell; 4],
    pub back: [CrossCell; 4],
}

pub fn build_cross_fold_layout(
    signatures: &[usize],
    original_page_count: usize,
    right_to_left: bool,
) -> Vec<CrossFoldSheet> {
    let padded: Vec<usize> = signatures
        .iter()
        .map(|&s| pad_to_multiple_of_eight(s))
        .collect();
    let layout = build_layout(&padded, original_page_count, right_to_left);
    let cell = |c: &Cell, row: usize, column: usize| CrossCell {
        page: c.page,
        row,
        column,
        creep: c.creep,
    };

    let mut result = Vec::new();
    let mut packet = 0;
    let mut last_signature = None;
    for quad in layout.as_chunks::<4>().0 {
        let (outer_front, outer_back, inner_front, inner_back) =
            (&quad[0], &quad[1], &quad[2], &quad[3]);
        if outer_front.signature != inner_front.signature {
            break;
        }
        if last_signature != Some(outer_front.signature) {
            last_signature = Some(outer_front.signature);
            packet = 0;
        }
        result.push(CrossFoldSheet {
            signature: outer_front.signature,
            packet,
            front: [
                cell(&outer_front.left, 0, 0),
                cell(&outer_front.right, 0, 1),
                cell(&inner_back.right, 1, 0),
                cell(&inner_back.left, 1, 1),
            ],
            back: [
                cell(&outer_back.left, 0, 0),
                cell(&outer_back.right, 0, 1),
                cell(&inner_front.right, 1, 0),
                cell(&inner_front.left, 1, 1),
            ],
        });
        packet += 1;
    }
    result
}

pub fn cross_packets_per_signature(size: usize) -> usize {
    (pad_to_multiple_of_eight(size) / 8).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces(layout: &[OutputSheet]) -> Vec<(Face, Option<usize>, Option<usize>)> {
        layout
            .iter()
            .map(|s| (s.face, s.left.page, s.right.page))
            .collect()
    }

    #[test]
    fn test_padding() {
        assert_eq!(pad_to_multiple_of_four(0), 0);
        assert_eq!(pad_to_multiple_of_four(1), 4);
        assert_eq!(pad_to_multiple_of_four(4), 4);
        assert_eq!(pad_to_multiple_of_four(5), 8);
        assert_eq!(pad_to_multiple_of_four(30), 32);
    }

    #[test]
    fn test_resolve_signatures() {
        let simple = FoldScheme::Simple;
        assert_eq!(resolve_signatures(6, true, &[], simple), Ok(vec![8]));
        assert_eq!(
            resolve_signatures(40, false, &[16, 16, 8], simple),
            Ok(vec![16, 16, 8])
        );
        assert_eq!(
            resolve_signatures(10, false, &[6], simple),
            Err(LayoutError::InvalidSignatureSize(6))
        );
        assert_eq!(
            resolve_signatures(100, false, &[16, 16], simple),
            Err(LayoutError::InsufficientCapacity {
                total: 32,
                needed: 100
            })
        );
        assert_eq!(
            resolve_signatures(0, true, &[], simple),
            Err(LayoutError::EmptyDocument)
        );
        assert_eq!(
            resolve_signatures(4, false, &[], simple),
            Err(LayoutError::NoSignatures)
        );
        assert_eq!(
            resolve_signatures(4, false, &[0], simple),
            Err(LayoutError::InvalidSignatureSize(0))
        );
        assert_eq!(
            resolve_signatures(4, false, &[MAX_SIGNATURE_SIZE], simple),
            Ok(vec![MAX_SIGNATURE_SIZE])
        );
        for large in [MAX_SIGNATURE_SIZE + 4, 400_000_000_000, usize::MAX - 3] {
            assert_eq!(
                resolve_signatures(4, false, &[large, large], simple),
                Err(LayoutError::SignatureTooLarge(large))
            );
        }
    }

    #[test]
    fn test_layout_8page() {
        let layout = build_layout(&[8], 8, false);
        assert_eq!(
            faces(&layout),
            vec![
                (Face::Front, Some(8), Some(1)),
                (Face::Back, Some(2), Some(7)),
                (Face::Front, Some(6), Some(3)),
                (Face::Back, Some(4), Some(5)),
            ]
        );
    }

    #[test]
    fn test_layout_formula_all_sizes() {
        for &size in &ALLOWED_SIGNATURE_SIZES {
            let layout = build_layout(&[size], size, false);
            assert_eq!(layout.len(), size / 2);
            let mut seen: Vec<usize> = layout
                .iter()
                .flat_map(|s| [s.left.page.unwrap(), s.right.page.unwrap()])
                .collect();
            seen.sort_unstable();
            assert_eq!(seen, (1..=size).collect::<Vec<_>>());
            for (j, pair) in layout.as_chunks::<2>().0.iter().enumerate() {
                let (front, back) = (&pair[0], &pair[1]);
                assert_eq!(front.left.page, Some(size - 2 * j));
                assert_eq!(front.right.page, Some(2 * j + 1));
                assert_eq!(back.left.page, Some(2 * j + 2));
                assert_eq!(back.right.page, Some(size - 2 * j - 1));
                assert_eq!(back.left.page.unwrap(), front.right.page.unwrap() + 1);
                if j == size / 4 - 1 {
                    assert_eq!(back.left.page.unwrap() + 1, back.right.page.unwrap());
                }
            }
        }
    }

    #[test]
    fn test_layout_16page_table() {
        let layout = build_layout(&[16], 16, false);
        assert_eq!(
            faces(&layout),
            vec![
                (Face::Front, Some(16), Some(1)),
                (Face::Back, Some(2), Some(15)),
                (Face::Front, Some(14), Some(3)),
                (Face::Back, Some(4), Some(13)),
                (Face::Front, Some(12), Some(5)),
                (Face::Back, Some(6), Some(11)),
                (Face::Front, Some(10), Some(7)),
                (Face::Back, Some(8), Some(9)),
            ]
        );
    }

    #[test]
    fn test_layout_multi_signature() {
        let layout = build_layout(&[4, 4], 8, false);
        let got: Vec<_> = layout
            .iter()
            .map(|s| (s.signature, s.face, s.left.page, s.right.page))
            .collect();
        assert_eq!(
            got,
            vec![
                (0, Face::Front, Some(4), Some(1)),
                (0, Face::Back, Some(2), Some(3)),
                (1, Face::Front, Some(8), Some(5)),
                (1, Face::Back, Some(6), Some(7)),
            ]
        );
    }

    #[test]
    fn test_layout_variable_signatures() {
        let layout = build_layout(&[16, 16, 8], 40, false);
        assert_eq!(layout.len(), 20);
        let third: Vec<_> = layout.iter().filter(|s| s.signature == 2).collect();
        assert_eq!(third[0].left.page, Some(40));
        assert_eq!(third[0].right.page, Some(33));
        assert_eq!(third[3].left.page, Some(36));
        assert_eq!(third[3].right.page, Some(37));
    }

    #[test]
    fn test_layout_blank_padding() {
        let layout = build_layout(&[8], 7, false);
        assert_eq!(layout[0].left.page, None);
        assert_eq!(layout[0].right.page, Some(1));
        assert_eq!(layout[1].right.page, Some(7));
    }

    #[test]
    fn test_creep_index() {
        let layout = build_layout(&[8, 8], 16, false);
        let creeps: Vec<_> = layout.iter().map(|s| s.left.creep).collect();
        assert_eq!(creeps, vec![0, 0, 1, 1, 0, 0, 1, 1]);
    }

    #[test]
    fn test_auto_split() {
        let s = FoldScheme::Simple;
        assert_eq!(DEFAULT_SIGNATURE_SIZE, 8);
        assert_eq!(auto_split_signatures(20, 8, s), Ok(vec![8, 8, 4]));
        assert_eq!(auto_split_signatures(16, 8, s), Ok(vec![8, 8]));
        assert_eq!(auto_split_signatures(6, 8, s), Ok(vec![8]));
        assert_eq!(
            auto_split_signatures(100, 16, s),
            Ok(vec![16, 16, 16, 16, 16, 16, 4])
        );
        assert_eq!(auto_split_signatures(40, 12, s), Ok(vec![12, 12, 12, 4]));
        assert_eq!(
            auto_split_signatures(20, 6, s),
            Err(LayoutError::InvalidSignatureSize(6))
        );
        assert_eq!(
            auto_split_signatures(20, 0, s),
            Err(LayoutError::InvalidSignatureSize(0))
        );
    }

    #[test]
    fn test_layout_rtl() {
        let layout = build_layout(&[8], 8, true);
        assert_eq!(
            faces(&layout),
            vec![
                (Face::Front, Some(1), Some(8)),
                (Face::Back, Some(7), Some(2)),
                (Face::Front, Some(3), Some(6)),
                (Face::Back, Some(5), Some(4)),
            ]
        );
        let creeps: Vec<_> = layout.iter().map(|s| s.left.creep).collect();
        assert_eq!(creeps, vec![0, 0, 1, 1]);
        let sheets = build_preview_sheets(&[8], 7, true);
        assert_eq!(sheets[0].front_left, Some(1));
        assert_eq!(sheets[0].front_right, None);
    }

    #[test]
    fn test_preview_sheets() {
        let sheets = build_preview_sheets(&[8], 8, false);
        let got: Vec<_> = sheets
            .iter()
            .map(|s| [s.front_left, s.front_right, s.back_left, s.back_right])
            .collect();
        assert_eq!(
            got,
            vec![
                [Some(8), Some(1), Some(2), Some(7)],
                [Some(6), Some(3), Some(4), Some(5)]
            ]
        );
        assert!(sheets.iter().all(|s| s.signature == 0));
        let padded = build_preview_sheets(&[8], 7, false);
        assert_eq!(padded[0].front_left, None);
        assert_eq!(padded[0].front_right, Some(1));
    }

    #[test]
    fn test_perfect_layout() {
        assert_eq!(pad_to_multiple_of_two(5), 6);
        assert_eq!(pad_to_multiple_of_two(6), 6);
        assert_eq!(pad_to_multiple_of_two(1), 2);
        assert_eq!(pad_to_multiple_of_two(0), 0);
        let pairs = |sheets: Vec<PerfectSheet>| -> Vec<[Option<usize>; 2]> {
            sheets.iter().map(|s| [s.front, s.back]).collect()
        };
        assert_eq!(
            pairs(build_perfect_layout(6, false)),
            vec![[Some(1), Some(2)], [Some(3), Some(4)], [Some(5), Some(6)]]
        );
        let odd = build_perfect_layout(5, false);
        assert_eq!(odd.len(), 3);
        assert_eq!(odd[2].front, Some(5));
        assert_eq!(odd[2].back, None);
        assert_eq!(odd.iter().map(|s| s.sheet).collect::<Vec<_>>(), [0, 1, 2]);
        assert!(build_perfect_layout(0, false).is_empty());
        assert_eq!(
            pairs(build_perfect_layout(5, true)),
            (1..=5).map(|p| [Some(p), None]).collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_grid_assignments() {
        let s = |v: &[Option<usize>]| v.to_vec();
        assert_eq!(
            grid_assignments(3, GridMode::Off, 4),
            vec![s(&[Some(0)]), s(&[Some(1)]), s(&[Some(2)])]
        );
        assert_eq!(
            grid_assignments(3, GridMode::NUp, 4),
            (0..3).map(|u| vec![Some(u); 4]).collect::<Vec<_>>()
        );
        assert_eq!(
            grid_assignments(4, GridMode::CutStack, 4),
            vec![s(&[Some(0), Some(1), Some(2), Some(3)])]
        );
        assert_eq!(
            grid_assignments(5, GridMode::CutStack, 4),
            vec![
                s(&[Some(0), Some(2), Some(4), None]),
                s(&[Some(1), Some(3), None, None])
            ]
        );
        assert_eq!(
            grid_assignments(8, GridMode::CutStack, 2),
            vec![
                s(&[Some(0), Some(4)]),
                s(&[Some(1), Some(5)]),
                s(&[Some(2), Some(6)]),
                s(&[Some(3), Some(7)])
            ]
        );
        assert!(grid_assignments(0, GridMode::NUp, 4).is_empty());
        let mirror = |cols: usize, n: usize| -> Vec<usize> {
            (0..n).map(|c| mirrored_cell_index(c, cols)).collect()
        };
        assert_eq!(mirror(2, 4), [1, 0, 3, 2]);
        assert_eq!(mirror(3, 6), [2, 1, 0, 5, 4, 3]);
        assert_eq!(mirror(1, 3), [0, 1, 2]);
    }

    fn pages(cells: &[CrossCell; 4]) -> Vec<Option<usize>> {
        cells.iter().map(|c| c.page).collect()
    }

    #[test]
    fn test_cross_layout() {
        let sheets = build_cross_fold_layout(&[8], 8, false);
        assert_eq!(sheets.len(), 1);
        let s = &sheets[0];
        assert_eq!(pages(&s.front), [Some(8), Some(1), Some(5), Some(4)]);
        assert_eq!(pages(&s.back), [Some(2), Some(7), Some(3), Some(6)]);
        assert_eq!(
            s.front.map(|c| c.rotated()),
            [false, false, true, true],
            "untere Reihe aufrecht, obere gedreht"
        );
        assert_eq!(s.back.map(|c| c.rotated()), [false, false, true, true]);
        assert_eq!(s.front.map(|c| c.creep), [0, 0, 1, 1]);
    }

    #[test]
    fn test_cross_duplex_pairing() {
        let sheets = build_cross_fold_layout(&[16, 8], 24, false);
        assert!(!sheets.is_empty());
        for sheet in &sheets {
            for cell in &sheet.front {
                let front = cell.page.expect("keine Leerseite erwartet");
                let back = sheet
                    .back
                    .iter()
                    .find(|b| b.row == cell.row && b.column == 1 - cell.column)
                    .and_then(|b| b.page)
                    .expect("Gegenstück hinten");
                let partner = if front % 2 == 1 { front + 1 } else { front - 1 };
                assert_eq!(back, partner, "Blatt {front}/{partner}");
            }
        }
    }

    #[test]
    fn test_cross_nested_zine() {
        let sheets = build_cross_fold_layout(&[16], 16, false);
        assert_eq!(sheets.len(), 2);
        assert_eq!(
            pages(&sheets[0].front),
            [Some(16), Some(1), Some(13), Some(4)]
        );
        assert_eq!(
            pages(&sheets[0].back),
            [Some(2), Some(15), Some(3), Some(14)]
        );
        assert_eq!(
            pages(&sheets[1].front),
            [Some(12), Some(5), Some(9), Some(8)]
        );
        assert_eq!(
            pages(&sheets[1].back),
            [Some(6), Some(11), Some(7), Some(10)]
        );
        assert_eq!(sheets[1].front.map(|c| c.creep), [2, 2, 3, 3]);
        assert_eq!(sheets.iter().map(|s| s.packet).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn test_cross_signatures() {
        let c = FoldScheme::Cross;
        assert_eq!(pad_to_multiple_of_eight(0), 0);
        assert_eq!(pad_to_multiple_of_eight(1), 8);
        assert_eq!(pad_to_multiple_of_eight(8), 8);
        assert_eq!(pad_to_multiple_of_eight(9), 16);
        assert_eq!(resolve_signatures(5, true, &[], c), Ok(vec![8]));
        assert_eq!(resolve_signatures(20, false, &[8, 16], c), Ok(vec![8, 16]));
        assert_eq!(
            resolve_signatures(12, false, &[12], c),
            Err(LayoutError::InvalidCrossSignatureSize(12))
        );
        assert_eq!(auto_split_signatures(20, 8, c), Ok(vec![8, 8, 8]));
        assert_eq!(
            auto_split_signatures(20, 12, c),
            Err(LayoutError::InvalidCrossSignatureSize(12))
        );
        let sheets = build_cross_fold_layout(&[8], 6, false);
        assert_eq!(pages(&sheets[0].front), [None, Some(1), Some(5), Some(4)]);
        assert_eq!(pages(&sheets[0].back), [Some(2), None, Some(3), Some(6)]);
        let multi = build_cross_fold_layout(&[16, 8], 24, false);
        assert_eq!(
            multi
                .iter()
                .map(|s| (s.signature, s.packet))
                .collect::<Vec<_>>(),
            [(0, 0), (0, 1), (1, 0)]
        );
        assert_eq!(cross_packets_per_signature(16), 2);
        assert_eq!(cross_packets_per_signature(4), 1);
    }

    #[test]
    fn test_cross_rtl_mirrors_columns() {
        let ltr = build_cross_fold_layout(&[8], 8, false);
        let rtl = build_cross_fold_layout(&[8], 8, true);
        assert_eq!(pages(&rtl[0].front), [Some(1), Some(8), Some(4), Some(5)]);
        assert_eq!(pages(&rtl[0].back), [Some(7), Some(2), Some(6), Some(3)]);
        assert_ne!(ltr, rtl);
    }
}
