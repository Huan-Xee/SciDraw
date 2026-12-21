//! The Windows PDF filter consumes only a user-selected memory stream. Do not
//! ask the shell to select arbitrary installed handlers by extension or path.
use crate::Res;
use serde_json::{json, Value};
use windows::{
    core::{Interface, GUID, HRESULT, PWSTR},
    Win32::{
        Storage::IndexServer::*,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistStream,
            StructuredStorage::PRSPEC_PROPID, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
        },
        UI::Shell::SHCreateMemStream,
    },
};

// Windows.Data.Pdf's built-in PDF filter and System.Search.Contents (PID 19).
const PDF_FILTER: GUID = GUID::from_u128(0x6c337b26_3e38_4f98_813b_fba18bab64f5);
const STORAGE: GUID = GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac);
const LIMIT: usize = 16_000;
const MAX_PAGES: usize = 40;
const INVALID: &str = "无法读取 PDF。";
const EMPTY: &str = "未读取到文字层。扫描版请先识别文字，或粘贴方法部分。";

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: paired on this worker with the successful CoInitializeEx.
        unsafe { CoUninitialize() }
    }
}

fn check(code: HRESULT) -> Res<()> {
    match code {
        FILTER_E_PASSWORD | FILTER_E_ACCESS => Err("请先解锁 PDF，或粘贴方法部分。".into()),
        _ => code.ok().map_err(|_| INVALID.into()),
    }
}

pub fn extract(bytes: &[u8]) -> Res<Value> {
    if bytes.len() > 32 << 20 || !bytes.starts_with(b"%PDF-") {
        return Err("请选择不超过 32 MiB 的 PDF 文件。".into());
    }
    // SAFETY: the media worker runs synchronously to completion. All COM
    // references below drop before the apartment and stay on this thread.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .map_err(|_| INVALID)?;
    let _apt = Apartment;
    let pages = scidraw_rendering::raster::pdf_page_count(bytes)?;
    if pages == 0 {
        return Err(INVALID.into());
    }
    // SAFETY: both the bounded backing bytes and stream remain live throughout
    // filtering. The OS filter is explicitly selected and receives no filename.
    let stream = unsafe { SHCreateMemStream(Some(bytes)) }.ok_or(INVALID)?;
    let filter: IFilter =
        unsafe { CoCreateInstance(&PDF_FILTER, None, CLSCTX_INPROC_SERVER) }.map_err(|_| EMPTY)?;
    let load: IPersistStream = filter.cast().map_err(|_| EMPTY)?;
    unsafe { load.Load(&stream) }.map_err(|_| INVALID)?;
    let mut flags = 0;
    let mode = IFILTER_INIT_CANON_SPACES.0
        | IFILTER_INIT_CANON_PARAGRAPHS.0
        | IFILTER_INIT_DISABLE_EMBEDDED.0;
    // SAFETY: flags and each STAT_CHUNK are initialized, writable stack values.
    check(HRESULT(unsafe {
        filter.Init(mode as u32, &[], &mut flags)
    }))?;
    let mut output = Vec::with_capacity(LIMIT);
    let mut chunks = 0;
    // Bound non-text metadata too. On this filter there is one contents
    // chunk per page, including blank pages. Never extract property strings.
    for _ in 0..256 {
        let mut chunk = STAT_CHUNK::default();
        let status = HRESULT(unsafe { filter.GetChunk(&mut chunk) });
        if status == FILTER_E_END_OF_CHUNKS {
            break;
        }
        check(status)?;
        let property = chunk.attribute;
        if chunk.flags.0 & CHUNK_TEXT.0 == 0 || property.guidPropSet != STORAGE
            || property.psProperty.ulKind != PRSPEC_PROPID
            // SAFETY: PRSPEC_PROPID selects the integer member of the union.
            || unsafe { property.psProperty.Anonymous.propid } != 19
        {
            continue;
        }
        chunks += 1;
        append_chunk(&filter, &mut output)?;
        if output.len() == LIMIT || chunks == MAX_PAGES {
            break;
        }
    }
    // A partial result must never be presented as an entire paper. If a
    // different OS filter version doesn't expose the expected page chunks,
    // ask for a manual selection instead of guessing page boundaries.
    if output.len() < LIMIT && chunks != pages.min(MAX_PAGES) {
        return Err(EMPTY.into());
    }
    let truncated = pages > MAX_PAGES || output.len() == LIMIT;
    if truncated && matches!(output.last(), Some(0xd800..=0xdbff)) {
        output.pop();
    }
    let text = String::from_utf16(&output).map_err(|_| INVALID)?;
    if text.trim().is_empty() {
        return Err(EMPTY.into());
    }
    Ok(json!({"text":text, "pages":pages, "truncated":truncated}))
}

fn append_chunk(filter: &IFilter, output: &mut Vec<u16>) -> Res<()> {
    let mut buffer = [0u16; 2048];
    while output.len() < LIMIT {
        let mut count = buffer.len() as u32;
        // SAFETY: count is the capacity in UTF-16 units. Trust the returned
        // count only for successful calls, after checking it against the array.
        let status = HRESULT(unsafe { filter.GetText(&mut count, PWSTR(buffer.as_mut_ptr())) });
        if matches!(status, FILTER_E_NO_MORE_TEXT | FILTER_E_NO_TEXT) {
            break;
        }
        check(status)?;
        let data = buffer.get(..count as usize).ok_or(INVALID)?;
        if data.is_empty() {
            break;
        }
        output.extend_from_slice(&data[..data.len().min(LIMIT - output.len())]);
        if status == FILTER_S_LAST_TEXT {
            break;
        }
    }
    if output.len() < LIMIT {
        output.push(u16::from(b'\n'));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};

    // Synthetic in-memory pages. The second page is deliberately blank.
    fn sample(pages: i32, lines: usize) -> Vec<u8> {
        let mut pdf = Pdf::new();
        let root = Ref::new(2);
        let font = Ref::new(3);
        let name = Name(b"F");
        let page = |n: i32| Ref::new(4 + 2 * n);
        pdf.catalog(Ref::new(1)).pages(root);
        pdf.pages(root).kids((1..=pages).map(page)).count(pages);
        pdf.type1_font(font).base_font(Name(b"Helvetica"));
        for i in 1..=pages {
            let stream = Ref::new(5 + 2 * i);
            let mut p = pdf.page(page(i));
            p.parent(root)
                .media_box(Rect::new(0., 0., 600., 840.))
                .contents(stream);
            p.resources().fonts().pair(name, font);
            p.finish();
            let mut body = Content::new();
            if i != 2 {
                for line in 0..lines {
                    body.begin_text();
                    body.set_font(name, 9.);
                    body.next_line(30., 800. - 11. * line as f32);
                    body.show(Str(format!(
                        "Sample page {i} line {line} - scientific illustration"
                    )
                    .as_bytes()));
                    body.end_text();
                }
            }
            pdf.stream(stream, &body.finish());
        }
        pdf.finish()
    }

    #[test]
    fn paper_blank_pages_count_toward_the_page_limit() {
        let value = extract(&sample(43, 1)).unwrap();
        let text = value["text"].as_str().unwrap();
        assert_eq!(value["pages"], 43);
        assert_eq!(value["truncated"], true);
        assert!(text.contains("page 1 line") && text.contains("page 40 line"));
        assert!(!text.contains("page 2 line") && !text.contains("page 41 line"));
    }

    #[test]
    fn paper_preserves_the_gap_and_final_page_without_truncation() {
        let value = extract(&sample(4, 1)).unwrap();
        let lines: Vec<_> = value["text"].as_str().unwrap().lines().collect();
        assert_eq!(value["pages"], 4);
        assert_eq!(value["truncated"], false);
        assert_eq!(lines.len(), 4);
        assert!(lines[1].trim().is_empty());
        assert!(lines[3].contains("page 4 line 0"));
    }

    #[test]
    fn paper_reads_the_windows_vector_pdf_without_ocr() {
        let scene = json!({"width":156, "height":96, "parts":[
            {"kind":"text","x":10,"y":13,"size":4,"weight":600,
            "fill":"#253653","text":"采样区间 Study α"}
        ]});
        let pdf = scidraw_rendering::render(&scene, "pdf", 300).unwrap();
        let result = extract(&pdf).unwrap();
        let text = result["text"]
            .as_str()
            .unwrap()
            .split_whitespace()
            .collect::<String>();
        assert_eq!(text, "采样区间Studyα");
    }

    #[test]
    fn paper_long_text_stops_at_the_utf16_budget() {
        let value = extract(&sample(12, 60)).unwrap();
        assert_eq!(value["pages"], 12);
        assert_eq!(value["truncated"], true);
        assert_eq!(
            value["text"].as_str().unwrap().encode_utf16().count(),
            LIMIT
        );
    }

    #[test]
    fn paper_rejects_empty_layers_invalid_or_oversized_inputs() {
        assert_eq!(extract(&sample(1, 0)).unwrap_err(), EMPTY);
        assert!(extract(b"%PDF-1.7 broken").is_err());
        let mut bytes = vec![0; (32 << 20) + 1];
        bytes[..5].copy_from_slice(b"%PDF-");
        assert!(extract(&bytes).unwrap_err().contains("32 MiB"));
    }
}
