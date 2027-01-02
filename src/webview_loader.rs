#![cfg(windows)]

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler;
use windows::core::{s, w, Interface, HRESULT, PCWSTR};
use windows::Win32::Foundation::{ERROR_SUCCESS, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LoadLibraryW, LOAD_WITH_ALTERED_SEARCH_PATH,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    KEY_READ, REG_SZ, REG_VALUE_TYPE,
};

type CreateEnvWithOptionsFn = unsafe extern "system" fn(
    browser_executable_folder: PCWSTR,
    user_data_folder: PCWSTR,
    environment_options: *mut c_void,
    handler: *mut c_void,
) -> HRESULT;

type CreateEnvInternalFn = unsafe extern "system" fn(
    check_edge_browser: bool,
    runtime_type: i32,
    user_data_folder: PCWSTR,
    environment_options: *mut c_void,
    handler: *mut c_void,
) -> HRESULT;

/// WebView2 Evergreen Runtime + Edge browser fallback client GUIDs (in priority order).
const CLIENT_GUIDS: &[&str] = &[
    "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}", // Evergreen WebView2 Runtime
    "{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}", // Edge Stable
    "{2CD8A007-E189-409D-A2C8-9AF4EF3C72AA}", // Edge Beta
    "{0D50BFEC-CD6A-4F9A-964C-C7416E3ACB10}", // Edge Dev
    "{65C35B14-6C1D-4122-AC46-7148CC9D6497}", // Edge Canary
];

#[cfg(target_arch = "x86_64")]
const ARCH_SUBDIR: &str = "x64";
#[cfg(target_arch = "x86")]
const ARCH_SUBDIR: &str = "x86";
#[cfg(target_arch = "aarch64")]
const ARCH_SUBDIR: &str = "arm64";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Initializes a WebView2 environment without statically linking `WebView2Loader.dll`.
///
/// 1. If `WebView2Loader.dll` is already available alongside the binary or on PATH, uses its
///    official `CreateCoreWebView2EnvironmentWithOptions` entry point.
/// 2. Otherwise locates the system-installed Evergreen WebView2 Runtime (`EmbeddedBrowserWebView.dll`)
///    and invokes `CreateWebViewEnvironmentWithOptionsInternal`, keeping `deskling.exe` single-file.
pub unsafe fn create_environment(
    user_data_folder: &Path,
    handler: &ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler,
) -> Result<(), String> {
    let udf_wide = wide(&user_data_folder.to_string_lossy());
    let handler_ptr = handler.as_raw();

    if let Ok(loader) = LoadLibraryW(w!("WebView2Loader.dll")) {
        if let Some(proc) = GetProcAddress(loader, s!("CreateCoreWebView2EnvironmentWithOptions")) {
            let func: CreateEnvWithOptionsFn = std::mem::transmute(proc);
            let hr = func(
                PCWSTR::null(),
                PCWSTR(udf_wide.as_ptr()),
                std::ptr::null_mut(),
                handler_ptr,
            );
            if hr.is_ok() {
                return Ok(());
            }
        }
    }

    let dll_path = find_embedded_browser_dll().ok_or_else(|| {
        "未检测到 Microsoft Edge WebView2 运行时。\n请先安装 WebView2 Runtime 后重试（Windows 11 默认自带）。"
            .to_string()
    })?;

    let dll_wide = wide(&dll_path.to_string_lossy());
    let module: HMODULE = LoadLibraryExW(
        PCWSTR(dll_wide.as_ptr()),
        None,
        LOAD_WITH_ALTERED_SEARCH_PATH,
    )
    .map_err(|e| format!("无法加载 WebView2 运行时组件：{e}"))?;

    let proc = GetProcAddress(module, s!("CreateWebViewEnvironmentWithOptionsInternal"))
        .ok_or_else(|| "WebView2 运行时版本不兼容（缺少入口函数）。".to_string())?;
    let func: CreateEnvInternalFn = std::mem::transmute(proc);

    // check_edge_browser = true, runtime_type = 0 (Installed / Evergreen)
    let hr = func(
        true,
        0,
        PCWSTR(udf_wide.as_ptr()),
        std::ptr::null_mut(),
        handler_ptr,
    );
    hr.ok()
        .map_err(|e| format!("初始化 WebView2 环境失败：{e}"))
}

fn find_embedded_browser_dll() -> Option<PathBuf> {
    for guid in CLIENT_GUIDS {
        if let Some(path) = find_from_registry(guid) {
            return Some(path);
        }
    }
    find_from_standard_dirs()
}

fn find_from_registry(guid: &str) -> Option<PathBuf> {
    let subkeys = [
        (
            HKEY_CURRENT_USER,
            format!(r"Software\Microsoft\EdgeUpdate\ClientState\{guid}"),
        ),
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\ClientState\{guid}"),
        ),
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\ClientState\{guid}"),
        ),
    ];

    for (root, subkey) in &subkeys {
        if let Some(val) = read_reg_sz(*root, subkey, "EBWebView") {
            if let Some(dll) = resolve_dll_under(Path::new(&val)) {
                return Some(dll);
            }
        }
    }

    let client_subkeys = [
        (
            HKEY_CURRENT_USER,
            format!(r"Software\Microsoft\EdgeUpdate\Clients\{guid}"),
        ),
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{guid}"),
        ),
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{guid}"),
        ),
    ];

    for (root, subkey) in &client_subkeys {
        if let Some(loc) = read_reg_sz(*root, subkey, "location") {
            if let Some(pv) = read_reg_sz(*root, subkey, "pv") {
                if let Some(dll) = resolve_dll_under(&Path::new(&loc).join(&pv)) {
                    return Some(dll);
                }
            }
            if let Some(dll) = resolve_dll_under(Path::new(&loc)) {
                return Some(dll);
            }
        }
    }

    None
}

fn parse_version_key(path: &Path) -> Vec<u32> {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.split('.').filter_map(|p| p.parse::<u32>().ok()).collect())
        .unwrap_or_default()
}

fn find_from_standard_dirs() -> Option<PathBuf> {
    let mut bases = Vec::new();
    for env_var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Some(root) = std::env::var_os(env_var) {
            let root = PathBuf::from(root);
            bases.push(root.join("Microsoft").join("EdgeWebView").join("Application"));
            bases.push(root.join("Microsoft").join("Edge").join("Application"));
        }
    }

    for base in bases {
        let Ok(entries) = std::fs::read_dir(&base) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort_by(|a, b| parse_version_key(b).cmp(&parse_version_key(a)));
        for dir in versions {
            if let Some(dll) = resolve_dll_under(&dir) {
                return Some(dll);
            }
        }
    }
    None
}

fn resolve_dll_under(dir: &Path) -> Option<PathBuf> {
    let candidates = [
        dir.join("EBWebView")
            .join(ARCH_SUBDIR)
            .join("EmbeddedBrowserWebView.dll"),
        dir.join(ARCH_SUBDIR).join("EmbeddedBrowserWebView.dll"),
        dir.join("EmbeddedBrowserWebView.dll"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn read_reg_sz(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
    unsafe {
        let subkey_w = wide(subkey);
        let value_w = wide(value_name);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
            return None;
        }
        let mut ty = REG_VALUE_TYPE::default();
        let mut byte_len = 0u32;
        let query = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut byte_len),
        );
        if query != ERROR_SUCCESS || ty != REG_SZ || byte_len < 2 {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u16; (byte_len as usize).div_ceil(2)];
        let query = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut byte_len),
        );
        let _ = RegCloseKey(hkey);
        if query != ERROR_SUCCESS {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let text = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
}
