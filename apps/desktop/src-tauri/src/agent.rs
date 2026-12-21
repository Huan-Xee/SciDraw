//! Extra capabilities are attached by the native pairing panel. The bridge
//! accepts an opaque directory handle, never a path, URL or bookmark.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use scidraw_bridge::contract::{invalid, reject};
use std::io::ErrorKind;
use storage::OutputDirectory;

type Response = Result<Value, Value>;

struct Target {
    folder: OutputDirectory,
    name: String,
}

pub(super) struct Grant {
    serial: u64,
    preview: bool,
    create: bool,
    save: bool,
    export: bool,
    token: String,
    output: Option<OutputDirectory>,
    bound: Option<Target>,
}

fn denied() -> Value {
    reject("SCOPE_DENIED", "请在配对时单独授予此操作的权限。")
}
fn changed() -> Value {
    reject(
        "FILE_CONFLICT",
        "输出位置或原件已变化，请检查文件并重新授权。",
    )
}

impl Grant {
    fn describe(&self, current: Option<&Path>) -> Value {
        let mut result = json!({"preview":self.preview,"create":self.create,"save":self.save,"export":self.export});
        if self.output.is_some() {
            result["directoryHandle"] = json!(self.token);
        }
        if self.save {
            result["saveTarget"] = json!(match (&self.bound, current) {
                (Some(binding), Some(path))
                    if binding.folder.path().join(&binding.name) == path =>
                    "bound",
                (None, None) if self.output.is_some() => "new",
                _ => "changed",
            });
        }
        result
    }

    fn target(&self, args: &Value, ext: &str) -> Result<(&OutputDirectory, String), Value> {
        let folder = self
            .output
            .as_ref()
            .filter(|_| args["directoryHandle"] == self.token)
            .ok_or_else(denied)?;
        let name = args["fileName"].as_str().unwrap_or_default();
        if name.trim().is_empty()
            || name != name.trim()
            || name.starts_with('.')
            || name.contains(['/', ':', '\\'])
            || name.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            return Err(reject("INVALID_INPUT", "请提供不含路径的有效文件名。"));
        }
        let name = if Path::new(name).extension().is_none() {
            format!("{name}.{ext}")
        } else {
            name.to_owned()
        };
        if name.len() > 255 || !has_extension(Path::new(&name), ext) {
            return Err(reject(
                "INVALID_INPUT",
                "文件名的扩展名必须与输出格式一致。",
            ));
        }
        Ok((folder, name))
    }
}

fn io_error(e: std::io::Error, save: bool) -> Value {
    match e.kind() {
        ErrorKind::AlreadyExists => reject("EXPORT_EXISTS", "目标文件已经存在，请换一个文件名。"),
        ErrorKind::InvalidData | ErrorKind::NotFound => changed(),
        _ if save => reject("SAVE_FAILED", "保存失败，请检查授权位置和磁盘空间。"),
        _ => reject("EXPORT_FAILED", "导出失败，请检查授权位置和磁盘空间。"),
    }
}

impl Workspace {
    pub fn grant(&mut self, request: Value, directory: Option<&Path>) -> Res<()> {
        let client = request["client"]
            .as_str()
            .ok_or("连接请求已失效")?
            .to_owned();
        let options = &request["permissions"];
        let preview = options["preview"] == true;
        let create = options["create"] == true;
        let save = options["save"] == true;
        let export = options["export"] == true;
        if (create || save || export) && request["mode"] != "apply" {
            return Err("文件和新建权限需要受限直改模式。".into());
        }
        let open = |path: &Path| {
            OutputDirectory::open(path).map_err(|_| "请选择有效的本机输出文件夹。".to_owned())
        };
        let bound = if save {
            if let Some(path) = self.save_location() {
                if !has_extension(path, "scidraw") {
                    return Err("请先在本机另存为 .scidraw 工程。".into());
                }
                Some(Target {
                    folder: open(path.parent().ok_or("请选择有效的本机输出文件夹。")?)?,
                    name: path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .ok_or("工程名称无效。")?
                        .to_owned(),
                })
            } else {
                None
            }
        } else {
            None
        };
        let output = if export || (save && (bound.is_none() || create)) {
            Some(open(directory.ok_or("请选择有效的本机输出文件夹。")?)?)
        } else {
            None
        };
        self.call(request)?;
        let serial = self.engine.pairing(&client).ok_or("连接请求已失效")?;
        self.grants.insert(
            client,
            Grant {
                serial,
                preview,
                create,
                save,
                export,
                token: Uuid::new_v4().to_string(),
                output,
                bound,
            },
        );
        Ok(())
    }

    pub(super) fn prune_grants(&mut self) {
        self.grants
            .retain(|client, access| self.engine.pairing(client) == Some(access.serial));
    }

    pub(super) fn describe_grants(&mut self, state: &mut Value) {
        self.prune_grants();
        if let Some(items) = state["access"].as_array_mut() {
            for item in items {
                if let Some(g) = item["client"].as_str().and_then(|id| self.grants.get(id)) {
                    item["permissions"] = g.describe(self.save_location());
                    if let Some(folder) = &g.output {
                        item["folderName"] = json!(filename(folder.path()));
                    }
                }
            }
        }
    }

    pub(super) fn route_agent(&mut self, input: Value) -> Value {
        let client = input["client"].as_str().unwrap_or_default();
        let tool = input["tool"].as_str().unwrap_or_default();
        let args = &input["args"];
        if !matches!(tool, "create" | "save" | "export" | "preview") {
            let revision = self.revision();
            let context = (tool == "context").then(|| client.to_owned());
            let mut result = self.engine.call(input);
            if self.revision() != revision {
                self.dirty = true;
            }
            if let Some(client) = context.as_deref().filter(|_| result["status"] == "ok") {
                result["permissions"] = self
                    .grants
                    .get(client)
                    .filter(|g| self.engine.pairing(client) == Some(g.serial))
                    .map(|g| g.describe(self.save_location()))
                    .unwrap_or_else(
                        || json!({"preview":false,"save":false,"create":false,"export":false}),
                    );
            }
            return result;
        }
        if let Some(error) = invalid(tool, args) {
            return error;
        }
        match self.engine.begin_transfer(client, tool, args) {
            Err(e) => return e,
            Ok(Some(receipt)) => return receipt,
            Ok(None) => (),
        }
        self.prune_grants();
        let Some(mut grant) = self.grants.remove(client) else {
            return denied();
        };
        let result = match tool {
            "preview" if grant.preview => self.agent_preview(client, args),
            "save" if grant.save => self.agent_save(&mut grant, args),
            "export" if grant.export => self.agent_export(&grant, args),
            "create" if grant.create => self.agent_create(&mut grant, client, args),
            _ => Err(denied()),
        }
        .unwrap_or_else(|e| e);
        self.grants.insert(client.to_owned(), grant);
        self.prune_grants();
        self.engine.finish_transfer(client, tool, args, result)
    }

    fn agent_create(&mut self, grant: &mut Grant, client: &str, args: &Value) -> Response {
        if self.dirty {
            return Err(reject(
                "UNSAVED_CHANGES",
                "当前图稿尚未保存。请先保存，再新建工程。",
            ));
        }
        let result = self.engine.create_draft(client, args)?;
        self.dirty = true;
        self.location = None;
        self.digest = None;
        self.history_warning = None;
        grant.bound = None;
        Ok(result)
    }

    fn agent_preview(&self, client: &str, args: &Value) -> Response {
        let (scene, mut map) = self.engine.preview_scene(client, args)?;
        let vector = args["format"] == "svg";
        let data = if vector {
            scidraw_rendering::render(&scene, "svg", 0)
        } else {
            scidraw_rendering::thumbnail(&scene)
        }
        .map_err(|_| reject("PREVIEW_FAILED", "无法渲染预览，请检查授权对象。"))?;
        if data.len() > 4 * 1024 * 1024 {
            return Err(reject("PREVIEW_LIMIT", "预览过大，请缩小选择范围。"));
        }
        map["status"] = "ok".into();
        map["mimeType"] = if vector { "image/svg+xml" } else { "image/png" }.into();
        if !vector {
            map["widthPx"] = json!(u32::from_be_bytes(data[16..20].try_into().unwrap()));
            map["heightPx"] = json!(u32::from_be_bytes(data[20..24].try_into().unwrap()));
        }
        map["data"] = STANDARD.encode(data).into();
        if let Some(key) = args.get("proposalId") {
            map["proposalId"] = key.clone();
        }
        Ok(map)
    }

    fn agent_save(&mut self, grant: &mut Grant, args: &Value) -> Response {
        let target = match (&grant.bound, self.save_location()) {
            (Some(binding), Some(path)) if path == binding.folder.path().join(&binding.name) => {
                if args.get("fileName").is_some() || args.get("directoryHandle").is_some() {
                    return Err(reject(
                        "SCOPE_DENIED",
                        "工程已绑定保存位置，请省略目录和文件名。",
                    ));
                }
                Target {
                    folder: binding.folder.try_clone().map_err(|_| changed())?,
                    name: binding.name.clone(),
                }
            }
            (None, None) => {
                let (folder, name) = grant.target(args, "scidraw")?;
                Target {
                    folder: folder.try_clone().map_err(|_| changed())?,
                    name,
                }
            }
            _ => return Err(changed()),
        };
        let expected = if grant.bound.is_some() {
            Some(self.digest.clone().ok_or_else(changed)?)
        } else {
            None
        };
        let path = target.folder.path().join(&target.name);
        let doc = self.doc();
        let data = storage::encode(&doc)
            .map_err(|_| reject("SAVE_FAILED", "工程无法保存，请检查容量和资源。"))?;
        self.history_warning = None;
        if let Some(digest) = expected.as_deref().filter(|_| self.dirty) {
            self.history_warning = self.preserve_original(&path, digest).err();
        }
        target
            .folder
            .write(&target.name, &data, expected.as_deref())
            .map_err(|e| io_error(e, true))?;
        self.saved(&path, &doc, &data);
        let reply = json!({"status":"committed","committed":true,"fileName":target.name,"bytes":data.len(),
            "historyComplete":self.history_warning.is_none(),"saveTarget":"bound"});
        grant.bound = Some(target);
        Ok(reply)
    }

    fn agent_export(&mut self, grant: &Grant, args: &Value) -> Response {
        let format = args["format"].as_str().ok_or_else(denied)?;
        let (folder, name) = grant.target(args, format)?;
        if format != "png" && args.get("ppi").is_some() {
            return Err(reject("INVALID_INPUT", "只有 PNG 支持设置分辨率。"));
        }
        let ppi = args["ppi"].as_u64().unwrap_or(600);
        let scene = self
            .call(json!({"action":"scene"}))
            .map_err(|_| reject("CHECK_FAILED", "图形预检未通过"))?;
        let issues = scidraw_rendering::check(&scene);
        let issues = issues
            .as_array()
            .ok_or_else(|| reject("CHECK_FAILED", "图形预检未通过"))?;
        if issues.iter().any(|i| i["severity"] == "error") {
            return Err(reject("CHECK_FAILED", "图形预检未通过"));
        }
        let data = scidraw_rendering::render(&scene, format, ppi)
            .map_err(|_| reject("EXPORT_FAILED", "无法生成文件，请检查画板尺寸和分辨率。"))?;
        folder
            .write(&name, &data, None)
            .map_err(|e| io_error(e, false))?;
        // The export grant permits writing the whole active artboard to the
        // chosen folder. It does not expand the client's read grant.
        let mut result = json!({"status":"committed","committed":true,"fileName":name,
            "format":format,"bytes":data.len(),"boardId":self.active_page_id(),
            "widthMm":scene["width"],"heightMm":scene["height"],
            "checks":{"errorCount":0,"warningCount":issues.iter().filter(|i|i["severity"]=="warning").count()}});
        if format == "png" {
            result["ppi"] = ppi.into();
            result["widthPx"] = json!(u32::from_be_bytes(data[16..20].try_into().unwrap()));
            result["heightPx"] = json!(u32::from_be_bytes(data[20..24].try_into().unwrap()));
        }
        Ok(result)
    }
}
