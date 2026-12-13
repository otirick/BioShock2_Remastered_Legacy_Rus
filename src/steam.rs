use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

type HKEY = isize;
const HKEY_CURRENT_USER: HKEY = 0x80000001u32 as isize;
const HKEY_LOCAL_MACHINE: HKEY = 0x80000002u32 as isize;
const KEY_READ: u32 = 0x20019;
const REG_SZ: u32 = 1;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        ulOptions: u32,
        samDesired: u32,
        phkResult: *mut HKEY,
    ) -> i32;
    fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        lpReserved: *mut u32,
        lpType: *mut u32,
        lpData: *mut u8,
        lpcbData: *mut u32,
    ) -> i32;
    fn RegCloseKey(hKey: HKEY) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    OsString::from(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn reg_read_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
    let mut hkey: HKEY = 0;
    let sk = to_wide(subkey);
    let vn = to_wide(value);
    unsafe {
        if RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut rtype: u32 = 0;
        let mut size: u32 = 0;
        let rc = RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            std::ptr::null_mut(),
            &mut rtype,
            std::ptr::null_mut(),
            &mut size,
        );
        if rc != 0 || rtype != REG_SZ || size < 2 {
            RegCloseKey(hkey);
            return None;
        }
        let mut buf: Vec<u16> = vec![0; (size as usize + 1) / 2];
        let rc2 = RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            std::ptr::null_mut(),
            &mut rtype,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if rc2 != 0 {
            return None;
        }
        while buf.last() == Some(&0) {
            buf.pop();
        }
        Some(OsString::from_wide(&buf).to_string_lossy().to_string())
    }
}

fn is_bioshock2_dir(p: &Path) -> bool {
    p.join("ContentBaked").join("pc").is_dir()
}

pub fn find_game_dir() -> Option<PathBuf> {
    let steam_root = reg_read_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")
        .or_else(|| {
            reg_read_string(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\WOW6432Node\Valve\Steam",
                "InstallPath",
            )
        });

    if let Some(sr) = steam_root {
        let steam = PathBuf::from(sr.replace('/', "\\"));
        let direct = steam
            .join("steamapps")
            .join("common")
            .join("BioShock 2 Remastered");
        if is_bioshock2_dir(&direct) {
            return Some(direct);
        }

        let vdf = steam.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = fs::read_to_string(&vdf) {
            for line in content.lines() {
                let t = line.trim();
                if t.to_lowercase().starts_with("\"path\"") {
                    let rest = &t[6..];
                    if let Some(q1) = rest.find('"') {
                        let after = &rest[q1 + 1..];
                        if let Some(q2) = after.find('"') {
                            let lib = after[..q2].replace("\\\\", "\\");
                            let cand = PathBuf::from(lib)
                                .join("steamapps")
                                .join("common")
                                .join("BioShock 2 Remastered");
                            if is_bioshock2_dir(&cand) {
                                return Some(cand);
                            }
                        }
                    }
                }
            }
        }
    }

    for cand in [
        r"C:\Program Files (x86)\Steam\steamapps\common\BioShock 2 Remastered",
        r"D:\SteamLibrary\steamapps\common\BioShock 2 Remastered",
        r"E:\SteamLibrary\steamapps\common\BioShock 2 Remastered",
        r"C:\Games\BioShock 2 Remastered",
        r"D:\Games\BioShock 2 Remastered",
    ] {
        let p = PathBuf::from(cand);
        if is_bioshock2_dir(&p) {
            return Some(p);
        }
    }

    None
}
