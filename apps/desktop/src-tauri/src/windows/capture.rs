//! Debug-only WebView2 capture. The production renderer never invokes this.
use crate::Res;
use std::path::PathBuf;
use tauri::WebviewWindow;
use webview2_com::{
    CapturePreviewCompletedHandler,
    Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
};
use windows::{
    core::HSTRING,
    Win32::{
        System::Com::{STGM_CREATE, STGM_SHARE_EXCLUSIVE, STGM_WRITE},
        UI::Shell::SHCreateStreamOnFileEx,
    },
};

pub(super) fn capture(win: WebviewWindow, path: PathBuf) -> Res<()> {
    let reply = win.clone();
    win.with_webview(move |wv| {
        // SAFETY: Tauri supplies its own controller on the UI thread. The
        // output path is chosen by qa.rs inside this run's fresh directory.
        let run = || -> windows::core::Result<()> {
            unsafe {
                let view = wv.controller().CoreWebView2()?;
                let stream = SHCreateStreamOnFileEx(
                    &HSTRING::from(path.as_os_str()),
                    (STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE).0,
                    0,
                    true,
                    None,
                )?;
                let done = CapturePreviewCompletedHandler::create(Box::new(move |status| {
                    if let Err(e) = status {
                        super::fail(&e.to_string());
                    }
                    let _ = reply.eval("window.__scidrawCaptured=true");
                    Ok(())
                }));
                view.CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                    &stream,
                    &done,
                )
            }
        };
        if let Err(e) = run() {
            super::fail(&e.to_string());
        }
    })
    .map_err(|e| e.to_string())
}
