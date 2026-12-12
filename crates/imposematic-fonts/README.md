# imposematic-fonts

Schriften, die ImposeMatic in das Druck-PDF einbettet. Nur die Glyphen, die auf
dem Bogen stehen, wandern als Teilmenge in die Ausgabe.

| Datei | Schrift | Herkunft | Lizenz |
|---|---|---|---|
| `fonts/NotoSans-Regular.ttf` | Noto Sans Regular, ohne Hinting | [notofonts/notofonts.github.io](https://github.com/notofonts/notofonts.github.io/tree/main/fonts/NotoSans/unhinted/ttf) | SIL OFL 1.1, `fonts/OFL-NotoSans.txt` |
| `fonts/NotoSansJP-Regular.otf` | Noto Sans JP Regular 2.004 (Teilmenge JP von Noto Sans CJK) | [notofonts/noto-cjk](https://github.com/notofonts/noto-cjk/tree/main/Sans/SubsetOTF/JP) | SIL OFL 1.1, `fonts/OFL-NotoSansJP.txt` |

Die Schriften sind Daten, kein Programmcode. Die OFL erlaubt, sie zusammen mit
Software weiterzugeben; Dokumente, in die sie eingebettet werden (hier das
Druck-PDF), fallen nicht unter die Lizenz. `cargo deny` führt den Crate deshalb
mit einer Ausnahme für OFL-1.1 (siehe `deny.toml`).

Prüfsummen (SHA-256):

```
f3961a9cde016d41a4879aecda1474d3a36d6bf54fa0e4643de029cc2248b0e8  NotoSans-Regular.ttf
dff723ba59d57d136764a04b9b2d03205544f7cd785a711442d6d2d085ac5073  NotoSansJP-Regular.otf
```
