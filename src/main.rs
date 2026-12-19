#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case)]

mod patcher;
mod steam;

use std::env;
use std::ffi::{c_void, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::thread;

type HWND = isize;
type HINSTANCE = isize;
type HMENU = isize;
type HFONT = isize;
type HBRUSH = isize;
type HDC = isize;
type HICON = isize;
type HCURSOR = isize;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type ATOM = u16;
type BOOL = i32;

const WS_OVERLAPPED: u32 = 0x00000000;
const WS_CAPTION: u32 = 0x00C00000;
const WS_SYSMENU: u32 = 0x00080000;
const WS_MINIMIZEBOX: u32 = 0x00020000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_CHILD: u32 = 0x40000000;
const WS_TABSTOP: u32 = 0x00010000;
const WS_VSCROLL: u32 = 0x00200000;
const WS_GROUP: u32 = 0x00020000;
const WS_EX_CLIENTEDGE: u32 = 0x00000200;

const BS_PUSHBUTTON: u32 = 0x00000000;
const BS_DEFPUSHBUTTON: u32 = 0x00000001;
const BS_AUTOCHECKBOX: u32 = 0x00000003;
const BS_GROUPBOX: u32 = 0x00000007;

const ES_LEFT: u32 = 0x0000;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOHSCROLL: u32 = 0x0080;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_READONLY: u32 = 0x0800;

const SS_LEFT: u32 = 0x0000;

const WM_DESTROY: u32 = 0x0002;
const WM_SETFONT: u32 = 0x0030;
const WM_COMMAND: u32 = 0x0111;
const WM_APP: u32 = 0x8000;
const WM_APP_PROGRESS: u32 = WM_APP + 1;
const WM_APP_DONE: u32 = WM_APP + 2;

const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;

const PBM_SETRANGE32: u32 = 0x0406;
const PBM_SETPOS: u32 = 0x0402;
const EM_SETSEL: u32 = 0x00B1;
const EM_REPLACESEL: u32 = 0x00C2;

const COLOR_BTNFACE: isize = 15;
const IDC_ARROW: usize = 32512;
const IDI_APPLICATION: usize = 32512;
const SW_SHOW: i32 = 5;
const LOGPIXELSY: i32 = 90;
const DEFAULT_CHARSET: u32 = 1;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const ICC_PROGRESS_CLASS: u32 = 0x00000020;
const ICC_STANDARD_CLASSES: u32 = 0x00004000;

const MB_OK: u32 = 0x00000000;
const MB_YESNO: u32 = 0x00000004;
const MB_ICONERROR: u32 = 0x00000010;
const MB_ICONQUESTION: u32 = 0x00000020;
const MB_ICONINFORMATION: u32 = 0x00000040;
const IDYES: i32 = 6;

const BIF_RETURNONLYFSDIRS: u32 = 0x00000001;
const BIF_NEWDIALOGSTYLE: u32 = 0x00000040;

const ID_EDIT_PATH: isize = 101;
const ID_BTN_BROWSE: isize = 102;
const ID_CHK_TEXT: isize = 103;
const ID_CHK_VOICE: isize = 104;
const ID_CHK_BACKUP: isize = 105;
const ID_EDIT_CREDITS: isize = 106;
const ID_PROGRESS: isize = 107;
const ID_EDIT_LOG: isize = 108;
const ID_BTN_INSTALL: isize = 109;
const ID_BTN_UNINSTALL: isize = 110;
const ID_CHK_LORE: isize = 111;

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: u32,
    style: u32,
    lpfnWndProc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
    hIconSm: HICON,
}

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wParam: WPARAM,
    lParam: LPARAM,
    time: u32,
    pt: POINT,
}

#[repr(C)]
struct INITCOMMONCONTROLSEX {
    dwSize: u32,
    dwICC: u32,
}

#[repr(C)]
struct BROWSEINFOW {
    hwndOwner: HWND,
    pidlRoot: *const c_void,
    pszDisplayName: *mut u16,
    lpszTitle: *const u16,
    ulFlags: u32,
    lpfn: *const c_void,
    lParam: LPARAM,
    iImage: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpWndClass: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *const c_void,
    ) -> HWND;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn IsDialogMessageW(hDlg: HWND, lpMsg: *const MSG) -> BOOL;
    fn DefWindowProcW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn SendMessageW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn PostMessageW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn LoadIconW(hInstance: HINSTANCE, lpIconName: *const u16) -> HICON;
    fn GetDlgItem(hDlg: HWND, nIDDlgItem: i32) -> HWND;
    fn GetWindowTextLengthW(hWnd: HWND) -> i32;
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn SetWindowTextW(hWnd: HWND, lpString: *const u16) -> BOOL;
    fn EnableWindow(hWnd: HWND, bEnable: BOOL) -> BOOL;
    fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: u32,
        bUnderline: u32,
        bStrikeOut: u32,
        iCharSet: u32,
        iOutPrecision: u32,
        iClipPrecision: u32,
        iQuality: u32,
        iPitchAndFamily: u32,
        pszFaceName: *const u16,
    ) -> HFONT;
    fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
}

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(picce: *const INITCOMMONCONTROLSEX) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn SHBrowseForFolderW(lpbi: *mut BROWSEINFOW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *const c_void, pszPath: *mut u16) -> BOOL;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pvReserved: *mut c_void, dwCoInit: u32) -> i32;
    fn CoTaskMemFree(pv: *mut c_void);
}

fn to_wide(s: &str) -> Vec<u16> {
    OsString::from(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn get_window_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
        while buf.last() == Some(&0) {
            buf.pop();
        }
        OsString::from_wide(&buf).to_string_lossy().to_string()
    }
}

fn set_window_text(hwnd: HWND, s: &str) {
    let w = to_wide(s);
    unsafe {
        SetWindowTextW(hwnd, w.as_ptr());
    }
}

fn append_log(hwnd: HWND, line: &str) {
    unsafe {
        let log_ctl = GetDlgItem(hwnd, ID_EDIT_LOG as i32);
        let len = GetWindowTextLengthW(log_ctl) as usize;
        SendMessageW(log_ctl, EM_SETSEL, len, len as isize);
        let text = to_wide(&format!("{}\r\n", line));
        SendMessageW(log_ctl, EM_REPLACESEL, 0, text.as_ptr() as isize);
    }
}

fn browse_folder(owner: HWND, title: &str) -> Option<String> {
    let mut display = vec![0u16; 260];
    let title_w = to_wide(title);
    let mut bi = BROWSEINFOW {
        hwndOwner: owner,
        pidlRoot: null(),
        pszDisplayName: display.as_mut_ptr(),
        lpszTitle: title_w.as_ptr(),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: null(),
        lParam: 0,
        iImage: 0,
    };
    unsafe {
        let pidl = SHBrowseForFolderW(&mut bi);
        if pidl.is_null() {
            return None;
        }
        let mut path_buf = vec![0u16; 1024];
        let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
        CoTaskMemFree(pidl);
        if ok == 0 {
            return None;
        }
        let end = path_buf.iter().position(|&c| c == 0).unwrap_or(path_buf.len());
        Some(OsString::from_wide(&path_buf[..end]).to_string_lossy().to_string())
    }
}

fn msgbox(owner: HWND, text: &str, title: &str, flags: u32) -> i32 {
    let tw = to_wide(text);
    let cap = to_wide(title);
    unsafe { MessageBoxW(owner, tw.as_ptr(), cap.as_ptr(), flags) }
}

struct SharedState {
    data_dir: PathBuf,
    has_text: bool,
    has_lore: bool,
    has_voice: bool,
    busy: bool,
    pending_logs: Vec<(u32, String)>,
    done_result: Option<Result<String, String>>,
}

static STATE: std::sync::OnceLock<Arc<Mutex<SharedState>>> = std::sync::OnceLock::new();

fn set_controls_enabled(hwnd: HWND, enabled: bool) {
    let st = STATE.get().unwrap().lock().unwrap();
    let e = if enabled { 1 } else { 0 };
    unsafe {
        let text_checked =
            SendMessageW(GetDlgItem(hwnd, ID_CHK_TEXT as i32), BM_GETCHECK, 0, 0) as usize
                == BST_CHECKED;
        EnableWindow(GetDlgItem(hwnd, ID_EDIT_PATH as i32), e);
        EnableWindow(GetDlgItem(hwnd, ID_BTN_BROWSE as i32), e);
        EnableWindow(
            GetDlgItem(hwnd, ID_CHK_TEXT as i32),
            if enabled && st.has_text { 1 } else { 0 },
        );
        EnableWindow(
            GetDlgItem(hwnd, ID_CHK_LORE as i32),
            if enabled && st.has_text && st.has_lore && text_checked {
                1
            } else {
                0
            },
        );
        EnableWindow(
            GetDlgItem(hwnd, ID_CHK_VOICE as i32),
            if enabled && st.has_voice { 1 } else { 0 },
        );
        EnableWindow(GetDlgItem(hwnd, ID_CHK_BACKUP as i32), e);
        EnableWindow(GetDlgItem(hwnd, ID_BTN_INSTALL as i32), e);
        EnableWindow(GetDlgItem(hwnd, ID_BTN_UNINSTALL as i32), e);
    }
}

fn find_data_dir() -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [dir.join("data"), dir.join("assets"), dir.to_path_buf()] {
                if cand.join("text").is_dir() || cand.join("voice").is_dir() {
                    return cand;
                }
            }
        }
    }
    PathBuf::from("data")
}

fn start_install(hwnd: HWND) {
    let game_str = get_window_text(unsafe { GetDlgItem(hwnd, ID_EDIT_PATH as i32) });
    let game_dir = PathBuf::from(game_str.trim());
    if !game_dir.join("ContentBaked").join("pc").is_dir() {
        msgbox(
            hwnd,
            "В выбранной папке не найдена директория ContentBaked\\pc.\nУкажите корневую папку игры BioShock 2 Remastered.",
            "Неверная папка игры",
            MB_OK | MB_ICONERROR,
        );
        return;
    }

    let install_text = unsafe {
        SendMessageW(GetDlgItem(hwnd, ID_CHK_TEXT as i32), BM_GETCHECK, 0, 0) as usize
            == BST_CHECKED
    };
    let install_lore_ru = install_text
        && unsafe {
            SendMessageW(GetDlgItem(hwnd, ID_CHK_LORE as i32), BM_GETCHECK, 0, 0) as usize
                == BST_CHECKED
        };
    let install_voice = unsafe {
        SendMessageW(GetDlgItem(hwnd, ID_CHK_VOICE as i32), BM_GETCHECK, 0, 0) as usize
            == BST_CHECKED
    };
    let create_backup = unsafe {
        SendMessageW(GetDlgItem(hwnd, ID_CHK_BACKUP as i32), BM_GETCHECK, 0, 0) as usize
            == BST_CHECKED
    };

    if !install_text && !install_voice {
        msgbox(
            hwnd,
            "Выберите хотя бы один компонент для установки (текст или озвучку).",
            "Компоненты не выбраны",
            MB_OK | MB_ICONERROR,
        );
        return;
    }

    let data_dir = {
        let mut st = STATE.get().unwrap().lock().unwrap();
        if st.busy {
            return;
        }
        st.busy = true;
        st.pending_logs.clear();
        st.done_result = None;
        st.data_dir.clone()
    };

    set_controls_enabled(hwnd, false);
    set_window_text(unsafe { GetDlgItem(hwnd, ID_EDIT_LOG as i32) }, "");
    unsafe {
        SendMessageW(GetDlgItem(hwnd, ID_PROGRESS as i32), PBM_SETPOS, 0, 0);
    }

    let opts = patcher::InstallOptions {
        game_dir,
        data_dir,
        install_text,
        install_lore_ru,
        install_voice,
        create_backup,
    };

    let state = STATE.get().unwrap().clone();
    thread::spawn(move || {
        let st_prog = state.clone();
        let res = patcher::run_install(&opts, |pct, msg| {
            {
                let mut s = st_prog.lock().unwrap();
                s.pending_logs.push((pct, msg.to_string()));
            }
            unsafe {
                PostMessageW(hwnd, WM_APP_PROGRESS, 0, 0);
            }
        });
        {
            let mut s = state.lock().unwrap();
            s.done_result = Some(res.map(|_| "Русификатор успешно установлен!".to_string()));
        }
        unsafe {
            PostMessageW(hwnd, WM_APP_DONE, 0, 0);
        }
    });
}

fn start_uninstall(hwnd: HWND) {
    let game_str = get_window_text(unsafe { GetDlgItem(hwnd, ID_EDIT_PATH as i32) });
    let game_dir = PathBuf::from(game_str.trim());
    if !game_dir.join(patcher::BACKUP_REL).exists() {
        msgbox(
            hwnd,
            "В выбранной папке игры не найдена резервная копия (Install_Rus_Legacy\\Backup).\nЕсли нужно вернуть оригинальные файлы без бэкапа — выполните проверку целостности файлов в Steam.",
            "Резервная копия не найдена",
            MB_OK | MB_ICONINFORMATION,
        );
        return;
    }

    if msgbox(
        hwnd,
        "Восстановить оригинальные английские файлы из резервной копии и удалить русификатор?",
        "Подтверждение отката",
        MB_YESNO | MB_ICONQUESTION,
    ) != IDYES
    {
        return;
    }

    {
        let mut st = STATE.get().unwrap().lock().unwrap();
        if st.busy {
            return;
        }
        st.busy = true;
        st.pending_logs.clear();
        st.done_result = None;
    }

    set_controls_enabled(hwnd, false);
    set_window_text(unsafe { GetDlgItem(hwnd, ID_EDIT_LOG as i32) }, "");
    unsafe {
        SendMessageW(GetDlgItem(hwnd, ID_PROGRESS as i32), PBM_SETPOS, 0, 0);
    }

    let state = STATE.get().unwrap().clone();
    thread::spawn(move || {
        let st_prog = state.clone();
        let res = patcher::run_uninstall(&game_dir, |pct, msg| {
            {
                let mut s = st_prog.lock().unwrap();
                s.pending_logs.push((pct, msg.to_string()));
            }
            unsafe {
                PostMessageW(hwnd, WM_APP_PROGRESS, 0, 0);
            }
        });
        {
            let mut s = state.lock().unwrap();
            s.done_result = Some(res.map(|n| {
                format!(
                    "Откат успешно выполнен! Восстановлено файлов: {}.",
                    n
                )
            }));
        }
        unsafe {
            PostMessageW(hwnd, WM_APP_DONE, 0, 0);
        }
    });
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as isize;
            if id == ID_BTN_BROWSE {
                if let Some(dir) =
                    browse_folder(hwnd, "Выберите папку с игрой BioShock 2 Remastered")
                {
                    set_window_text(GetDlgItem(hwnd, ID_EDIT_PATH as i32), &dir);
                }
                return 0;
            } else if id == ID_CHK_TEXT {
                let st = STATE.get().unwrap().lock().unwrap();
                let text_checked =
                    SendMessageW(GetDlgItem(hwnd, ID_CHK_TEXT as i32), BM_GETCHECK, 0, 0) as usize
                        == BST_CHECKED;
                EnableWindow(
                    GetDlgItem(hwnd, ID_CHK_LORE as i32),
                    if text_checked && st.has_lore { 1 } else { 0 },
                );
                return 0;
            } else if id == ID_BTN_INSTALL {
                start_install(hwnd);
                return 0;
            } else if id == ID_BTN_UNINSTALL {
                start_uninstall(hwnd);
                return 0;
            }
        }
        WM_APP_PROGRESS => {
            let batch: Vec<(u32, String)> = {
                let mut st = STATE.get().unwrap().lock().unwrap();
                std::mem::take(&mut st.pending_logs)
            };
            let pb = GetDlgItem(hwnd, ID_PROGRESS as i32);
            for (pct, line) in batch {
                SendMessageW(pb, PBM_SETPOS, pct as usize, 0);
                append_log(hwnd, &line);
            }
            return 0;
        }
        WM_APP_DONE => {
            let (batch, res) = {
                let mut st = STATE.get().unwrap().lock().unwrap();
                st.busy = false;
                (std::mem::take(&mut st.pending_logs), st.done_result.take())
            };
            let pb = GetDlgItem(hwnd, ID_PROGRESS as i32);
            for (pct, line) in batch {
                SendMessageW(pb, PBM_SETPOS, pct as usize, 0);
                append_log(hwnd, &line);
            }
            set_controls_enabled(hwnd, true);
            if let Some(r) = res {
                match r {
                    Ok(ok_msg) => {
                        SendMessageW(pb, PBM_SETPOS, 100, 0);
                        msgbox(hwnd, &ok_msg, "Готово", MB_OK | MB_ICONINFORMATION);
                    }
                    Err(err_msg) => {
                        append_log(hwnd, &format!("ОШИБКА: {}", err_msg));
                        msgbox(hwnd, &err_msg, "Ошибка", MB_OK | MB_ICONERROR);
                    }
                }
            }
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn run_cli(args: &[String]) -> i32 {
    if args[1] == "--install" && args.len() >= 3 {
        let game_dir = PathBuf::from(&args[2]);
        let mut data_dir = find_data_dir();
        let mut install_text = true;
        let mut install_lore_ru = true;
        let mut install_voice = true;
        let mut create_backup = true;
        let mut i = 3;
        while i < args.len() {
            match args[i].as_str() {
                "--data" if i + 1 < args.len() => {
                    data_dir = PathBuf::from(&args[i + 1]);
                    i += 2;
                }
                "--no-text" => {
                    install_text = false;
                    i += 1;
                }
                "--no-lore-ru" => {
                    install_lore_ru = false;
                    i += 1;
                }
                "--no-voice" => {
                    install_voice = false;
                    i += 1;
                }
                "--no-backup" => {
                    create_backup = false;
                    i += 1;
                }
                _ => i += 1,
            }
        }
        let opts = patcher::InstallOptions {
            game_dir,
            data_dir,
            install_text,
            install_lore_ru,
            install_voice,
            create_backup,
        };
        match patcher::run_install(&opts, |pct, msg| {
            println!("[{:3}%] {}", pct, msg);
        }) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("ERROR: {}", e);
                1
            }
        }
    } else if args[1] == "--uninstall" && args.len() >= 3 {
        let game_dir = PathBuf::from(&args[2]);
        match patcher::run_uninstall(&game_dir, |pct, msg| {
            println!("[{:3}%] {}", pct, msg);
        }) {
            Ok(_) => 0,
            Err(e) => {
                eprintln!("ERROR: {}", e);
                1
            }
        }
    } else {
        eprintln!("Usage: bs2_rus_installer [--install <game_dir> [--data <dir>] [--no-text] [--no-voice] [--no-backup] | --uninstall <game_dir>]");
        2
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 {
        std::process::exit(run_cli(&args));
    }

    let data_dir = find_data_dir();
    let has_text = data_dir
        .join("text")
        .join("ContentBaked")
        .join("pc")
        .join("Localizedint.lbf")
        .is_file();
    let has_lore = data_dir
        .join("text")
        .join("ContentBaked")
        .join("pc")
        .join("Localizedint_lore_ru.lbf")
        .is_file();
    let has_voice = data_dir
        .join("voice")
        .join("ContentBaked")
        .join("pc")
        .join("Sounds_Windows")
        .join("LocalizedPrefixMap.pmp")
        .is_file();

    let _ = STATE.set(Arc::new(Mutex::new(SharedState {
        data_dir: data_dir.clone(),
        has_text,
        has_lore,
        has_voice,
        busy: false,
        pending_logs: Vec::new(),
        done_result: None,
    })));

    unsafe {
        CoInitializeEx(null_mut(), 0x2);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_PROGRESS_CLASS | ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let hinst = GetModuleHandleW(null());
        let app_icon = {
            let ic = LoadIconW(hinst, 1 as *const u16);
            if ic != 0 {
                ic
            } else {
                LoadIconW(0, IDI_APPLICATION as *const u16)
            }
        };
        let cls_name = to_wide("BS2RusInstallerWnd");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: wnd_proc,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: app_icon,
            hCursor: LoadCursorW(0, IDC_ARROW as *const u16),
            hbrBackground: COLOR_BTNFACE + 1,
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: app_icon,
        };
        RegisterClassExW(&wc);

        let screen_dc = GetDC(0);
        let dpi = GetDeviceCaps(screen_dc, LOGPIXELSY).max(96);
        ReleaseDC(0, screen_dc);
        let s = |v: i32| (v * dpi + 48) / 96;

        let win_w = s(640);
        let win_h = s(634);
        let scr_w = GetSystemMetrics(0);
        let scr_h = GetSystemMetrics(1);
        let win_x = (scr_w - win_w) / 2;
        let win_y = (scr_h - win_h) / 2;

        let title = to_wide("BioShock 2 Remastered / Legacy Edition — Русификатор");
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            win_x,
            win_y,
            win_w,
            win_h,
            0,
            0,
            hinst,
            null(),
        );

        let font_face = to_wide("Segoe UI");
        let font_norm = CreateFontW(
            -s(13), 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 0, 0, font_face.as_ptr(),
        );
        let font_bold = CreateFontW(
            -s(15), 0, 0, 0, FW_SEMIBOLD, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 0, 0, font_face.as_ptr(),
        );

        let make_ctrl = |ex: u32, cls: &str, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: isize, fnt: HFONT| -> HWND {
            let cw = to_wide(cls);
            let tw = to_wide(text);
            let c = CreateWindowExW(
                ex,
                cw.as_ptr(),
                tw.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                s(x),
                s(y),
                s(w),
                s(h),
                hwnd,
                id,
                hinst,
                null(),
            );
            SendMessageW(c, WM_SETFONT, fnt as usize, 1);
            c
        };

        // Header
        make_ctrl(0, "STATIC", "Русификатор для BioShock 2 Remastered / Legacy Edition", SS_LEFT, 16, 12, 592, 22, 0, font_bold);

        // Game directory
        make_ctrl(0, "STATIC", "Папка с игрой:", SS_LEFT, 16, 42, 140, 18, 0, font_norm);
        let default_dir = steam::find_game_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| r"C:\Program Files (x86)\Steam\steamapps\common\BioShock 2 Remastered".to_string());
        make_ctrl(WS_EX_CLIENTEDGE, "EDIT", &default_dir, ES_LEFT | ES_AUTOHSCROLL | WS_TABSTOP, 16, 62, 496, 24, ID_EDIT_PATH, font_norm);
        make_ctrl(0, "BUTTON", "Обзор...", BS_PUSHBUTTON | WS_TABSTOP, 520, 61, 88, 26, ID_BTN_BROWSE, font_norm);

        // Components Group
        make_ctrl(0, "BUTTON", "Компоненты установки", BS_GROUPBOX | WS_GROUP, 16, 98, 592, 122, 0, font_norm);
        let chk_text = make_ctrl(0, "BUTTON", "Перевод текста и интерфейса", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 120, 560, 20, ID_CHK_TEXT, font_norm);
        let chk_lore = make_ctrl(0, "BUTTON", "Перевод новых дневников и газет (Legacy Edition)", BS_AUTOCHECKBOX | WS_TABSTOP, 50, 144, 540, 20, ID_CHK_LORE, font_norm);
        let chk_voice = make_ctrl(0, "BUTTON", "Русская озвучка и видеоролики", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 168, 560, 20, ID_CHK_VOICE, font_norm);
        let chk_bak = make_ctrl(0, "BUTTON", "Создать резервную копию (для полного отката)", BS_AUTOCHECKBOX | WS_TABSTOP, 30, 192, 560, 20, ID_CHK_BACKUP, font_norm);

        if has_text {
            SendMessageW(chk_text, BM_SETCHECK, BST_CHECKED, 0);
        } else {
            EnableWindow(chk_text, 0);
        }
        if has_text && has_lore {
            SendMessageW(chk_lore, BM_SETCHECK, BST_CHECKED, 0);
        } else {
            EnableWindow(chk_lore, 0);
        }
        if has_voice {
            SendMessageW(chk_voice, BM_SETCHECK, BST_CHECKED, 0);
        } else {
            EnableWindow(chk_voice, 0);
        }
        SendMessageW(chk_bak, BM_SETCHECK, BST_CHECKED, 0);

        // Credits & Info Group
        make_ctrl(0, "BUTTON", "Авторы и информация", BS_GROUPBOX, 16, 230, 592, 206, 0, font_norm);
        let credits = concat!(
            "ПЕРЕВОД ТЕКСТА И ИНТЕРФЕЙСА (версия 1.21):\r\n",
            "  • Команда: ZoG Forum Team (zoneofgames.ru)\r\n",
            "  • Авторы адаптации: krauser_alyssa, MImoProxodil, nanatsuno, Oldboroda, rsempulz, Spickard, StiGMaT, teonar, Ximer13, Xomikadze, alexxx744 (на базе перевода 1С)\r\n",
            "\r\n",
            "РУССКАЯ ОЗВУЧКА И ВИДЕОРОЛИКИ:\r\n",
            "  • Оригинальный дубляж: 1С (2010)\r\n",
            "  • Техническая адаптация под BioShock 2 Remastered: Siberian GRemlin (Siberian-Studio.RU)\r\n",
            "\r\n",
            "ИСПРАВЛЕНИЯ ДЛЯ BIOSHOCK 2: LEGACY EDITION (2026):\r\n",
            "  • Очистка кэша fonts.swf.gsc с полным сохранением интерфейса Legacy Edition (вкладка «Материалы», скины, настройки).\r\n",
            "  • Адаптация шрифтов легенды на всех картах (maps*.swf) для корректного отображения без разрывов слов.\r\n",
            "  • Перевод нового контента главного меню, настроек, наград, скинов и учётной записи 2K (Legacy Edition).\r\n",
            "  • Опциональный русский перевод 15 новых дневников, газет и раздела «Материалы» Legacy Edition.\r\n",
            "  • Умное слияние LocalizedPrefixMap.pmp: русская озвучка основной игры без поломки индексов DLC (Minerva's Den и др.) и без перезаписи при установке только текста.\r\n",
            "  • Патчинг только русской дорожки (track 0) в 38 роликах BinkMovies\\*.bik без перезаписи видеопотока.\r\n",
            "\r\n",
            "СОВЕТ: устанавливайте на чистые файлы игры (после старых русификаторов сначала выполните проверку целостности в Steam). Для отката нажмите «Удалить (откат)»."
        );
        make_ctrl(
            WS_EX_CLIENTEDGE,
            "EDIT",
            credits,
            ES_LEFT | ES_MULTILINE | ES_READONLY | WS_VSCROLL,
            28,
            250,
            568,
            174,
            ID_EDIT_CREDITS,
            font_norm,
        );

        // Progress + Log
        let pb = make_ctrl(0, "msctls_progress32", "", 0, 16, 446, 592, 18, ID_PROGRESS, font_norm);
        SendMessageW(pb, PBM_SETRANGE32, 0, 100);

        let init_log = if !has_text && !has_voice {
            format!("Внимание: рядом с установщиком не найдена папка data\\ ({}).", data_dir.display())
        } else {
            "Готов к установке. Выберите компоненты и нажмите «Установить».".to_string()
        };
        make_ctrl(
            WS_EX_CLIENTEDGE,
            "EDIT",
            &init_log,
            ES_LEFT | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY | WS_VSCROLL,
            16,
            472,
            592,
            72,
            ID_EDIT_LOG,
            font_norm,
        );

        // Action Buttons
        make_ctrl(0, "BUTTON", "Установить", BS_DEFPUSHBUTTON | WS_TABSTOP, 352, 554, 124, 30, ID_BTN_INSTALL, font_norm);
        make_ctrl(0, "BUTTON", "Удалить (откат)", BS_PUSHBUTTON | WS_TABSTOP, 484, 554, 124, 30, ID_BTN_UNINSTALL, font_norm);

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
