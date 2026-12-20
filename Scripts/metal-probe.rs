//! Apple Silicon only. No extra crates, window, model, or user documents.
//! rustc --edition 2021 -O Scripts/metal-probe.rs -o /tmp/scidraw-metal
//! /tmp/scidraw-metal
//!
//! One draw call per frame. Timings exclude shader compilation, allocation,
//! and CPU pixel checks. Does not measure WebKit, presentation,
//! vector tessellation, text, routing or CPU to GPU scene upload.
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
compile_error!("This probe targets Apple Silicon macOS.");

use std::{
    ffi::{c_char, c_void, CStr},
    ptr::null_mut,
    time::Instant,
};
type Id = *mut c_void;
const WARMUP: usize = 10;
const SAMPLES: usize = 60;

#[link(name = "Metal", kind = "framework")]
extern "C" {
    fn MTLCreateSystemDefaultDevice() -> Id;
}
#[link(name = "Foundation", kind = "framework")]
#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_msgSend();
}

// objc_msgSend must have a nonvariadic signature matching the selector.
// This probe uses only the arm64 ABI. BOOL is bool, NSUInteger is usize.
macro_rules! send {
    ($receiver:expr, $selector:literal -> $result:ty $(, $arg:expr => $kind:ty)*) => {{
        let receiver = $receiver;
        assert!(!receiver.is_null(), "nil receiver for {}", $selector);
        let selector = sel_registerName(concat!($selector, "\0").as_ptr().cast());
        let invoke: unsafe extern "C" fn(Id, Id $(, $kind)*) -> $result =
            std::mem::transmute(objc_msgSend as *const ());
        invoke(receiver, selector $(, $arg)*)
    }};
}

#[repr(C)]
struct Region {
    origin: [usize; 3],
    size: [usize; 3],
}

// 20 columns × 15 rows. One quad per block or horizontal link.
// Procedural geometry keeps this probe independent of the application.
const SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;
struct Vertex { float4 position [[position]]; float4 color; };
vertex Vertex block(uint v [[vertex_id]], uint i [[instance_id]]) {
    bool link = i >= 300;
    uint n = link ? i - 300 : i, columns = link ? 19 : 20;
    float2 center = float2(n % columns, n / columns) + float2(link ? 1.0 : 0.5, 0.5);
    float2 size = link ? float2(0.4, 0.08) : float2(0.6, 0.6);
    float2 corner = float2(v & 1, v >> 1) - 0.5;
    float2 xy = (center + size * corner) / float2(20, 15);
    Vertex out;
    out.position = float4(2 * xy.x - 1, 1 - 2 * xy.y, 0, 1);
    out.color = link ? float4(1,0,0,1) : float4(0,0,1,1);
    return out;
}
fragment float4 fill(Vertex in [[stage_in]]) { return in.color; }
"#;

unsafe fn string(value: &str) -> Id {
    let utf8 = std::ffi::CString::new(value).unwrap();
    send!(objc_getClass(c"NSString".as_ptr()), "stringWithUTF8String:" -> Id, utf8.as_ptr() => *const c_char)
}
unsafe fn describe(object: Id) -> String {
    if object.is_null() {
        return "no details".into();
    }
    let description = send!(object, "description" -> Id);
    let ptr = send!(description, "UTF8String" -> *const c_char);
    assert!(!ptr.is_null());
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}
unsafe fn attachment(desc: Id) -> Id {
    let attachments = send!(desc, "colorAttachments" -> Id);
    send!(attachments, "objectAtIndexedSubscript:" -> Id, 0 => usize)
}

const BGRA8_UNORM: usize = 80;
unsafe fn pipeline(device: Id) -> Id {
    let mut error: Id = null_mut();
    let library = send!(device, "newLibraryWithSource:options:error:" -> Id,
        string(SOURCE) => Id, null_mut() => Id, &mut error => *mut Id);
    assert!(!library.is_null(), "{}", describe(error));
    let vertex = send!(library, "newFunctionWithName:" -> Id, string("block") => Id);
    let fragment = send!(library, "newFunctionWithName:" -> Id, string("fill") => Id);
    let desc = send!(objc_getClass(c"MTLRenderPipelineDescriptor".as_ptr()), "new" -> Id);
    send!(desc, "setVertexFunction:" -> (), vertex => Id);
    send!(desc, "setFragmentFunction:" -> (), fragment => Id);
    send!(attachment(desc), "setPixelFormat:" -> (), BGRA8_UNORM => usize);
    let state = send!(device, "newRenderPipelineStateWithDescriptor:error:" -> Id,
        desc => Id, &mut error => *mut Id);
    assert!(!state.is_null(), "{}", describe(error));
    for obj in [vertex, fragment, library, desc] {
        send!(obj, "release" -> ());
    }
    state
}

fn report(name: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    let n = times.len();
    let median = (times[(n - 1) / 2] + times[n / 2]) / 2.;
    let p95 = times[(95 * n).div_ceil(100) - 1];
    println!("  {name}: median={median:.3} ms p95={p95:.3} ms");
}

fn check_pixels(data: &[u8], w: usize, h: usize) {
    // Odd x indices hit the block centres. Even ones hit the links.
    let sample = |x: usize, y: usize| {
        let start = ((y * h / 30) * w + x * w / 40) * 4;
        &data[start..start + 3]
    };
    assert_eq!(sample(0, 0), [0, 0, 0]);
    for row in 0..15 {
        for col in 0..20 {
            assert_eq!(sample(2 * col + 1, 2 * row + 1), [255, 0, 0]);
            if col < 19 {
                assert_eq!(sample(2 * col + 2, 2 * row + 1), [0, 0, 255]);
            }
        }
    }
}

unsafe fn run(device: Id, queue: Id, state: Id, w: usize, h: usize) {
    let format = send!(objc_getClass(c"MTLTextureDescriptor".as_ptr()),
        "texture2DDescriptorWithPixelFormat:width:height:mipmapped:" -> Id,
        BGRA8_UNORM => usize, w => usize, h => usize, false => bool);
    send!(format, "setUsage:" -> (), 4 => usize); // render target
    send!(format, "setStorageMode:" -> (), 0 => usize); // shared
    let texture = send!(device, "newTextureWithDescriptor:" -> Id, format => Id);
    let bytes = send!(texture, "allocatedSize" -> usize);
    let pass = send!(objc_getClass(c"MTLRenderPassDescriptor".as_ptr()), "new" -> Id);
    let color = attachment(pass);
    send!(color, "setTexture:" -> (), texture => Id);
    send!(color, "setLoadAction:" -> (), 2 => usize); // clear to black
    send!(color, "setStoreAction:" -> (), 1 => usize); // store
    let mut output = vec![0u8; w * h * 4];
    let [mut draw, mut gpu, mut read] = std::array::from_fn(|_| Vec::with_capacity(SAMPLES));
    for frame in 0..WARMUP + SAMPLES {
        let pool = send!(objc_getClass(c"NSAutoreleasePool".as_ptr()), "new" -> Id);
        let begin = Instant::now();
        let cmd = send!(queue, "commandBuffer" -> Id);
        let encoder = send!(cmd, "renderCommandEncoderWithDescriptor:" -> Id, pass => Id);
        send!(encoder, "setRenderPipelineState:" -> (), state => Id);
        send!(encoder, "drawPrimitives:vertexStart:vertexCount:instanceCount:" -> (),
            4 => usize, 0 => usize, 4 => usize, 585 => usize); // triangle strip
        send!(encoder, "endEncoding" -> ());
        send!(cmd, "commit" -> ());
        send!(cmd, "waitUntilCompleted" -> ());
        let wall = begin.elapsed().as_secs_f64() * 1e3;
        assert_eq!(send!(cmd, "status" -> usize), 4, "GPU command failed");
        let duration = send!(cmd, "GPUEndTime" -> f64) - send!(cmd, "GPUStartTime" -> f64);
        let region = Region {
            origin: [0; 3],
            size: [w, h, 1],
        };
        let begin_read = Instant::now();
        send!(texture, "getBytes:bytesPerRow:fromRegion:mipmapLevel:" -> (),
            output.as_mut_ptr() => *mut u8, w * 4 => usize, region => Region, 0 => usize);
        let transfer = begin_read.elapsed().as_secs_f64() * 1e3;
        check_pixels(&output, w, h);
        if frame >= WARMUP {
            draw.push(wall);
            gpu.push(duration * 1e3);
            read.push(transfer);
        }
        send!(pool, "drain" -> ());
    }
    println!(
        "{w}x{h} allocated={bytes} B CPU readback buffer={} B verified=585+background",
        output.len()
    );
    report("encode + submit + wait", draw);
    if gpu.iter().all(|&ms| ms > 0.) {
        report("GPU interval", gpu);
    }
    report("getBytes", read);
    send!(pass, "release" -> ());
    send!(texture, "release" -> ());
}

fn main() {
    // SAFETY: each Create/new result is held until dependent commands
    // finish, then released. Borrowed objects stay inside autorelease pools.
    unsafe {
        let pool = send!(objc_getClass(c"NSAutoreleasePool".as_ptr()), "new" -> Id);
        let device = MTLCreateSystemDefaultDevice();
        assert!(!device.is_null(), "Metal device unavailable");
        println!(
            "{} BGRA8 shared offscreen, 300 blocks, 285 links, warmup={WARMUP} samples={SAMPLES}",
            describe(send!(device, "name" -> Id))
        );
        let queue = send!(device, "newCommandQueue" -> Id);
        let state = pipeline(device);
        for (w, h) in [(1280, 800), (2560, 1600), (3840, 2160)] {
            run(device, queue, state, w, h);
        }
        for obj in [state, queue, device] {
            send!(obj, "release" -> ());
        }
        send!(pool, "drain" -> ());
    }
}
