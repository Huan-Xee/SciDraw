//! Ephemeral, offline WebKit host for Scripts/palette-audit/export.py.
use objc2::{
    define_class, msg_send, rc::Retained, runtime::ProtocolObject, DefinedClass, MainThreadOnly,
};
use objc2_app_kit::NSApplication;
use objc2_foundation::{
    MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSURL,
};
use objc2_web_kit::{
    WKNavigationAction, WKNavigationActionPolicy as Policy, WKNavigationDelegate, WKScriptMessage,
    WKScriptMessageHandler, WKUserContentController, WKWebView, WKWebViewConfiguration,
    WKWebsiteDataStore,
};
use std::{cell::Cell, fs::File, io::Write, path::PathBuf, process::exit, time::Duration};

struct State {
    index: Retained<NSURL>,
    entries: Cell<bool>,
}

fn fail(message: &str) -> ! {
    eprintln!("{}", message.chars().take(2000).collect::<String>());
    exit(2)
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    struct AuditHost;

    unsafe impl NSObjectProtocol for AuditHost {}

    unsafe impl WKNavigationDelegate for AuditHost {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn navigate(
            &self,
            _: &WKWebView,
            action: &WKNavigationAction,
            decide: &block2::Block<dyn Fn(Policy)>,
        ) {
            // SAFETY: WebKit invokes the delegate on the main thread with a
            // live action and a decision block. Call that block exactly once.
            let url = unsafe { action.request() }.URL();
            decide.call((if url.as_deref() == Some(&self.ivars().index) {
                Policy::Allow
            } else {
                Policy::Cancel
            },));
        }
    }

    unsafe impl WKScriptMessageHandler for AuditHost {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn receive(&self, _: &WKUserContentController, message: &WKScriptMessage) {
            // SAFETY: WebKit supplies a live message on the main thread.
            let (main_frame, name, body) = unsafe {
                (
                    message.frameInfo().isMainFrame(),
                    message.name(),
                    message.body(),
                )
            };
            if !main_frame {
                fail("unexpected subframe");
            }
            let Some(data) = body.downcast_ref::<NSString>() else {
                fail("expected string");
            };
            if name.to_string() == "error" {
                fail(&data.to_string());
            }
            let rendered = self.ivars().entries.get();
            let expected = if rendered { "rendered" } else { "entries" };
            if name.to_string() != expected {
                fail("unexpected audit message order");
            }
            if let Err(error) = File::create_new(format!("{expected}.json"))
                .and_then(|mut file| file.write_all(data.to_string().as_bytes()))
            {
                fail(&error.to_string());
            }
            if rendered {
                exit(0);
            }
            self.ivars().entries.set(true);
        }
    }
);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mtm = MainThreadMarker::new().ok_or("main thread required")?;
    let page = PathBuf::from("page").canonicalize()?;
    let index = page.join("audit.html");
    if !index.is_file() {
        return Err("missing audit.html".into());
    }
    let root = NSURL::from_file_path(page).ok_or("invalid audit root")?;
    let index = NSURL::from_file_path(index).ok_or("invalid audit URL")?;
    let app = NSApplication::sharedApplication(mtm);
    let host = AuditHost::alloc(mtm).set_ivars(State {
        index,
        entries: Cell::new(false),
    });
    // SAFETY: the delegate is initialized once and remains live for the
    // whole run loop. Only the temporary page folder is readable by WebKit.
    let (_host, _view) = unsafe {
        let host: Retained<AuditHost> = msg_send![super(host), init];
        let config = WKWebViewConfiguration::new(mtm);
        config.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(mtm));
        let controller = config.userContentController();
        for name in ["entries", "rendered", "error"] {
            controller.addScriptMessageHandler_name(
                ProtocolObject::from_ref(&*host),
                &NSString::from_str(name),
            );
        }
        let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(1000., 900.));
        let view = WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), frame, &config);
        view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*host)));
        view.loadFileURL_allowingReadAccessToURL(&host.ivars().index, &root)
            .ok_or("failed to load audit page")?;
        (host, view)
    };
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(180));
        fail("palette audit timed out");
    });
    app.run();
    Err("unexpected WebKit shutdown".into())
}
