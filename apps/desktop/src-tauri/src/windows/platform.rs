//! Windows shell services. No filesystem commands or arbitrary paths are
//! exposed to JavaScript. Native dialogs run on the window's UI thread.
use crate::{legacy, storage, Res};
use serde_json::{json, Value};
use std::{
    cell::Cell,
    mem::size_of,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND},
    Globalization::GetUserDefaultLocaleName,
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
    },
    UI::Controls::{
        Dialogs::*, TaskDialogIndirect, TASKDIALOGCONFIG, TASKDIALOG_BUTTON,
        TDF_POSITION_RELATIVE_TO_WINDOW,
    },
};
thread_local! { static OWNER: Cell<HWND>=const{Cell::new(null_mut())}; }
pub fn set_owner(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    OWNER.set(window.hwnd()?.0);
    Ok(())
}
pub fn root() -> Res<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("无法定位本机应用数据目录")?;
    Ok(base.join("SciDraw"))
}
pub fn locale() -> String {
    let mut tag = [0u16; 85];
    // SAFETY: writable buffer with the declared character count.
    let len = unsafe { GetUserDefaultLocaleName(tag.as_mut_ptr(), tag.len() as i32) };
    if len > 1 {
        String::from_utf16_lossy(&tag[..len as usize - 1])
    } else {
        "en".into()
    }
}
pub fn editor_closed(_: &str) -> bool {
    // Old AppKit recovery domains do not exist on Windows.
    false
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn output_folder(request: &Value) -> Res<Value> {
    use windows::{
        core::{HRESULT, HSTRING},
        Win32::{
            Foundation::{ERROR_CANCELLED, HWND},
            System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
            UI::Shell::{
                FileOpenDialog, IFileOpenDialog, FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM,
                FOS_NOCHANGEDIR, FOS_NODEREFERENCELINKS, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
                SIGDN_FILESYSPATH,
            },
        },
    };
    let select = || -> windows::core::Result<Value> {
        // SAFETY: call the standard file dialog in Tauri's UI apartment.
        // The result string is copied and freed while the Shell item is live.
        unsafe {
            let panel: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            panel.SetOptions(
                panel.GetOptions()?
                    | FOS_PICKFOLDERS
                    | FOS_FORCEFILESYSTEM
                    | FOS_PATHMUSTEXIST
                    | FOS_NOCHANGEDIR
                    | FOS_DONTADDTORECENT
                    | FOS_NODEREFERENCELINKS,
            )?;
            panel.SetTitle(&HSTRING::from(
                request["message"].as_str().unwrap_or("SciDraw"),
            ))?;
            panel.SetOkButtonLabel(&HSTRING::from(request["prompt"].as_str().unwrap_or("OK")))?;
            if let Err(e) = panel.Show(Some(HWND(OWNER.get()))) {
                return if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    Ok(Value::Null)
                } else {
                    Err(e)
                };
            }
            let selected = panel.GetResult()?;
            let name = selected.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = name.to_string();
            CoTaskMemFree(Some(name.0.cast()));
            Ok(json!(path.map_err(|_| windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG
            ))?))
        }
    };
    select().map_err(|_| "请选择有效的本机输出文件夹。".to_owned())
}

fn preferences(dir: &Path, patch: Option<Value>) -> Res<Value> {
    storage::directory(dir)?;
    let file = dir.join("Preferences.json");
    let (mut prefs, digest) = if file.try_exists().map_err(|e| e.to_string())? {
        let bytes = storage::read(&file)?;
        let obj = serde_json::from_slice::<Value>(&bytes)
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}));
        (obj, Some(storage::digest(&bytes)))
    } else {
        (json!({}), None)
    };
    if let Some(update) = patch {
        for key in [
            "editor", "language", "smart", "grid", "shapes", "compact", "updates",
        ] {
            if let Some(value) = update.get(key) {
                prefs[key] = value.clone();
            }
        }
        let bytes = serde_json::to_vec(&prefs).map_err(|e| e.to_string())?;
        storage::save(&file, &bytes, digest.as_deref())?;
    }
    Ok(prefs)
}

fn file_panel(request: &Value, open: bool) -> Res<Value> {
    let ext = request["ext"].as_str().ok_or("请选择文件类型")?;
    let patterns = match ext {
        "table" => "*.csv;*.tsv;*.txt;*.xlsx;*.xls;*.xlsm".to_owned(),
        "photo" => "*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.webp".to_owned(),
        "figure" => "*.pdf;*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.webp".to_owned(),
        _ if !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_alphanumeric()) => {
            let mut pattern = format!("*.{ext}");
            if let Some(old) = legacy::extension(ext).filter(|_| open) {
                pattern.push_str(&format!(";*.{old}"));
            }
            pattern
        }
        _ => return Err("文件类型无效。".into()),
    };
    let filter = wide(&format!("SciDraw ({patterns})\0{patterns}\0"));
    let suffix = wide(ext);
    let mut buffer = vec![0u16; 32768];
    if !open {
        let name = request["name"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Figure.{ext}"));
        let name = name.replace(|c: char| c.is_control() || "<>:\"/\\|?*".contains(c), "-");
        let name = wide(&name);
        if name.len() <= 256 {
            buffer[..name.len()].copy_from_slice(&name);
        }
    }
    let mut config = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: OWNER.get(),
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        nFilterIndex: 1,
        lpstrDefExt: if open {
            std::ptr::null()
        } else {
            suffix.as_ptr()
        },
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_NODEREFERENCELINKS
            | if open {
                OFN_FILEMUSTEXIST
            } else {
                OFN_OVERWRITEPROMPT
            },
        ..Default::default()
    };
    #[cfg(test)]
    let _seed = tests::seed_dialog(request, &mut config, &buffer);
    // SAFETY: synchronous modal calls. All UTF-16 buffers remain alive and
    // the output is limited to the supplied writable buffer.
    let success = unsafe {
        if open {
            GetOpenFileNameW(&mut config)
        } else {
            GetSaveFileNameW(&mut config)
        }
    };
    if success == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(Value::Null)
        } else {
            Err(format!("无法打开文件对话框 ({error})"))
        };
    }
    let end = buffer.iter().position(|&c| c == 0).ok_or("文件路径过长")?;
    let name = String::from_utf16(&buffer[..end]).map_err(|_| "请选择有效的文件路径")?;
    if !open
        && !Path::new(&name)
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(ext))
    {
        return Err(format!("请使用 .{ext} 扩展名。"));
    }
    Ok(json!(name))
}

fn alert(request: &Value) -> Res<Value> {
    let title = wide(request["title"].as_str().unwrap_or("SciDraw"));
    let detail = wide(request["detail"].as_str().unwrap_or(""));
    let labels: Vec<_> = request["buttons"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("提示框缺少按钮")?
        .iter()
        .map(|v| wide(v.as_str().unwrap_or("OK")))
        .collect();
    let buttons: Vec<_> = labels
        .iter()
        .enumerate()
        .map(|(i, text)| TASKDIALOG_BUTTON {
            nButtonID: 100 + i as i32,
            pszButtonText: text.as_ptr(),
        })
        .collect();
    let name = wide("SciDraw");
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: OWNER.get(),
        dwFlags: TDF_POSITION_RELATIVE_TO_WINDOW,
        pszWindowTitle: name.as_ptr(),
        pszMainInstruction: title.as_ptr(),
        pszContent: detail.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: 100,
        ..Default::default()
    };
    let mut id = 0;
    // SAFETY: each string and the button array are live for the modal call.
    let status = unsafe { TaskDialogIndirect(&config, &mut id, null_mut(), null_mut()) };
    if status < 0 || !(100..100 + buttons.len() as i32).contains(&id) {
        return Err("未确认本次操作。".into());
    }
    Ok(json!(id - 100))
}
fn clipboard(text: &str) -> Res<Value> {
    let data = wide(text);
    let fail = "复制失败，请手动复制。";
    const UNICODE_TEXT: u32 = 13;
    // SAFETY: allocate a movable block and transfer ownership only if
    // SetClipboardData succeeds. Never touch the clipboard in QA mode.
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, data.len() * size_of::<u16>());
        if handle.is_null() {
            return Err(fail.into());
        }
        let dest = GlobalLock(handle).cast::<u16>();
        if dest.is_null() {
            GlobalFree(handle);
            return Err(fail.into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), dest, data.len());
        GlobalUnlock(handle);
        if OWNER.get().is_null() || OpenClipboard(OWNER.get()) == 0 {
            GlobalFree(handle);
            return Err(fail.into());
        }
        let success = EmptyClipboard() != 0 && !SetClipboardData(UNICODE_TEXT, handle).is_null();
        CloseClipboard();
        if !success {
            GlobalFree(handle);
            return Err(fail.into());
        }
    }
    Ok(Value::Bool(true))
}
pub fn invoke(op: &str, request: Value) -> Res<Value> {
    match op {
        "prefs" => preferences(&root()?, None),
        "remember" => preferences(&root()?, Some(request)),
        "alert" => alert(&request),
        "choose" | "destination" => file_panel(&request, op == "choose"),
        "outputFolder" => output_folder(&request),
        "clipboard" if request["testing"] == true => Ok(Value::Bool(true)),
        "clipboard" => clipboard(request["text"].as_str().ok_or("复制内容无效")?),
        _ => Err("此 Windows 版本尚不支持该系统操作。".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetDlgItem, GetParent, GetWindowThreadProcessId, KillTimer, PostMessageW, SendMessageW,
        SetTimer, BM_CLICK, IDCANCEL, IDOK, WM_CLOSE, WM_INITDIALOG, WM_TIMER,
    };

    thread_local! {
        static INPUT: Cell<Option<Vec<u16>>> = const {Cell::new(None)};
        static ACTED: Cell<bool> = const {Cell::new(false)};
    }

    // Only the test executable installs this common-dialog callback. It is
    // scoped to its own file dialog and never synthesizes global key events.
    unsafe extern "system" fn respond<const BUTTON: i32>(
        child: HWND,
        message: u32,
        id: usize,
        _: isize,
    ) -> usize {
        const READY: usize = 0x5371;
        const EXPIRED: usize = 0x5372;
        if message == WM_INITDIALOG {
            // SAFETY: both timers are tied to the hook's own child window.
            unsafe {
                SetTimer(child, READY, 400, None);
                SetTimer(child, EXPIRED, 5000, None);
            }
        } else if message == WM_TIMER && matches!(id, READY | EXPIRED) {
            // SAFETY: the hook gets a child of the common dialog. Check that
            // the parent belongs to this test process before posting a command.
            unsafe {
                KillTimer(child, id);
                let window = GetParent(child);
                let mut pid = 0;
                if !window.is_null()
                    && GetWindowThreadProcessId(window, &mut pid) != 0
                    && pid == std::process::id()
                {
                    if id == EXPIRED {
                        eprintln!("Native file panel timed out");
                        ACTED.set(false);
                        PostMessageW(window, WM_CLOSE, 0, 0);
                    } else {
                        // Explorer can restore its last directory in preference
                        // to lpstrInitialDir. Type the absolute synthetic path
                        // and verify the text before confirming the dialog.
                        if let Some(path) = INPUT.take() {
                            const EDT1: usize = 0x480;
                            SendMessageW(window, CDM_SETCONTROLTEXT, EDT1, path.as_ptr() as isize);
                            let mut spec = vec![0u16; 32768];
                            let n = SendMessageW(
                                window,
                                CDM_GETSPEC,
                                spec.len(),
                                spec.as_mut_ptr() as isize,
                            );
                            if n <= 0 || !spec.starts_with(&path) {
                                eprintln!(
                                    "Native panel did not echo the test path ({n} / {})",
                                    path.len()
                                );
                                PostMessageW(window, WM_CLOSE, 0, 0);
                                return 0;
                            }
                        }
                        let button = GetDlgItem(window, BUTTON);
                        if !button.is_null() {
                            ACTED.set(PostMessageW(button, BM_CLICK, 0, 0) != 0);
                        }
                    }
                }
            }
        }
        0
    }

    pub(super) fn seed_dialog(
        request: &Value,
        config: &mut OPENFILENAMEW,
        buffer: &[u16],
    ) -> Option<Vec<u16>> {
        let directory = request["testDir"].as_str()?;
        let dir = wide(directory);
        ACTED.set(false);
        config.lpstrInitialDir = dir.as_ptr();
        config.Flags |= OFN_ENABLEHOOK | OFN_DONTADDTORECENT;
        config.lpfnHook = if request["cancel"] == true {
            INPUT.set(None);
            Some(respond::<IDCANCEL>)
        } else {
            let end = buffer.iter().position(|&c| c == 0)?;
            let name = String::from_utf16_lossy(&buffer[..end]);
            let path = Path::new(directory).join(request["testFile"].as_str().unwrap_or(&name));
            INPUT.set(Some(wide(&path.to_string_lossy())));
            Some(respond::<IDOK>)
        };
        Some(dir)
    }

    #[test]
    #[ignore = "opens native Windows dialogs, run explicitly on an interactive desktop"]
    fn native_file_panels() -> Res<()> {
        let root = std::env::temp_dir().join(format!("SciDraw 文件 {}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).map_err(|e| e.to_string())?;
        let name = "图稿 α 01.scidraw";
        let original = root.join(name);
        let bytes = include_bytes!("../../../../../resources/examples/minimal.scidraw");
        storage::save(&original, bytes, None)?;
        assert_eq!(storage::read(&original)?, bytes);
        let here = std::env::current_dir().unwrap();
        let opened = file_panel(
            &json!({"testDir":root, "ext":"scidraw", "testFile":name}),
            true,
        )?;
        assert_eq!(opened, json!(original));
        assert!(ACTED.get());
        let export = file_panel(
            &json!({"testDir":root, "ext":"pdf", "name":"结果 β 02"}),
            false,
        )?;
        assert_eq!(export, json!(root.join("结果 β 02.pdf")));
        assert!(ACTED.get());
        assert!(!root.join("结果 β 02.pdf").exists());
        for open in [true, false] {
            assert_eq!(
                file_panel(
                    &json!({"testDir":root, "ext":"scidraw", "cancel":true}),
                    open
                )?,
                Value::Null
            );
            assert!(ACTED.get());
        }
        assert_eq!(std::env::current_dir().unwrap(), here);
        assert_eq!(storage::read(&original)?, bytes);
        std::fs::remove_file(original).unwrap();
        std::fs::remove_dir(root).unwrap();
        Ok(())
    }

    #[test]
    fn local_preferences_merge_fields_without_copying_grants() -> Res<()> {
        let root = std::env::temp_dir().join(format!("scidraw-prefs-{}", uuid::Uuid::new_v4()));
        preferences(
            &root,
            Some(json!({"language":"ja","permissions":{"save":true}})),
        )?;
        let reminders = json!({"skip":"1.9.0","today":"2026-12-21"});
        preferences(&root, Some(json!({"updates":reminders})))?;
        preferences(&root, Some(json!({"grid":{"step":2.5},"compact":true})))?;
        assert_eq!(
            preferences(&root, None)?,
            json!({"language":"ja","grid":{"step":2.5},"compact":true,"updates":reminders})
        );
        std::fs::remove_file(root.join("Preferences.json")).unwrap();
        std::fs::remove_dir(root).unwrap();
        Ok(())
    }
}
