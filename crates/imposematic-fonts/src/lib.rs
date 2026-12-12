// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

pub static NOTO_SANS: &[u8] = include_bytes!("../fonts/NotoSans-Regular.ttf");

pub static NOTO_SANS_JP: &[u8] = include_bytes!("../fonts/NotoSansJP-Regular.otf");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_files() {
        assert_eq!(&NOTO_SANS[..4], &[0, 1, 0, 0]);
        assert_eq!(&NOTO_SANS_JP[..4], b"OTTO");
    }
}
