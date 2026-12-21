//! Rust/WASM front end for local, synchronous canvas interaction. Documents
//! belong to the host. Keep only referenced stencil paths in the canvas.
mod alignment;
mod artwork;
mod compare;
mod gestures;
mod manipulation;
mod overlays;
mod preview;
mod vertices;
mod view;
use scidraw_geometry::{round, Result};
use serde_json::{json, Value as V};

fn array(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn num(v: &V) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn text(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn invalid(msg: &str) -> V {
    json!({"message":msg,"code":"INVALID_INPUT"})
}
pub fn dispatch(action: &str, args: V) -> Result<V> {
    if !args.is_array() {
        return Err(invalid("画布参数无效"));
    }
    if let Some(tag) = action.strip_prefix("alignment.") {
        return Ok(alignment::invoke(tag, &args));
    }
    if let Some(tag) = action.strip_prefix("overlay.") {
        return overlays::invoke(tag, &args);
    }
    if let Some(tag) = action.strip_prefix("view.") {
        return view::invoke(tag, &args);
    }
    if let Some(tag) = action.strip_prefix("gesture.") {
        return gestures::invoke(tag, args);
    }
    if let Some(tag) = action.strip_prefix("art.") {
        return artwork::invoke(tag, &args);
    }
    scidraw_geometry::invoke(action, args)
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use std::cell::RefCell;
    // The module owns every allocation. Never reconstruct pointers supplied by JS.
    thread_local! {static EXCHANGE:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}
    #[no_mangle]
    pub extern "C" fn prepare(len: usize) -> *mut u8 {
        if len > 96 * 1024 * 1024 {
            return std::ptr::null_mut();
        }
        EXCHANGE.with_borrow_mut(|buf| {
            buf.resize(len, 0);
            buf.as_mut_ptr()
        })
    }
    #[no_mangle]
    pub extern "C" fn compute() -> usize {
        EXCHANGE.with_borrow_mut(|buf| {
            let response = match serde_json::from_slice::<(String, V)>(buf) {
                Ok((tag, args)) => dispatch(&tag, args),
                Err(_) => Err(invalid("画布参数解析失败")),
            };
            buf.clear();
            if serde_json::to_writer(&mut *buf, &response).is_err() {
                buf.clear();
                buf.extend_from_slice(br#"{"Err":{"code":"SERIALIZATION_FAILED"}}"#)
            }
            buf.len()
        })
    }
    #[no_mangle]
    pub extern "C" fn output() -> *const u8 {
        EXCHANGE.with_borrow(|b| b.as_ptr())
    }
}
