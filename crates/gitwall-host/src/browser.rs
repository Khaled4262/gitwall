//! WebView2 set-up shared by the control panel and the wallpaper pages: browser profiles and their
//! flags, what a page may not do, and serving folders on virtual hosts.
use crate::data::{Disk, write_checked};
use std::path::{Path, PathBuf};
use webview2_com::LaunchingExternalUriSchemeEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Environment, ICoreWebView2LaunchingExternalUriSchemeEventHandler,
};
use wry::{PermissionResponse, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

/// Serve each folder at `https://<host>/`. Other origins may show these files but not read them,
/// so a page from the web can't copy them.
pub fn map_hosts(view: &WebView, hosts: &[(&str, &Path)]) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::{HSTRING, Interface};
    let access = COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS;
    if let Ok(view) = view.webview().cast::<ICoreWebView2_3>() {
        for (host, folder) in hosts {
            let _ = unsafe {
                view.SetVirtualHostNameToFolderMapping(
                    &HSTRING::from(*host),
                    &HSTRING::from(folder.as_os_str()),
                    access,
                )
            };
        }
    }
}

/// Browser flags for every page, as wry sets them: no mini menu or SmartScreen, sound without a click.
/// The `enable` flags turn on Chromium's local network checks, which refuse a page from the internet
/// this PC and the local network unless it is permitted, and no page is (see `guarded`).
pub const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
     --enable-features=LocalNetworkAccessChecks,msWebViewAllowLocalNetworkAccessChecks \
     --autoplay-policy=no-user-gesture-required";
/// Browser flags added for pages that may not use the internet: every request goes to a proxy that
/// isn't there, requests to this PC's own servers too.
pub const OFFLINE: &str = "--proxy-server=http://127.0.0.1:9 --proxy-bypass-list=<-loopback>";

/// The browser profile for pages that may not use the internet. WebRTC sends straight past the
/// proxy, and WebView2 ignores the browser flag that would stop it, so the profile's own setting
/// keeps WebRTC to the proxy.
pub struct OfflineProfile {
    folder: PathBuf,
    /// The setting is in place. From then on the file is the browser's, which keeps the setting.
    ready: bool,
}

impl OfflineProfile {
    pub fn new(folder: PathBuf) -> OfflineProfile {
        OfflineProfile { folder, ready: false }
    }

    /// Start a browser in the profile with `start`, but only once the setting is sure to be there.
    pub fn start<E>(&mut self, disk: &impl Disk, start: impl FnOnce(&Path) -> Result<E, String>) -> Result<E, String> {
        if !self.ready {
            let prefs = self.folder.join("EBWebView").join("Default").join("Preferences");
            write_checked(disk, &prefs, r#"{"webrtc":{"ip_handling_policy":"disable_non_proxied_udp"}}"#).map_err(
                |e| {
                    format!(
                        "gitwall couldn't set up the browser that keeps pages offline ({e}), so it doesn't start them. \
                         Check that the disk isn't full, then start gitwall again."
                    )
                },
            )?;
            self.ready = true;
        }
        start(&self.folder)
    }
}

/// A WebView2 environment for the browser profile in `folder`, started with the browser flags
/// `args`, as wry would make it except that WebView2 keeps its crash dumps in the profile, which
/// gitwall empties at every start, instead of sending them to Microsoft: a dump holds what the page
/// had in memory.
pub fn environment(folder: &Path, args: &str) -> Result<ICoreWebView2Environment, String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::Win32::Globalization::*;
    use windows::core::{HSTRING, PCWSTR};
    let options = webview2_com::CoreWebView2EnvironmentOptions::default();
    let mut language = [0; MAX_LOCALE_NAME as usize];
    let length =
        unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut language), LOCALE_ALLOW_NEUTRAL_NAMES) };
    unsafe {
        options.set_additional_browser_arguments(args.into());
        options.set_language(String::from_utf16_lossy(&language[..(length as usize).saturating_sub(1)]));
        options.set_is_custom_crash_reporting_enabled(true);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let created = webview2_com::CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
        let _ = tx.send(result.ok().and(env));
        Ok(())
    }));
    let folder = HSTRING::from(folder.as_os_str());
    let options = ICoreWebView2EnvironmentOptions::from(options);
    unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &created) }
        .ok()
        .and_then(|()| webview2_com::wait_with_pump(rx).ok().flatten())
        .ok_or_else(|| "The Microsoft Edge WebView2 Runtime didn't start. Restart Windows, then try again.".into())
}

/// A page in `environment` that may not download files, use the camera, microphone, location or
/// any other device, or fill in forms with what it saw before.
pub fn guarded(environment: ICoreWebView2Environment) -> WebViewBuilder<'static> {
    WebViewBuilder::new()
        .with_environment(environment)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_general_autofill_enabled(false)
}

/// A page as `open` needs it, so that a test can stand in for WebView2.
pub trait Page {
    /// Have `handler` called before the page opens another app.
    fn on_external_link(&self, handler: &ICoreWebView2LaunchingExternalUriSchemeEventHandler) -> Result<(), String>;
    fn load(&self, url: &str) -> Result<(), String>;
}

impl Page for WebView {
    fn on_external_link(&self, handler: &ICoreWebView2LaunchingExternalUriSchemeEventHandler) -> Result<(), String> {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_18;
        use windows::core::Interface;
        let view = self.webview().cast::<ICoreWebView2_18>().map_err(|_| "it is too old".to_string())?;
        let mut token = 0;
        unsafe { view.add_LaunchingExternalUriScheme(handler, &mut token) }.map_err(|e| e.message())
    }

    fn load(&self, url: &str) -> Result<(), String> {
        self.load_url(url).map_err(|e| e.to_string())
    }
}

/// Load `url` in `page`, but only once links to other apps (`mailto:`, `ms-settings:` and the
/// like) are sure to open nothing. After an error the page has loaded nothing and must be dropped.
pub fn open(page: &impl Page, url: &str) -> Result<(), String> {
    let handler = LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
        if let Some(args) = args {
            unsafe { args.SetCancel(true)? };
        }
        Ok(())
    }));
    page.on_external_link(&handler).map_err(|e| {
        format!(
            "The Microsoft Edge WebView2 Runtime can't stop pages from opening other apps ({e}), so gitwall doesn't \
             show them. Update it from https://developer.microsoft.com/microsoft-edge/webview2, then start gitwall \
             again."
        )
    })?;
    page.load(url)
}

/// What `guarded` can't set before the page exists: no script dialogs, and SmartScreen checks no
/// address with Microsoft, as wry's browser flags also make sure.
pub fn lock(view: &WebView) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::Interface;
    // A wallpaper's `alert` would put a window with its own words on the desktop.
    if let Ok(settings) = unsafe { view.webview().Settings() } {
        let _ = unsafe { settings.SetAreDefaultScriptDialogsEnabled(false) };
    }
    if let Ok(settings) = unsafe { view.webview().Settings() }.and_then(|s| s.cast::<ICoreWebView2Settings8>()) {
        let _ = unsafe { settings.SetIsReputationCheckingRequired(false) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::RealDisk;
    use serde_json::Value;
    use std::cell::{Cell, RefCell};
    use std::io;

    #[test]
    fn no_browser_starts_without_the_offline_setting() {
        /// Fails to make the folder, to write the file, or to write all of it.
        struct Fails(u8);
        impl Disk for Fails {
            fn create_dir_all(&self, path: &Path) -> io::Result<()> {
                if self.0 == 0 { Err(io::Error::other("no folder")) } else { std::fs::create_dir_all(path) }
            }
            fn write(&self, path: &Path, text: &str) -> io::Result<()> {
                if self.0 == 1 { Err(io::Error::other("no file")) } else { std::fs::write(path, &text[..9]) }
            }
        }
        let folder = std::env::temp_dir().join("gitwall-test-offline");
        let _ = std::fs::remove_dir_all(&folder);
        let mut profile = OfflineProfile::new(folder.clone());
        let starts = Cell::new(0);
        for (fault, why) in ["no folder", "no file", "written whole"].into_iter().enumerate() {
            let started = profile.start(&Fails(fault as u8), |_| {
                starts.set(starts.get() + 1);
                Ok(())
            });
            assert!(started.unwrap_err().contains(why));
        }
        assert_eq!(starts.get(), 0);
        let policy = profile.start(&RealDisk, |folder| {
            let text = std::fs::read_to_string(folder.join(r"EBWebView\Default\Preferences")).unwrap();
            Ok(serde_json::from_str::<Value>(&text).unwrap()["webrtc"]["ip_handling_policy"].clone())
        });
        assert_eq!(policy.unwrap(), "disable_non_proxied_udp", "in place before the browser starts");
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Stands in for WebView2: one that is too old, refuses the handler, or takes it.
    struct Fake {
        guard: Result<(), &'static str>,
        handler: RefCell<Option<ICoreWebView2LaunchingExternalUriSchemeEventHandler>>,
        /// For each address loaded, whether a link to another app on it was cancelled.
        loaded: RefCell<Vec<bool>>,
    }

    impl Page for Fake {
        fn on_external_link(
            &self,
            handler: &ICoreWebView2LaunchingExternalUriSchemeEventHandler,
        ) -> Result<(), String> {
            self.guard?;
            self.handler.replace(Some(handler.clone()));
            Ok(())
        }

        fn load(&self, _: &str) -> Result<(), String> {
            let cancelled = std::rc::Rc::new(Cell::new(false));
            if let Some(handler) = &*self.handler.borrow() {
                let link: ICoreWebView2LaunchingExternalUriSchemeEventArgs = Link(cancelled.clone()).into();
                unsafe { handler.Invoke(None, &link) }.unwrap();
            }
            self.loaded.borrow_mut().push(cancelled.get());
            Ok(())
        }
    }

    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::{BOOL, PWSTR, Result as WinResult};

    /// A link to another app, as WebView2 reports it.
    #[windows_core::implement(ICoreWebView2LaunchingExternalUriSchemeEventArgs)]
    struct Link(std::rc::Rc<Cell<bool>>);

    impl ICoreWebView2LaunchingExternalUriSchemeEventArgs_Impl for Link_Impl {
        fn Uri(&self, _: *mut PWSTR) -> WinResult<()> {
            Ok(())
        }
        fn InitiatingOrigin(&self, _: *mut PWSTR) -> WinResult<()> {
            Ok(())
        }
        fn IsUserInitiated(&self, _: *mut BOOL) -> WinResult<()> {
            Ok(())
        }
        fn Cancel(&self, _: *mut BOOL) -> WinResult<()> {
            Ok(())
        }
        fn SetCancel(&self, value: BOOL) -> WinResult<()> {
            self.0.set(value.as_bool());
            Ok(())
        }
        fn GetDeferral(&self) -> WinResult<ICoreWebView2Deferral> {
            Err(windows::Win32::Foundation::E_NOTIMPL.into())
        }
    }

    #[test]
    fn a_page_loads_only_once_links_to_other_apps_are_stopped() {
        let page = |guard| Fake { guard, handler: RefCell::default(), loaded: RefCell::default() };
        for why in ["it is too old", "the handler was refused"] {
            let fake = page(Err(why));
            let told = open(&fake, "https://pond.example/").unwrap_err();
            assert!(told.contains(why) && told.contains("Update it"));
            assert!(fake.loaded.borrow().is_empty(), "{why}");
        }
        let fake = page(Ok(()));
        open(&fake, "https://pond.example/").unwrap();
        assert_eq!(*fake.loaded.borrow(), [true], "guarded before it loaded, and the link was cancelled");
    }

    #[test]
    #[ignore = "needs WebView2 and an interactive desktop; scripts/check.ps1 runs it"]
    fn crash_dumps_stay_in_the_profile() {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment11;
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        use windows::core::{Interface, PWSTR};
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let profile = std::env::temp_dir().join("gitwall-test-profile");
        let environment = environment(&profile, BROWSER).expect("WebView2 starts the profile");
        let environment = environment.cast::<ICoreWebView2Environment11>().unwrap();
        let mut dumps = PWSTR::null();
        unsafe { environment.FailureReportFolderPath(&mut dumps) }.unwrap();
        let dumps = PathBuf::from(webview2_com::take_pwstr(dumps));
        assert!(dumps.starts_with(&profile), "{}", dumps.display());
    }
}
