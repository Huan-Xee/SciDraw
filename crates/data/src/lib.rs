//! Local, bounded spreadsheet readers. Never evaluate formulas, macros, links
//! or embedded content. Keep source cells as strings until the user chooses
//! which columns are numeric. Missing observations must never become zero.
use calamine::{Data, Reader, Xls, XlsOptions, Xlsx};
use serde_json::{json, Value};
use std::io::Cursor;
type Result<T> = std::result::Result<T, String>;
type Rows = Vec<Vec<String>>;
const BIG: &str = "表格过大。请选取最多 5001 行、64 列、30000 个单元格的区域，或粘贴所需部分。";
const BAD: &str = "无法解析 Excel 工作簿。请检查文件格式、密码或损坏情况。";
const INPUT: usize = 16 << 20;
fn check(rows: usize, cols: usize) -> Result<()> {
    if rows > 5001 || cols > 64 || rows * cols > 30000 {
        Err(BIG.into())
    } else {
        Ok(())
    }
}
fn cells(rows: Rows) -> Result<Rows> {
    let mut total = 0;
    let mut result = Vec::new();
    for (i, mut row) in rows.into_iter().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            if cell.len() > 1024 || cell.contains('\0') || cell.encode_utf16().count() > 240 {
                return Err(format!(
                    "第 {} 行、第 {} 列的内容无效或超过 240 字符。",
                    i + 1,
                    j + 1
                ));
            }
            *cell = cell.trim().replace(['\r', '\n', '\t'], " ");
            total += cell.len();
            if total > 768 * 1024 {
                return Err(BIG.into());
            }
        }
        result.push(row);
    }
    // Trim only leading/trailing completely empty lines. A missing data row
    // inside the range remains a gap in the corresponding line series.
    while result
        .last()
        .is_some_and(|r| r.iter().all(String::is_empty))
    {
        result.pop();
    }
    let first = result
        .iter()
        .position(|r| r.iter().any(|s| !s.is_empty()))
        .unwrap_or_default();
    result.drain(..first);
    Ok(result)
}
fn cell(value: Data) -> String {
    match value {
        Data::DateTime(dt) if dt.is_datetime() => {
            let (yr, mo, d, h, m, s, ms) = dt.to_ymd_hms_milli();
            let date = format!("{yr:04}-{mo:02}-{d:02}");
            if (h, m, s, ms) == (0, 0, 0, 0) {
                date
            } else if ms == 0 {
                format!("{date} {h:02}:{m:02}:{s:02}")
            } else {
                format!("{date} {h:02}:{m:02}:{s:02}.{ms:03}")
            }
        }
        Data::Error(calamine::CellErrorType::NA) => "#N/A".into(),
        Data::Error(err) => err.to_string(),
        _ => value.to_string(),
    }
}
fn text(bytes: &[u8]) -> Result<String> {
    let raw = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(raw) {
        return Ok(s.to_owned());
    }
    let (enc, start) = encoding_rs::Encoding::for_bom(raw).unwrap_or((encoding_rs::GB18030, 0));
    let (s, errors) = enc.decode_without_bom_handling(&raw[start..]);
    if errors {
        return Err("无法读取表格编码，请另存为 UTF-8 CSV。".into());
    }
    Ok(s.into_owned())
}
fn delimiter(s: &str) -> u8 {
    let mut quote = false;
    let mut hits = [0; 3];
    for b in s.bytes() {
        if b == b'"' {
            quote = !quote;
        } else if !quote {
            match b {
                b'\r' | b'\n' if hits.iter().any(|&v| v > 0) => break,
                b'\t' => hits[0] += 1,
                b';' => hits[1] += 1,
                b',' => hits[2] += 1,
                _ => {}
            }
        }
    }
    if hits[0] > 0 {
        b'\t'
    } else if hits[1] > hits[2] {
        b';'
    } else {
        b','
    }
}
pub fn parse(input: &str) -> Result<Rows> {
    if input.len() > 2 << 20 {
        return Err(BIG.into());
    }
    let s = input.trim_start_matches('\u{feff}');
    let separator = delimiter(s);
    if s.as_bytes().iter().filter(|&&c| c == b'"').count() % 2 != 0 {
        return Err("表格存在未闭合的双引号。".into());
    }
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .delimiter(separator)
        .from_reader(s.as_bytes());
    let mut data = Vec::new();
    for (i, row) in reader.records().enumerate() {
        let row =
            row.map_err(|_| format!("第 {} 行列数不一致或格式有误，请检查分隔符与引号。", i + 1))?;
        check(i + 1, row.len())?;
        data.push(row.iter().map(str::to_owned).collect())
    }
    cells(data)
}
fn workbook(bytes: &[u8], sheet: usize) -> Result<(Vec<String>, Rows, usize)> {
    let archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| BAD)?;
    if archive.len() > 4096 || archive.decompressed_size().is_none_or(|n| n > 96 << 20) {
        return Err(BIG.into());
    }
    drop(archive);
    let mut book = Xlsx::new(Cursor::new(bytes)).map_err(|_| BAD)?;
    let names = book.sheet_names();
    let name = names.get(sheet).ok_or("请选择存在的工作表。")?;
    let mut reader = book.worksheet_cells_reader(name).map_err(|_| BAD)?;
    let mut formula_count = 0;
    let mut rows = vec![];
    let mut bounds = [u32::MAX, u32::MAX, 0, 0];
    while let Some(entry) = reader.next_cell_with_formula().map_err(|_| BAD)? {
        let (r, c) = entry.pos;
        let v = cell(entry.value.into());
        if entry.formula.is_some() {
            formula_count += 1;
            if v.is_empty() {
                return Err(format!(
                    "第 {} 行第 {} 列的公式没有缓存值，请在 Excel 中计算并保存后重试。",
                    r + 1,
                    c + 1
                ));
            }
        }
        if v.is_empty() {
            continue;
        }
        if rows.len() >= 30000 || v.len() > 1024 {
            return Err(BIG.into());
        }
        bounds = [
            bounds[0].min(r),
            bounds[1].min(c),
            bounds[2].max(r),
            bounds[3].max(c),
        ];
        rows.push((r, c, v));
    }
    if rows.is_empty() {
        return Ok((names, vec![], 0));
    }
    let [r, c, last, end] = bounds;
    let (h, w) = ((last - r) as usize + 1, (end - c) as usize + 1);
    check(h, w)?;
    let mut data = vec![vec![String::new(); w]; h];
    for (row, col, v) in rows {
        data[(row - r) as usize][(col - c) as usize] = v;
    }
    Ok((names, cells(data)?, formula_count))
}
fn binary(bytes: &[u8], sheet: usize) -> Result<(Vec<String>, Rows, usize)> {
    let mut options = XlsOptions::default();
    options.max_cells = 300_000;
    let mut book = Xls::new_with_options(Cursor::new(bytes), options).map_err(|_| BAD)?;
    let names = book.sheet_names();
    let name = names.get(sheet).ok_or("请选择存在的工作表。")?;
    let range = book.worksheet_range(name).map_err(|_| BAD)?;
    check(range.height(), range.width())?;
    let data = range
        .rows()
        .map(|r| r.iter().cloned().map(cell).collect())
        .collect();
    let formulas = book
        .worksheet_formula(name)
        .map(|r| r.used_cells().count())
        .unwrap_or_default();
    Ok((names, cells(data)?, formulas))
}

pub fn read(bytes: &[u8], format: &str, sheet: usize) -> Result<Value> {
    if bytes.is_empty() || bytes.len() > INPUT {
        return Err("请选择不超过 16 MiB 的非空表格。".into());
    }
    let (names, data, formulas) = match format {
        "csv" | "tsv" | "txt" => (vec![], parse(&text(bytes)?)?, 0),
        "xlsx" | "xlsm" => workbook(bytes, sheet)?,
        "xls" => binary(bytes, sheet)?,
        _ => return Err("支持 CSV、TSV、XLSX、XLSM 和 XLS 文件。".into()),
    };
    if names.len() > 256 {
        return Err("工作表超过 256 个，请拆分文件。".into());
    }
    if data.is_empty() && names.is_empty() {
        return Err("未找到表格内容。".into());
    }
    Ok(json!({"names":names,"sheet":sheet,"data":data,"formulas":formulas}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excel_matches_csv_and_preserves_sparse_values_and_sheets() {
        let bytes = include_bytes!("../../../resources/examples/measurements.xlsx");
        let csv = include_bytes!("../../../resources/examples/measurements.csv");
        let a = read(bytes, "xlsx", 0).unwrap();
        let b = read(csv, "csv", 0).unwrap();
        assert_eq!(a["data"][0], b["data"][0]);
        for i in 1..10 {
            for j in 0..4 {
                let value = |v: &Value| v["data"][i][j].as_str().unwrap().parse::<f64>().unwrap();
                assert_eq!(value(&a), value(&b));
            }
        }
        assert_eq!(a["names"], json!(["时间序列", "分组测量"]));
        let b = read(bytes, "xlsx", 1).unwrap();
        assert_eq!(b["data"][5], json!(["R5", "14", "", "21"]));
        assert!(read(bytes, "xlsx", 2).is_err());
    }
    #[test]
    fn single_column_tsv_editor_preserves_delimiters_and_a_missing_observation() {
        let text = "\"Mean, A; mean\"\n2\n\"\"\n4";
        assert_eq!(
            parse(text).unwrap(),
            vec![vec!["Mean, A; mean"], vec!["2"], vec![""], vec!["4"]]
        );
    }
    #[test]
    fn excel_na_is_missing_but_numeric_errors_remain_visible() {
        assert_eq!(cell(Data::Error(calamine::CellErrorType::NA)), "#N/A");
        assert_eq!(cell(Data::Error(calamine::CellErrorType::Div0)), "#DIV/0!");
        assert_eq!(
            read(b"Y\n3.5\nNA\n4.25", "csv", 0).unwrap()["data"],
            json!([["Y"], ["3.5"], ["NA"], ["4.25"]])
        );
    }
    #[test]
    fn reads_delimiters_quotes_encodings_dates_and_missing_observations() {
        let a = read(
            "\u{feff}时间,\"A,组\",B\r\n0,2,3\r\n1,,4\r\n2,4,5".as_bytes(),
            "csv",
            0,
        )
        .unwrap();
        assert_eq!(a["data"][0][1], "A,组");
        assert_eq!(a["data"][2][1], "");
        let b = "时间\t原始值\t对照\n0\t1\t2\n1\t2\t3";
        for enc in [encoding_rs::GBK, encoding_rs::UTF_8] {
            assert_eq!(
                read(&enc.encode(b).0, "tsv", 0).unwrap()["data"][1],
                json!(["0", "1", "2"])
            );
        }
        let w: Vec<u8> = format!("\u{feff}{b}")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(
            read(&w, "csv", 0).unwrap()["data"][0],
            json!(["时间", "原始值", "对照"])
        );
        assert_eq!(parse("a;b\n0;\"b\"\"c\"").unwrap()[1][1], "b\"c");
        assert_eq!(
            cell(Data::DateTime(calamine::ExcelDateTime::new(
                45292.,
                calamine::ExcelDateTimeType::DateTime,
                false
            ))),
            "2024-01-01"
        );
        for s in ["a,b\n1", "a,b\n\"1,2", "a\0b,c"] {
            assert!(parse(s).is_err())
        }
        assert!(parse(&"1,2\n".repeat(5002)).is_err());
        assert!(parse(&"x,".repeat(70)).is_err());
        for format in ["xls", "xlsx", "png"] {
            assert!(read(b"not a workbook", format, 0).is_err());
        }
    }
}
