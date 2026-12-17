//! Dış veriyi (CSV/metin ve hesap tablosu hücreleri) çalışma sayfasına çevirir.
//!
//! Bu modül dosya okumaz: kabuk dosyayı okur, bayt ya da hücre olarak verir.
//! Burada yalnızca karakter kodlaması, ayırıcı, ondalık işareti, başlık
//! satırı ve sütun türü kararları verilir; böylece kurallar test edilebilir
//! ve WebAssembly'de de aynı çalışır.
//!
//! Kurallar (docs/SAYISAL-DOGRULAMA.md "Tanımlar"):
//! - Kodlama: UTF-8 (BOM'lu ya da BOM'suz), UTF-16 (BOM'lu); hiçbiri değilse
//!   Windows-1254 (Türkçe Excel'in "CSV (noktalı virgülle ayrılmış)" çıktısı).
//! - Ayırıcı: ilk satırda tırnak dışında en çok geçen sekme, `;`, `,` ya da `|`.
//! - Ondalık: ayırıcı virgülse nokta; değilse virgüllü ondalık sayı görünümü
//!   noktalıdan fazlaysa virgül.
//! - Sütun, boş olmayan hücrelerin tamamı sayıysa sayısal, değilse metindir.
//!   `*`, `NA`, `N/A`, `#N/A` ve boş hücre eksik değerdir.

use serde::{Deserialize, Serialize};

use crate::data::{Column, ColumnData, ColumnId, Worksheet};
use crate::error::{StatError, StatResult};

/// Hesap tablosundan ya da metinden gelen tek hücre.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Number(f64),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecimalMark {
    #[default]
    Auto,
    Dot,
    Comma,
}

/// Başlık satırı: `Auto` ilk satıra bakarak karar verir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderRow {
    #[default]
    Auto,
    Yes,
    No,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DelimitedOptions {
    /// `None` ise otomatik bulunur.
    #[serde(default)]
    pub delimiter: Option<char>,
    #[serde(default)]
    pub decimal: DecimalMark,
    #[serde(default)]
    pub header: HeaderRow,
}

/// İçe aktarmanın sonucu ve verilen kararlar (arayüz kullanıcıya gösterir).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Imported {
    pub worksheet: Worksheet,
    /// Veri satırı sayısı (başlık hariç).
    pub rows: usize,
    pub header: bool,
    /// Yalnız metin dosyalarında dolu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delimiter: Option<char>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimal: Option<DecimalMark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
}

/// Baytları metne çevirir ve kullanılan kodlamanın adını döndürür.
pub fn decode_text(bytes: &[u8]) -> (String, &'static str) {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(rest).into_owned(), "UTF-8");
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return (decode_utf16(rest, u16::from_le_bytes), "UTF-16");
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return (decode_utf16(rest, u16::from_be_bytes), "UTF-16");
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => (s.to_owned(), "UTF-8"),
        Err(_) => (
            bytes.iter().map(|&b| windows_1254(b)).collect(),
            "Windows-1254",
        ),
    }
}

fn decode_utf16(bytes: &[u8], f: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|&c| f(c));
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Windows-1254 (Türkçe) kod sayfası. Latin-1'den farkı 0x80–0x9F aralığı
/// ve altı Türkçe harftir (Unicode Consortium eşleme tablosu CP1254.TXT).
fn windows_1254(b: u8) -> char {
    const HIGH: [u16; 32] = [
        0x20AC, 0xFFFD, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160,
        0x2039, 0x0152, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022,
        0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0xFFFD, 0xFFFD, 0x0178,
    ];
    let code = match b {
        0x80..=0x9F => HIGH[(b - 0x80) as usize],
        0xD0 => 0x011E, // Ğ
        0xDD => 0x0130, // İ
        0xDE => 0x015E, // Ş
        0xF0 => 0x011F, // ğ
        0xFD => 0x0131, // ı
        0xFE => 0x015F, // ş
        _ => b as u16,
    };
    char::from_u32(code as u32).unwrap_or(char::REPLACEMENT_CHARACTER)
}

const DELIMITERS: [char; 4] = ['\t', ';', ',', '|'];

/// İlk satırda (tırnak dışında) en sık geçen ayırıcı; eşitlikte listedeki
/// sıra (sekme, noktalı virgül, virgül, dikey çizgi) önceliklidir.
pub fn detect_delimiter(text: &str) -> Option<char> {
    let mut counts = [0usize; DELIMITERS.len()];
    let mut quoted = false;
    for ch in text.chars() {
        match ch {
            '"' => quoted = !quoted,
            '\n' | '\r' if !quoted => break,
            _ if !quoted => {
                if let Some(i) = DELIMITERS.iter().position(|&d| d == ch) {
                    counts[i] += 1;
                }
            }
            _ => {}
        }
    }
    let (best, &n) = counts
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(&a.0)))?;
    (n > 0).then_some(DELIMITERS[best])
}

/// RFC 4180 tarzı ayrıştırma: çift tırnak içindeki ayırıcı ve satır sonu
/// veridir, `""` tek tırnak karakteridir. Sondaki tamamen boş satırlar atılır.
pub fn split_delimited(text: &str, delimiter: Option<char>) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        match ch {
            '"' if field.trim().is_empty() => {
                field.clear();
                quoted = true;
            }
            '\r' | '\n' => {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c if Some(c) == delimiter => row.push(std::mem::take(&mut field)),
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    while rows
        .last()
        .is_some_and(|r| r.iter().all(|f| f.trim().is_empty()))
    {
        rows.pop();
    }
    rows
}

fn is_missing(s: &str) -> bool {
    matches!(s, "" | "*" | "NA" | "N/A" | "#N/A" | "na" | "n/a")
}

fn simple_decimal(s: &str, mark: char) -> bool {
    let s = s.strip_prefix(['-', '+']).unwrap_or(s);
    match s.split_once(mark) {
        Some((a, b)) => {
            a.chars().all(|c| c.is_ascii_digit())
                && !b.is_empty()
                && b.chars().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

/// Ondalık işaretini hücre görünümlerinden tahmin eder.
pub fn detect_decimal<'a>(fields: impl Iterator<Item = &'a str>) -> DecimalMark {
    let (mut comma, mut dot) = (0usize, 0usize);
    for f in fields {
        let f = f.trim();
        if simple_decimal(f, ',') {
            comma += 1;
        } else if simple_decimal(f, '.') {
            dot += 1;
        }
    }
    if comma > dot {
        DecimalMark::Comma
    } else {
        DecimalMark::Dot
    }
}

/// `\d{1,3}(G\d{3})+` biçiminde binlik gruplu mu?
fn grouped(int_part: &str, sep: char) -> bool {
    let mut parts = int_part.split(sep);
    let first = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    !rest.is_empty()
        && (1..=3).contains(&first.len())
        && first.chars().all(|c| c.is_ascii_digit())
        && rest
            .iter()
            .all(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_digit()))
}

/// Metni sayıya çevirir. `inf`, `nan` gibi sözcükler sayı sayılmaz; binlik
/// ayırıcı yalnız doğru gruplandığında kabul edilir.
pub fn parse_number(s: &str, decimal: DecimalMark) -> Option<f64> {
    let s = s.trim();
    if s.is_empty()
        || !s
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | ',' | 'e' | 'E'))
        || !s.chars().any(|c| c.is_ascii_digit())
    {
        return None;
    }
    let (dec, group) = match decimal {
        DecimalMark::Comma => (',', '.'),
        _ => ('.', ','),
    };
    let (sign, body) = match s.strip_prefix(['-', '+']) {
        Some(b) => (&s[..1], b),
        None => ("", s),
    };
    let (mantissa, exp) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], &body[i..]),
        None => (body, ""),
    };
    let (int_part, frac) = match mantissa.split_once(dec) {
        Some((a, b)) => (a, Some(b)),
        None => (mantissa, None),
    };
    if frac.is_some_and(|f| f.contains([dec, group])) {
        return None;
    }
    let int_clean = if int_part.contains(group) {
        if !grouped(int_part, group) {
            return None;
        }
        int_part.replace(group, "")
    } else {
        int_part.to_owned()
    };
    let normalized = match frac {
        Some(f) => format!("{sign}{int_clean}.{f}{exp}"),
        None => format!("{sign}{int_clean}{exp}"),
    };
    normalized.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Metin dosyasını çalışma sayfasına çevirir.
pub fn import_delimited(
    bytes: &[u8],
    options: &DelimitedOptions,
    id: &str,
    name: &str,
) -> StatResult<Imported> {
    let (text, encoding) = decode_text(bytes);
    let delimiter = options.delimiter.or_else(|| detect_delimiter(&text));
    let grid = split_delimited(&text, delimiter);
    let decimal = match (options.decimal, delimiter) {
        (DecimalMark::Auto, Some(',')) => DecimalMark::Dot,
        (DecimalMark::Auto, _) => detect_decimal(grid.iter().flatten().map(String::as_str)),
        (d, _) => d,
    };
    let cells = grid
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|f| {
                    let t = f.trim();
                    if is_missing(t) {
                        Cell::Empty
                    } else if let Some(v) = parse_number(t, decimal) {
                        Cell::Number(v)
                    } else {
                        Cell::Text(t.to_owned())
                    }
                })
                .collect()
        })
        .collect();
    let mut out = import_cells(cells, options.header, id, name)?;
    out.delimiter = delimiter;
    out.decimal = Some(decimal);
    out.encoding = Some(encoding.to_owned());
    Ok(out)
}

fn cell_text(c: &Cell) -> Option<String> {
    match c {
        Cell::Empty => None,
        Cell::Number(v) => Some(v.to_string()),
        Cell::Text(s) => Some(s.clone()),
    }
}

/// Hücre tablosunu (ör. hesap tablosundan) çalışma sayfasına çevirir.
/// Baştaki tamamen boş satırlar ve sondaki tamamen boş sütunlar atılır.
pub fn import_cells(
    mut cells: Vec<Vec<Cell>>,
    header: HeaderRow,
    id: &str,
    name: &str,
) -> StatResult<Imported> {
    let blank = |r: &Vec<Cell>| r.iter().all(|c| matches!(c, Cell::Empty));
    while cells.first().is_some_and(blank) {
        cells.remove(0);
    }
    while cells.last().is_some_and(blank) {
        cells.pop();
    }
    // Metin hücresindeki eksik değer işaretleri.
    for c in cells.iter_mut().flatten() {
        if let Cell::Text(s) = c
            && is_missing(s.trim())
        {
            *c = Cell::Empty;
        }
    }
    let width = cells
        .iter()
        .map(|r| {
            r.iter()
                .rposition(|c| !matches!(c, Cell::Empty))
                .map_or(0, |i| i + 1)
        })
        .max()
        .unwrap_or(0);
    if width == 0 {
        return Err(StatError::InvalidFile {
            message: "dosyada veri yok".into(),
        });
    }
    for r in cells.iter_mut() {
        r.resize(width, Cell::Empty);
    }

    let use_header = match header {
        HeaderRow::Yes => true,
        HeaderRow::No => false,
        HeaderRow::Auto => {
            let first = &cells[0];
            let all_text = first
                .iter()
                .all(|c| matches!(c, Cell::Text(_) | Cell::Empty))
                && first.iter().any(|c| matches!(c, Cell::Text(_)));
            let number_below = cells[1..]
                .iter()
                .flatten()
                .any(|c| matches!(c, Cell::Number(_)));
            let all_text_file = cells[1..]
                .iter()
                .flatten()
                .all(|c| !matches!(c, Cell::Number(_)));
            all_text && cells.len() > 1 && (number_below || all_text_file)
        }
    };
    let (head, body) = if use_header {
        (Some(&cells[0]), &cells[1..])
    } else {
        (None, &cells[..])
    };

    let mut used: Vec<String> = Vec::new();
    let mut columns = Vec::with_capacity(width);
    for j in 0..width {
        let base = head
            .and_then(|h| cell_text(&h[j]))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("C{}", j + 1));
        let mut col_name = base.clone();
        let mut k = 2;
        while used.contains(&col_name) {
            col_name = format!("{base} ({k})");
            k += 1;
        }
        used.push(col_name.clone());

        let values: Vec<&Cell> = body.iter().map(|r| &r[j]).collect();
        let numeric = values.iter().all(|c| !matches!(c, Cell::Text(_)));
        let data = if numeric {
            ColumnData::Numeric(
                values
                    .iter()
                    .map(|c| match c {
                        Cell::Number(v) => Some(*v),
                        _ => None,
                    })
                    .collect(),
            )
        } else {
            ColumnData::Text(values.iter().map(|c| cell_text(c)).collect())
        };
        columns.push(Column {
            id: ColumnId(format!("{id}c{}", j + 1)),
            name: col_name,
            unit: None,
            description: None,
            data,
        });
    }
    let mut worksheet = Worksheet::new(id, name);
    worksheet.columns = columns;
    Ok(Imported {
        worksheet,
        rows: body.len(),
        header: use_header,
        delimiter: None,
        decimal: None,
        encoding: None,
    })
}

/// Excel seri tarihini (1899-12-30'dan bu yana gün; 1900 artık yıl hatası
/// 60'tan büyük serilerde zaten bu başlangıçla düzelir) metne çevirir.
/// Saat bileşeni yoksa `YYYY-AA-GG`, varsa `YYYY-AA-GG SS:DD:ss`.
pub fn excel_serial_text(serial: f64) -> String {
    let mut days = serial.floor() as i64;
    let mut secs = ((serial - serial.floor()) * 86_400.0).round() as i64;
    if secs >= 86_400 {
        days += 1;
        secs -= 86_400;
    }
    // 1899-12-30 → 1970-01-01 arası 25 569 gün.
    let (y, m, d) = civil_from_days(days - 25_569);
    if secs == 0 {
        format!("{y:04}-{m:02}-{d:02}")
    } else {
        format!(
            "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
            secs / 3600,
            secs / 60 % 60,
            secs % 60
        )
    }
}

/// H. Hinnant'ın `civil_from_days` algoritması (kamu malı).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> DelimitedOptions {
        DelimitedOptions::default()
    }

    fn numeric(ws: &Worksheet, j: usize) -> &Vec<Option<f64>> {
        match &ws.columns[j].data {
            ColumnData::Numeric(v) => v,
            other => panic!("sayısal değil: {other:?}"),
        }
    }

    #[test]
    fn turkish_excel_csv_semicolon_comma_cp1254() {
        // Türkçe Excel "CSV (noktalı virgülle ayrılmış)" çıktısı: Windows-1254,
        // `;` ayırıcı, virgül ondalık, binlik nokta. Baytlar elle yazıldı:
        // 0xC7 = Ç, 0xFD = ı, 0xDE = Ş, 0xF0 = ğ.
        let mut bytes = b"\xC7ap (mm);Vardiya;A\xF0\xFDrl\xFDk\r\n".to_vec();
        bytes.extend_from_slice(b"25,0154;Sabah;1.250,5\r\n");
        bytes.extend_from_slice(b"24,9987;\xDEafak;*\r\n");
        bytes.extend_from_slice(b"\"25,0029\";\"Ak\xFEam; ge\xE7\";980\r\n\r\n");
        let r = import_delimited(&bytes, &opts(), "ws1", "Veri").unwrap();
        assert_eq!(r.encoding.as_deref(), Some("Windows-1254"));
        assert_eq!(r.delimiter, Some(';'));
        assert_eq!(r.decimal, Some(DecimalMark::Comma));
        assert!(r.header);
        assert_eq!(r.rows, 3);
        let ws = &r.worksheet;
        let names: Vec<&str> = ws.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Çap (mm)", "Vardiya", "Ağırlık"]);
        assert_eq!(
            numeric(ws, 0),
            &vec![Some(25.0154), Some(24.9987), Some(25.0029)]
        );
        assert_eq!(
            ws.columns[1].data,
            ColumnData::Text(vec![
                Some("Sabah".into()),
                Some("Şafak".into()),
                Some("Akşam; geç".into())
            ])
        );
        assert_eq!(numeric(ws, 2), &vec![Some(1250.5), None, Some(980.0)]);
    }

    #[test]
    fn comma_csv_with_dot_decimal_and_quotes() {
        let text = "x,y,not\n1.5,2,\"a \"\"b\"\"\"\n-3e-2,,\"çok\nsatır\"\n";
        let r = import_delimited(text.as_bytes(), &opts(), "ws1", "V").unwrap();
        assert_eq!(r.decimal, Some(DecimalMark::Dot));
        assert_eq!(numeric(&r.worksheet, 0), &vec![Some(1.5), Some(-0.03)]);
        assert_eq!(numeric(&r.worksheet, 1), &vec![Some(2.0), None]);
        assert_eq!(
            r.worksheet.columns[2].data,
            ColumnData::Text(vec![Some("a \"b\"".into()), Some("çok\nsatır".into())])
        );
    }

    #[test]
    fn utf16_tab_text_without_header() {
        // Excel "Unicode metin" çıktısı: UTF-16LE, BOM, sekme ayırıcı.
        let text = "1,5\t2\n3,25\t4\n";
        let mut bytes = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let r = import_delimited(&bytes, &opts(), "ws1", "V").unwrap();
        assert_eq!(r.encoding.as_deref(), Some("UTF-16"));
        assert_eq!(r.delimiter, Some('\t'));
        assert!(!r.header);
        let names: Vec<&str> = r
            .worksheet
            .columns
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["C1", "C2"]);
        assert_eq!(numeric(&r.worksheet, 0), &vec![Some(1.5), Some(3.25)]);
    }

    #[test]
    fn number_parsing_rules() {
        use DecimalMark::*;
        assert_eq!(parse_number("1.234.567,89", Comma), Some(1_234_567.89));
        assert_eq!(parse_number("1,234,567.89", Dot), Some(1_234_567.89));
        assert_eq!(parse_number("12.34,5", Comma), None); // bozuk gruplama
        assert_eq!(parse_number("1,5E-3", Comma), Some(0.0015));
        assert_eq!(parse_number("+7", Dot), Some(7.0));
        assert_eq!(parse_number("inf", Dot), None);
        assert_eq!(parse_number("NaN", Dot), None);
        assert_eq!(parse_number("1.2.3", Dot), None);
        assert_eq!(parse_number("-", Dot), None);
    }

    #[test]
    fn duplicate_and_blank_headers_and_ragged_rows() {
        let cells = vec![
            vec![Cell::Empty; 3],
            vec![Cell::Text("A".into()), Cell::Text("A".into()), Cell::Empty],
            vec![Cell::Number(1.0), Cell::Number(2.0), Cell::Number(3.0)],
            vec![Cell::Number(4.0), Cell::Text("NA".into())],
        ];
        let r = import_cells(cells, HeaderRow::Auto, "ws1", "S").unwrap();
        let names: Vec<&str> = r
            .worksheet
            .columns
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["A", "A (2)", "C3"]);
        assert_eq!(numeric(&r.worksheet, 1), &vec![Some(2.0), None]);
        assert_eq!(numeric(&r.worksheet, 2), &vec![Some(3.0), None]);
        assert!(import_cells(vec![vec![Cell::Empty]], HeaderRow::Auto, "w", "s").is_err());
    }

    #[test]
    fn excel_serial_dates() {
        // Excel'de =DATE(2024;2;29) → 45351; 0,75 → 18:00. 25569 → 1970-01-01.
        assert_eq!(excel_serial_text(45351.0), "2024-02-29");
        assert_eq!(excel_serial_text(45351.75), "2024-02-29 18:00:00");
        assert_eq!(excel_serial_text(25569.0), "1970-01-01");
    }
}
