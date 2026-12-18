//! Çalışma sayfasını metin tablosu (CSV) olarak dışa aktarma.
//!
//! Motor yalnızca metni üretir; dosyaya yazmak masaüstü kabuğunun işidir.
//! Ondalık ayırıcı virgülse alan ayırıcı `;` olur (Türkçe Excel'in
//! beklediği biçim), noktaysa `,`. Alanlar RFC 4180'e göre tırnaklanır.

use crate::data::{ColumnData, Worksheet};
use crate::manipulate::{Decimal, format_number};

fn quote(field: &str, sep: char) -> String {
    if field.contains(sep) || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Başlık satırı (sütun adları) ve veri satırları; satır sonu CRLF.
/// Boş hücre boş alandır. Tarihler gün sayısı olarak yazılır.
pub fn to_delimited(ws: &Worksheet, decimal: Decimal) -> String {
    let sep = match decimal {
        Decimal::Comma => ';',
        Decimal::Dot => ',',
    };
    let mut out = String::new();
    let header: Vec<String> = ws.columns.iter().map(|c| quote(&c.name, sep)).collect();
    out.push_str(&header.join(&sep.to_string()));
    out.push_str("\r\n");
    for r in 0..ws.row_count() {
        let fields: Vec<String> = ws
            .columns
            .iter()
            .map(|c| match &c.data {
                ColumnData::Numeric(v) => v
                    .get(r)
                    .copied()
                    .flatten()
                    .map_or(String::new(), |x| format_number(x, decimal)),
                ColumnData::Date(v) => v
                    .get(r)
                    .copied()
                    .flatten()
                    .map_or(String::new(), |x| x.to_string()),
                ColumnData::Text(v) => v
                    .get(r)
                    .cloned()
                    .flatten()
                    .map_or(String::new(), |s| quote(&s, sep)),
            })
            .collect();
        out.push_str(&fields.join(&sep.to_string()));
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Column;
    use crate::import::split_delimited;

    fn ws() -> Worksheet {
        let mut ws = Worksheet::new("ws1", "S");
        ws.columns.push(Column::numeric(
            "x",
            "Çap; mm",
            vec![Some(1.5), None, Some(-2.0)],
        ));
        ws.columns.push(Column::text(
            "t",
            "Not",
            vec![Some("a \"b\"".into()), Some("x;y".into())],
        ));
        ws
    }

    #[test]
    fn turkish_excel_layout_and_roundtrip() {
        let s = to_delimited(&ws(), Decimal::Comma);
        assert_eq!(
            s,
            "\"Çap; mm\";Not\r\n1,5;\"a \"\"b\"\"\"\r\n;\"x;y\"\r\n-2;\r\n"
        );
        // İçe aktarmanın ayrıştırıcısı aynı tabloyu geri okur.
        let rows = split_delimited(&s, Some(';'));
        assert_eq!(rows[0], ["Çap; mm", "Not"]);
        assert_eq!(rows[1], ["1,5", "a \"b\""]);
        assert_eq!(rows[2], ["", "x;y"]);
    }

    #[test]
    fn dot_decimal_uses_comma_separator() {
        let s = to_delimited(&ws(), Decimal::Dot);
        assert!(s.starts_with("Çap; mm,Not\r\n1.5,"));
    }
}
