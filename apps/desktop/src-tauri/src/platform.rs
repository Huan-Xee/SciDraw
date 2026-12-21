//! macOS preferences and native window controls. Drawing and layout live in
//! Rust crates and never pass through the system dialog dispatcher.
use crate::{legacy, storage, Res};
use objc2::{
    class, msg_send,
    rc::{autoreleasepool, Retained},
    runtime::AnyObject,
    AnyThread, MainThreadMarker,
};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSApplication, NSModalResponseOK, NSOpenPanel, NSPasteboard,
    NSPasteboardTypeString, NSRunningApplication, NSSavePanel,
};
use objc2_foundation::{
    NSArray, NSData, NSJSONReadingOptions, NSJSONSerialization, NSJSONWritingOptions,
    NSPropertyListFormat, NSPropertyListSerialization, NSString, NSUserDefaults, NSURL,
};
use scidraw_document::Services;
use serde_json::{json, Value};
use std::path::PathBuf;

const INVALID: &str = "平台服务输入无效。";
const EDITOR: &str = "local.scidraw.editor";
const APP: &str = "SciDraw";
const PREFERENCES: [(&str, &str); 6] = [
    ("editor", "EditorDefaults"),
    ("language", "InterfaceLanguage"),
    ("compact", "CompactWindow"),
    ("smart", "SmartAlignmentEnabled"),
    ("grid", "GridPreferences"),
    ("shapes", "ShapePreferences"),
];

fn defaults_for(identifier: &str) -> Res<Retained<NSUserDefaults>> {
    NSUserDefaults::initWithSuiteName(
        NSUserDefaults::alloc(),
        Some(&NSString::from_str(identifier)),
    )
    .ok_or(INVALID.into())
}

// Preserve the native plist types. In particular, smart alignment is a
// Boolean and may appear as a standalone JSON fragment.
fn preferences(defaults: &NSUserDefaults, prefix: &str, write: Option<&Value>) -> Res<Value> {
    let mut result = json!({});
    for (field, key) in PREFERENCES {
        let key = NSString::from_str(&format!("{prefix}.{key}"));
        if let Some(request) = write {
            let Some(value) = request.get(field) else {
                continue;
            };
            let data = NSData::with_bytes(&serde_json::to_vec(value).map_err(|e| e.to_string())?);
            let object = NSJSONSerialization::JSONObjectWithData_options_error(
                &data,
                NSJSONReadingOptions::FragmentsAllowed,
            )
            .map_err(|e| e.to_string())?;
            // SAFETY: Foundation created this immutable JSON object. Reject
            // unsupported plist objects such as null before handing it to defaults.
            unsafe {
                if !NSPropertyListSerialization::propertyList_isValidForFormat(
                    &object,
                    NSPropertyListFormat::BinaryFormat_v1_0,
                ) {
                    return Err(INVALID.into());
                }
                defaults.setObject_forKey(Some(&object), &key);
            }
        } else if let Some(object) = defaults.objectForKey(&key) {
            // SAFETY: validate the old value before serializing it. Wrapping
            // it in an array allows isValidJSONObject to accept scalar values.
            let data = unsafe {
                if !NSJSONSerialization::isValidJSONObject(&NSArray::from_slice(&[&*object])) {
                    continue;
                }
                NSJSONSerialization::dataWithJSONObject_options_error(
                    &object,
                    NSJSONWritingOptions::FragmentsAllowed,
                )
            }
            .map_err(|e| e.to_string())?;
            result[field] = serde_json::from_slice(&data.to_vec()).map_err(|e| e.to_string())?;
        }
    }
    Ok(if write.is_some() {
        Value::Bool(true)
    } else {
        result
    })
}

fn import_preferences(defaults: &NSUserDefaults, previous: &str) -> Res<Value> {
    let mut current = preferences(defaults, APP, None)?;
    if PREFERENCES
        .iter()
        .all(|(field, _)| current.get(*field).is_some())
    {
        return Ok(current);
    }
    let Ok(old) = defaults_for(previous) else {
        return Ok(current);
    };
    let values = preferences(&old, legacy::NAME, None)?;
    let mut missing = json!({});
    for (field, _) in PREFERENCES {
        if current.get(field).is_none() && values.get(field).is_some() {
            current[field] = values[field].clone();
            missing[field] = values[field].clone();
        }
    }
    preferences(defaults, APP, Some(&missing))?;
    Ok(current)
}

pub fn editor_closed(identifier: &str) -> bool {
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(identifier))
        .is_empty()
}

#[link(name = "UniformTypeIdentifiers", kind = "framework")]
extern "C" {
    static UTTypeData: &'static AnyObject;
}
fn file_panel(mtm: MainThreadMarker, request: &Value, open: bool) -> Res<Value> {
    let ext = request["ext"].as_str().ok_or(INVALID)?;
    let panel = if open {
        let dialog = NSOpenPanel::openPanel(mtm);
        dialog.setCanChooseDirectories(false);
        dialog.setAllowsMultipleSelection(false);
        dialog.into_super()
    } else {
        let dialog = NSSavePanel::savePanel(mtm);
        let name = request["name"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Figure.{ext}"));
        dialog.setNameFieldStringValue(&NSString::from_str(&name));
        dialog.setExtensionHidden(false);
        dialog
    };
    // SAFETY: UTType's factory accepts an NSString extension and returns a
    // nullable UTType. Both this object and UTTypeData are valid for the
    // panel's NSArray<UTType *> property, which is copied by AppKit.
    unsafe {
        let mut exts = match ext {
            "table" => vec!["csv", "tsv", "txt", "xlsx", "xls", "xlsm"],
            "figure" => vec!["png", "jpg", "jpeg", "tif", "tiff", "heic", "webp", "pdf"],
            "photo" => vec!["png", "jpg", "jpeg", "tif", "tiff", "heic", "webp"],
            _ => vec![ext],
        };
        if let Some(older) = legacy::extension(ext).filter(|_| open) {
            exts.push(older);
        }
        let kinds: Vec<Retained<AnyObject>> = exts
            .into_iter()
            .filter_map(|name| {
                let ty: Option<Retained<AnyObject>> =
                    msg_send![class!(UTType), typeWithFilenameExtension:&*NSString::from_str(name)];
                ty
            })
            .collect();
        let types = if kinds.is_empty() {
            NSArray::from_slice(&[UTTypeData])
        } else {
            NSArray::from_retained_slice(&kinds)
        };
        let _: () = msg_send![&*panel, setAllowedContentTypes: &*types];
    }
    let lang = request["language"]
        .as_str()
        .and_then(crate::language::Language::parse)
        .unwrap_or_else(crate::language::Language::system);
    panel.setPrompt(Some(&NSString::from_str(lang.tr(if open {
        "打开"
    } else {
        "保存"
    }))));
    if !open {
        panel.setNameFieldLabel(Some(&NSString::from_str(lang.tr("另存为"))));
    }
    if panel.runModal() == NSModalResponseOK {
        if let Some(path) = panel.URL().and_then(|url| url.path()) {
            return Ok(Value::String(path.to_string()));
        }
    }
    Ok(Value::Null)
}

fn clipboard(text: &str, testing: bool) -> Res<Value> {
    let board = if testing {
        NSPasteboard::pasteboardWithUniqueName()
    } else {
        NSPasteboard::generalPasteboard()
    };
    let text = NSString::from_str(text);
    board.clearContents();
    // SAFETY: AppKit exports a constant pasteboard type string.
    let format = unsafe { NSPasteboardTypeString };
    let copied = board.setString_forType(&text, format)
        && board.stringForType(format).as_deref() == Some(&*text);
    if testing {
        // SAFETY: release only the unique pasteboard allocated above. This
        // selector removes it from the pasteboard server and returns void.
        unsafe {
            let _: () = msg_send![&*board, releaseGlobally];
        }
    }
    if !copied {
        return Err("复制失败，请手动复制。".into());
    }
    Ok(Value::Bool(true))
}

pub fn invoke(op: &str, request: Value) -> Res<Value> {
    autoreleasepool(|_| {
        if matches!(op, "prefs" | "remember") {
            let defaults = defaults_for(EDITOR)?;
            return if op == "remember" {
                preferences(&defaults, APP, Some(&request))
            } else {
                import_preferences(&defaults, legacy::EDITOR)
            };
        }
        let mtm = MainThreadMarker::new().ok_or("系统对话框必须由主线程打开。")?;
        match op {
            "alert" => {
                let title = request["title"].as_str().ok_or(INVALID)?;
                let detail = request["detail"].as_str().ok_or(INVALID)?;
                let buttons = request["buttons"].as_array().ok_or(INVALID)?;
                let alert = NSAlert::new(mtm);
                alert.setMessageText(&NSString::from_str(title));
                alert.setInformativeText(&NSString::from_str(detail));
                for label in buttons {
                    alert.addButtonWithTitle(&NSString::from_str(label.as_str().ok_or(INVALID)?));
                }
                Ok(json!(alert.runModal() - NSAlertFirstButtonReturn))
            }
            "outputFolder" => {
                let panel = NSOpenPanel::openPanel(mtm);
                panel.setCanChooseDirectories(true);
                panel.setCanChooseFiles(false);
                panel.setAllowsMultipleSelection(false);
                panel.setCanCreateDirectories(true);
                panel.setPrompt(Some(&NSString::from_str(
                    request["prompt"].as_str().ok_or(INVALID)?,
                )));
                panel.setMessage(Some(&NSString::from_str(
                    request["message"].as_str().ok_or(INVALID)?,
                )));
                if panel.runModal() == NSModalResponseOK {
                    if let Some(path) = panel.URL().and_then(|url| url.path()) {
                        return Ok(json!(path.to_string()));
                    }
                }
                Ok(Value::Null)
            }
            "choose" | "destination" => file_panel(mtm, &request, op == "choose"),
            "clipboard" => clipboard(
                request["text"].as_str().ok_or(INVALID)?,
                request["testing"] == true,
            ),
            "edited" => {
                let app = NSApplication::sharedApplication(mtm);
                if let Some(window) = app.mainWindow().or_else(|| {
                    app.windows()
                        .iter()
                        .find(|w| w.isVisible() && w.canBecomeMainWindow())
                }) {
                    window.setDocumentEdited(request["dirty"] == true);
                    let url = request["path"]
                        .as_str()
                        .map(|path| NSURL::fileURLWithPath(&NSString::from_str(path)));
                    window.setRepresentedURL(url.as_deref());
                }
                Ok(Value::Bool(true))
            }
            _ => Err(INVALID.into()),
        }
    })
}

pub struct MacServices {
    recovery: storage::Recovery,
}
impl MacServices {
    pub fn new(recovery: PathBuf) -> Res<Self> {
        Ok(Self {
            recovery: storage::Recovery::new(recovery),
        })
    }
}
impl Services for MacServices {
    fn journal(&self, doc: &Value) -> bool {
        self.recovery.commit(None, doc).is_ok()
    }
    fn try_journal(&self, previous: Option<&Value>, doc: &Value) -> Res<()> {
        self.recovery.commit(previous, doc)
    }
    fn check(&self, scene: &Value) -> Value {
        scidraw_rendering::check(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_preferences_round_trip_and_one_way_import() {
        autoreleasepool(|_| {
            // Use a disposable domain so the user's preferences never change.
            let suite = format!("local.scidraw.test.{}", uuid::Uuid::new_v4());
            let previous = format!("{suite}.previous");
            let defaults = defaults_for(&suite).unwrap();
            let old = defaults_for(&previous).unwrap();
            let prefs = json!({
                "smart":false,"language":"fr",
                "grid":{"rulers":true,"visible":false,"snap":true,"step":2.5},
                "shapes":{"favorites":["岩层/砂岩","core.lib-box"],"recent":["core.shape"]}
            });
            preferences(&old, legacy::NAME, Some(&prefs)).unwrap();
            assert_eq!(import_preferences(&defaults, &previous).unwrap(), prefs);
            assert_eq!(preferences(&defaults, APP, None).unwrap(), prefs);
            preferences(&defaults, APP, Some(&json!({"smart":true}))).unwrap();
            defaults.removeObjectForKey(&NSString::from_str("SciDraw.GridPreferences"));
            let read = import_preferences(&defaults, &previous).unwrap();
            assert_eq!(read["smart"], true);
            assert_eq!(read["language"], "fr");
            assert_eq!(read["grid"], prefs["grid"]);
            assert_eq!(read["shapes"], prefs["shapes"]);
            assert_eq!(preferences(&old, legacy::NAME, None).unwrap(), prefs);
            preferences(&defaults, APP, Some(&json!({"language":"zh-Hant"}))).unwrap();
            let mut expected = read;
            let opts = crate::preferences::EditorDefaults::default().patched(
                &json!({"theme":"dark","startup":"blank","pngPpi":300,"exportFormat":"png","widthMm":85.5,"textPort":8711,"visionModel":"vision-2"})
            ).unwrap();
            preferences(&defaults, APP, Some(&json!({"editor":opts}))).unwrap();
            let reopened = defaults_for(&suite).unwrap();
            let persisted = preferences(&reopened, APP, None).unwrap();
            assert_eq!(
                crate::preferences::EditorDefaults::load(&persisted["editor"]),
                opts
            );
            expected["editor"] = persisted["editor"].clone();
            expected["language"] = json!("zh-Hant");
            assert_eq!(preferences(&defaults, APP, None).unwrap(), expected);
            preferences(&defaults, APP, Some(&json!({"language":"system"}))).unwrap();
            let automatic = import_preferences(&reopened, &previous).unwrap();
            assert_eq!(automatic["language"], "system");
            assert_eq!(automatic["editor"]["startup"], "blank");
            let keys = [
                "SciDraw.InterfaceLanguage",
                "SciDraw.EditorDefaults",
                "SciDraw.SmartAlignmentEnabled",
                "SciDraw.GridPreferences",
                "SciDraw.ShapePreferences",
            ];
            let stored = keys
                .iter()
                .all(|key| defaults.objectForKey(&NSString::from_str(key)).is_some());
            defaults.removePersistentDomainForName(&NSString::from_str(&suite));
            old.removePersistentDomainForName(&NSString::from_str(&previous));
            assert!(stored);
        });
    }
}
