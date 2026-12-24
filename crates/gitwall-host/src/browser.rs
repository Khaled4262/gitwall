//! WebView2 set-up shared by the control panel and the wallpaper pages: browser profiles and their
//! flags, what a page may not do, and serving folders on virtual hosts.
use std::path::{Path, PathBuf};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment;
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

/// The browser profile for pages that may not use the internet, in `folder`. WebRTC sends straight
/// past the proxy, and WebView2 ignores the browser flag that would stop it, so the profile's own
/// setting keeps WebRTC to the proxy.
pub fn offline_profile(folder: PathBuf) -> PathBuf {
    let prefs = folder.join("EBWebView").join("Default");
    let _ = std::fs::create_dir_all(&prefs);
    let _ = std::fs::write(prefs.join("Preferences"), r#"{"webrtc":{"ip_handling_policy":"disable_non_proxied_udp"}}"#);
    folder
}

/// A WebView2 environment for the browser profile in `folder`, started with the browser flags
/// `args`, as wry would make it except that WebView2 keeps its crash dumps in the profile, which
/// gitwall empties at every start, instead of sending them to Microsoft: a dump holds what the page
/// had in memory.
pub fn environment(folder: &Path, args: &str) -> Option<ICoreWebView2Environment> {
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
    unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &created) }.ok()?;
    webview2_com::wait_with_pump(rx).ok().flatten()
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

/// What `guarded` can't set before the page exists: links to other apps (`mailto:`, `ms-settings:`
/// and the like) open nothing, and SmartScreen checks no address with Microsoft, as wry's browser
/// flags also make sure.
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
    let handler = webview2_com::LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
        if let Some(args) = args {
            unsafe { args.SetCancel(true)? };
        }
        Ok(())
    }));
    let mut token = 0;
    if let Ok(view) = view.webview().cast::<ICoreWebView2_18>() {
        let _ = unsafe { view.add_LaunchingExternalUriScheme(&handler, &mut token) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
