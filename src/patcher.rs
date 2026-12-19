use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const BACKUP_REL: &str = r"Install_Rus_Legacy\Backup";

pub const TEXT_SWFS: &[&str] = &[
    "fonts.swf",
];

pub const FSB_NAMES: &[&str] = &[
    "Bio2_DX_01-PRE_SPC_Stream.fsb",
    "Bio2_DX_01_02_03_ALL_Stream.fsb",
    "Bio2_DX_02-WEL_SPC_Stream.fsb",
    "Bio2_DX_03-EDU_SPC_Stream.fsb",
    "Bio2_DX_04-GTO_SPC_Stream.fsb",
    "Bio2_DX_04_05_06_ALL_Stream.fsb",
    "Bio2_DX_05-RED_SPC_Stream.fsb",
    "Bio2_DX_06-GAL_SPC_Stream.fsb",
    "Bio2_DX_07-ABY_SPC_Stream.fsb",
    "Bio2_DX_07_08_09_ALL_Stream.fsb",
    "Bio2_DX_08-EDN_SPC_Stream.fsb",
    "Bio2_DX_09-GUL_SPC_Stream.fsb",
    "Bio2_DX_BabyJane.fsb",
    "Bio2_DX_BabyJane_Stream.fsb",
    "Bio2_DX_BigSisUnhealmeted.fsb",
    "Bio2_DX_Breadwinner.fsb",
    "Bio2_DX_Breadwinner_Stream.fsb",
    "Bio2_DX_Brute.fsb",
    "Bio2_DX_Brute_Stream.fsb",
    "Bio2_DX_Common_SPC_Stream.fsb",
    "Bio2_DX_Crawler.fsb",
    "Bio2_DX_Crawler_Stream.fsb",
    "Bio2_DX_Doctor.fsb",
    "Bio2_DX_Doctor_Stream.fsb",
    "Bio2_DX_Ducky.fsb",
    "Bio2_DX_Ducky_Stream.fsb",
    "Bio2_DX_Gatherers.fsb",
    "Bio2_DX_Gatherers_Stream.fsb",
    "Bio2_DX_GulagMinis.fsb",
    "Bio2_DX_LadySmith.fsb",
    "Bio2_DX_LadySmith_Stream.fsb",
    "Bio2_DX_RedlightMinis.fsb",
    "Bio2_DX_Toasty.fsb",
    "Bio2_DX_Toasty_Stream.fsb",
];

pub struct InstallOptions {
    pub game_dir: PathBuf,
    pub data_dir: PathBuf,
    pub install_text: bool,
    pub install_lore_ru: bool,
    pub install_voice: bool,
    pub create_backup: bool,
}

fn read_u16_le(b: &[u8], off: usize) -> Result<u16, String> {
    if off + 2 > b.len() {
        return Err(format!("EOF reading u16 at 0x{:x}", off));
    }
    Ok(u16::from_le_bytes([b[off], b[off + 1]]))
}

fn read_u32_le(b: &[u8], off: usize) -> Result<u32, String> {
    if off + 4 > b.len() {
        return Err(format!("EOF reading u32 at 0x{:x}", off));
    }
    Ok(u32::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
    ]))
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".rus_tmp");
    let tmp_path = PathBuf::from(tmp);
    {
        let mut f = fs::File::create(&tmp_path)
            .map_err(|e| format!("Ошибка создания {}: {}", tmp_path.display(), e))?;
        f.write_all(data)
            .map_err(|e| format!("Ошибка записи {}: {}", tmp_path.display(), e))?;
        f.sync_all()
            .map_err(|e| format!("Ошибка синхронизации {}: {}", tmp_path.display(), e))?;
    }
    if path.exists() {
        let mut old = path.as_os_str().to_os_string();
        old.push(".rus_old");
        let old_path = PathBuf::from(old);
        let _ = fs::remove_file(&old_path);
        fs::rename(path, &old_path)
            .map_err(|e| format!("Ошибка переименования {}: {}", path.display(), e))?;
        if let Err(e) = fs::rename(&tmp_path, path) {
            let _ = fs::rename(&old_path, path);
            return Err(format!("Ошибка замены {}: {}", path.display(), e));
        }
        let _ = fs::remove_file(&old_path);
    } else {
        fs::rename(&tmp_path, path)
            .map_err(|e| format!("Ошибка переименования {}: {}", path.display(), e))?;
    }
    Ok(())
}

fn backup_file_if_missing(src: &Path, dst: &Path) -> Result<(), String> {
    if src.exists() && !dst.exists() {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Ошибка создания папки {}: {}", parent.display(), e))?;
        }
        fs::copy(src, dst)
            .map_err(|e| format!("Ошибка резервного копирования {}: {}", src.display(), e))?;
    }
    Ok(())
}

#[derive(Clone)]
struct PmpEntry {
    name: String,
    u1: u32,
    u2: u32,
    u3: u32,
    pairs: Vec<(u32, u32)>,
}

fn parse_pmp(d: &[u8]) -> Result<Vec<PmpEntry>, String> {
    let mut off = 0usize;
    let mut out = Vec::new();
    while off < d.len() {
        let slen = read_u32_le(d, off)? as usize;
        off += 4;
        if off + slen + 16 > d.len() {
            return Err("Некорректный формат LocalizedPrefixMap.pmp".into());
        }
        let name = std::str::from_utf8(&d[off..off + slen])
            .map_err(|e| e.to_string())?
            .to_string();
        off += slen;
        let u1 = read_u32_le(d, off)?;
        let u2 = read_u32_le(d, off + 4)?;
        let u3 = read_u32_le(d, off + 8)?;
        let cnt = read_u32_le(d, off + 12)? as usize;
        off += 16;
        if off + cnt * 8 > d.len() {
            return Err("Некорректный список пар в LocalizedPrefixMap.pmp".into());
        }
        let mut pairs = Vec::with_capacity(cnt);
        for i in 0..cnt {
            let k = read_u32_le(d, off + i * 8)?;
            let v = read_u32_le(d, off + i * 8 + 4)?;
            pairs.push((k, v));
        }
        off += cnt * 8;
        out.push(PmpEntry {
            name,
            u1,
            u2,
            u3,
            pairs,
        });
    }
    Ok(out)
}

fn serialize_pmp(entries: &[PmpEntry]) -> Vec<u8> {
    let mut out = Vec::with_capacity(entries.len() * 64);
    for e in entries {
        let nb = e.name.as_bytes();
        out.extend_from_slice(&(nb.len() as u32).to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(&e.u1.to_le_bytes());
        out.extend_from_slice(&e.u2.to_le_bytes());
        out.extend_from_slice(&e.u3.to_le_bytes());
        out.extend_from_slice(&(e.pairs.len() as u32).to_le_bytes());
        for &(k, v) in &e.pairs {
            out.extend_from_slice(&k.to_le_bytes());
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

/// The 34 banks whose FSB files are replaced by Russian voiceover.
/// All other banks (Minerva's Den DLC, Protector Trials DLC, SFX) stay vanilla!
fn is_russian_bank(u1: u32, u2: u32) -> bool {
    (u1 == 0 && (u2 <= 15 || (22..=26).contains(&u2))) || (u1 == 1 && u2 <= 12)
}

fn merge_and_write_pmp(game_pmp: &Path, rus_pmp_src: &Path) -> Result<(usize, usize), String> {
    let rus_bytes =
        fs::read(rus_pmp_src).map_err(|e| format!("Чтение {}: {}", rus_pmp_src.display(), e))?;
    if !game_pmp.exists() {
        atomic_write(game_pmp, &rus_bytes)?;
        return Ok((0, 0));
    }
    let game_bytes =
        fs::read(game_pmp).map_err(|e| format!("Чтение {}: {}", game_pmp.display(), e))?;
    let game_entries = parse_pmp(&game_bytes)?;
    let rus_entries = parse_pmp(&rus_bytes)?;
    let mut rus_map: HashMap<String, PmpEntry> = HashMap::with_capacity(rus_entries.len());
    for e in rus_entries {
        rus_map.insert(e.name.clone(), e);
    }

    let mut merged = Vec::with_capacity(game_entries.len());
    let mut rus_cnt = 0usize;
    let mut kept_cnt = 0usize;

    for ge in game_entries {
        if is_russian_bank(ge.u1, ge.u2) {
            if let Some(re) = rus_map.get(&ge.name) {
                merged.push(re.clone());
                rus_cnt += 1;
            }
            // If an entry does not exist in the Russian FSB4 bank, omit it to prevent OOB lookup.
        } else {
            merged.push(ge);
            kept_cnt += 1;
        }
    }

    let out = serialize_pmp(&merged);
    atomic_write(game_pmp, &out)?;
    Ok((rus_cnt, kept_cnt))
}

fn patch_bink_dir<F>(
    bink_dir: &Path,
    pak_path: &Path,
    backup_dir: Option<&Path>,
    progress_start: u32,
    progress_end: u32,
    on_progress: &F,
) -> Result<usize, String>
where
    F: Fn(u32, &str),
{
    let pak = fs::read(pak_path).map_err(|e| format!("Чтение {}: {}", pak_path.display(), e))?;
    if pak.len() < 9 || &pak[0..5] != b"BSBK\x01" {
        return Err("Некорректный заголовок bink_audio.pak".into());
    }
    let count = read_u32_le(&pak, 5)? as usize;

    let mut dir_map: HashMap<String, PathBuf> = HashMap::new();
    for entry in fs::read_dir(bink_dir)
        .map_err(|e| format!("Ошибка чтения папки {}: {}", bink_dir.display(), e))?
    {
        if let Ok(e) = entry {
            let p = e.path();
            if p.is_file() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    dir_map.insert(name.to_lowercase(), p);
                }
            }
        }
    }

    let mut off = 9usize;
    let mut patched = 0usize;

    for idx in 0..count {
        let fn_len = read_u16_le(&pak, off)? as usize;
        off += 2;
        let fname = std::str::from_utf8(&pak[off..off + fn_len])
            .map_err(|e| e.to_string())?
            .to_string();
        off += fn_len;

        let nframes = read_u32_le(&pak, off)? as usize;
        let max_in_mem_0 = read_u32_le(&pak, off + 4)?;
        let sr_0 = read_u16_le(&pak, off + 8)?;
        let flags_0 = read_u16_le(&pak, off + 10)?;
        off += 12;

        let mut packets: Vec<&[u8]> = Vec::with_capacity(nframes);
        for _ in 0..nframes {
            let psz = read_u32_le(&pak, off)? as usize;
            off += 4;
            if off + psz > pak.len() {
                return Err("Повреждённый файл bink_audio.pak".into());
            }
            packets.push(&pak[off..off + psz]);
            off += psz;
        }

        let pct = progress_start
            + ((idx as u32) * (progress_end - progress_start)) / (count.max(1) as u32);
        let target = match dir_map.get(&fname.to_lowercase()) {
            Some(p) => p,
            None => {
                on_progress(pct, &format!("Видео {} не найдено — пропуск", fname));
                continue;
            }
        };

        let orig = fs::read(target).map_err(|e| format!("Чтение {}: {}", target.display(), e))?;
        if orig.len() < 52 {
            continue;
        }
        let magic = &orig[0..4];
        let orig_nframes = read_u32_le(&orig, 8)? as usize;
        let naudio = read_u32_le(&orig, 40)? as usize;
        let hb: usize = if &magic[0..3] == b"BIK" {
            44
        } else if &magic[0..3] == b"KB2" {
            48
        } else {
            continue;
        };

        if orig_nframes != nframes || naudio < 1 {
            on_progress(
                pct,
                &format!("Видео {} отличается по кадрам — пропуск", fname),
            );
            continue;
        }

        let ft_off = hb + 12 * naudio;
        let data_start = ft_off + (nframes + 1) * 4;
        if data_start > orig.len() {
            continue;
        }

        let mut orig_offs = Vec::with_capacity(nframes + 1);
        let mut keyframes = Vec::with_capacity(nframes + 1);
        for i in 0..=nframes {
            let raw = read_u32_le(&orig, ft_off + i * 4)?;
            keyframes.push(raw & 1);
            orig_offs.push((raw & !1) as usize);
        }
        if orig_offs[0] != data_start || orig_offs[nframes] != orig.len() {
            continue;
        }

        let mut out = Vec::with_capacity(orig.len() + 1024 * 1024);
        out.extend_from_slice(&orig[0..data_start]);

        out[hb..hb + 4].copy_from_slice(&max_in_mem_0.to_le_bytes());
        let sr_off = hb + 4 * naudio;
        out[sr_off..sr_off + 2].copy_from_slice(&sr_0.to_le_bytes());
        out[sr_off + 2..sr_off + 4].copy_from_slice(&flags_0.to_le_bytes());

        let mut new_offs = Vec::with_capacity(nframes + 1);
        let mut largest_frame = 0usize;

        for i in 0..nframes {
            let f_start = out.len();
            new_offs.push((f_start as u32) | keyframes[i]);

            let orig_pos = orig_offs[i];
            let orig_end = orig_offs[i + 1];
            let old_t0_sz = read_u32_le(&orig, orig_pos)? as usize;
            let rest_start = orig_pos + 4 + old_t0_sz;
            if rest_start > orig_end {
                return Err(format!("Ошибка кадра {} в {}", i, fname));
            }

            let pkt = packets[i];
            out.extend_from_slice(&(pkt.len() as u32).to_le_bytes());
            out.extend_from_slice(pkt);
            out.extend_from_slice(&orig[rest_start..orig_end]);

            let flen = out.len() - f_start;
            if flen > largest_frame {
                largest_frame = flen;
            }
        }
        new_offs.push((out.len() as u32) | keyframes[nframes]);

        let new_file_sz = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&new_file_sz.to_le_bytes());
        out[12..16].copy_from_slice(&(largest_frame as u32).to_le_bytes());
        for i in 0..=nframes {
            out[ft_off + i * 4..ft_off + i * 4 + 4].copy_from_slice(&new_offs[i].to_le_bytes());
        }

        if let Some(bdir) = backup_dir {
            backup_file_if_missing(target, &bdir.join(target.file_name().unwrap()))?;
        }

        atomic_write(target, &out)?;
        patched += 1;
        on_progress(pct, &format!("Видео: {} (озвучено)", fname));
    }

    Ok(patched)
}

fn patch_bs2_map_swf_bytes(data: &mut [u8]) -> Result<usize, String> {
    if data.len() < 12 || &data[0..3] != b"FWS" {
        return Ok(0);
    }
    let stage_nbits = (data[8] >> 3) as usize;
    let stage_rect_bytes = (5 + 4 * stage_nbits + 7) / 8;
    let mut pos = 8 + stage_rect_bytes + 4;
    if pos > data.len() {
        return Ok(0);
    }

    let mut patched = 0usize;

    while pos + 2 <= data.len() {
        let tc_len = read_u16_le(data, pos)?;
        let tag_code = tc_len >> 6;
        let mut tag_len = (tc_len & 0x3F) as usize;
        let mut hdr_size = 2usize;
        if tag_len == 0x3F {
            if pos + 6 > data.len() {
                break;
            }
            tag_len = read_u32_le(data, pos + 2)? as usize;
            hdr_size = 6;
        }
        let data_start = pos + hdr_size;
        let data_end = match data_start.checked_add(tag_len) {
            Some(end) if end <= data.len() => end,
            _ => break,
        };

        if tag_code == 37 && tag_len >= 5 {
            let mut fh_patch: Option<(usize, u16)> = None;
            let mut lead_patch: Option<(usize, i16)> = None;

            {
                let td = &data[data_start..data_end];
                let r_nbits = (td[2] >> 3) as usize;
                let r_bytes = (5 + 4 * r_nbits + 7) / 8;
                let mut p = 2 + r_bytes;
                if p + 2 <= td.len() {
                    let b0 = td[p];
                    let b1 = td[p + 1];
                    p += 2;
                    let has_color = (b0 & 0x04) != 0;
                    let has_maxlen = (b0 & 0x02) != 0;
                    let has_font = (b0 & 0x01) != 0;
                    let has_font_class = (b1 & 0x80) != 0;
                    let has_layout = (b1 & 0x20) != 0;

                    let mut ok = true;
                    if has_font {
                        if p + 2 <= td.len() {
                            p += 2;
                        } else {
                            ok = false;
                        }
                    }
                    if ok && has_font_class {
                        if let Some(nul) = td[p..].iter().position(|&b| b == 0) {
                            p += nul + 1;
                        } else {
                            ok = false;
                        }
                    }
                    let mut fh_off = None;
                    let mut fh = 0u16;
                    if ok && has_font {
                        if p + 2 <= td.len() {
                            fh_off = Some(p);
                            fh = u16::from_le_bytes([td[p], td[p + 1]]);
                            p += 2;
                        } else {
                            ok = false;
                        }
                    }
                    if ok && has_color {
                        p += 4;
                    }
                    if ok && has_maxlen {
                        p += 2;
                    }
                    let mut lead_off = None;
                    let mut leading = 0i16;
                    if ok && has_layout {
                        if p + 9 <= td.len() {
                            lead_off = Some(p + 7);
                            leading = i16::from_le_bytes([td[p + 7], td[p + 8]]);
                            p += 9;
                        } else {
                            ok = false;
                        }
                    }
                    if ok && p < td.len() {
                        if let Some(nul) = td[p..].iter().position(|&b| b == 0) {
                            let vl = String::from_utf8_lossy(&td[p..p + nul]).to_ascii_lowercase();
                            let is_legend = matches!(
                                vl.as_str(),
                                "healthstation"
                                    | "vendingmachine"
                                    | "genebank"
                                    | "securityshutoff"
                                    | "gatherersgarden"
                                    | "ammobandito"
                                    | "littlesister"
                                    | "vent"
                                    | "adam"
                                    | "hideyhole"
                            );
                            if is_legend {
                                if let Some(fo) = fh_off {
                                    if fh > 210 {
                                        fh_patch = Some((fo, 210));
                                    }
                                }
                                if let Some(lo) = lead_off {
                                    if leading != -40 {
                                        lead_patch = Some((lo, -40));
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mut changed = false;
            if let Some((off, new_fh)) = fh_patch {
                data[data_start + off..data_start + off + 2].copy_from_slice(&new_fh.to_le_bytes());
                changed = true;
            }
            if let Some((off, new_lead)) = lead_patch {
                data[data_start + off..data_start + off + 2]
                    .copy_from_slice(&new_lead.to_le_bytes());
                changed = true;
            }
            if changed {
                patched += 1;
            }
        }

        pos = data_end;
        if tag_code == 0 {
            break;
        }
    }

    Ok(patched)
}

fn patch_bs2_map_swfs(
    dst_fm: &Path,
    bak_fm: &Path,
    create_backup: bool,
) -> Result<usize, String> {
    let mut map_files: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(dst_fm) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    let low = name.to_ascii_lowercase();
                    if low.starts_with("maps") && low.ends_with(".swf") {
                        map_files.push((name.to_string(), p));
                    }
                }
            }
        }
    }
    map_files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut total_files = 0usize;
    for (fname, dst_swf) in map_files {
        let mut data =
            fs::read(&dst_swf).map_err(|e| format!("Чтение {}: {}", dst_swf.display(), e))?;
        let n = patch_bs2_map_swf_bytes(&mut data)?;
        if n > 0 {
            if create_backup {
                backup_file_if_missing(&dst_swf, &bak_fm.join(&fname))?;
            }
            atomic_write(&dst_swf, &data)?;
            total_files += 1;
        }
        let gsc_name = format!("{}.gsc", fname);
        let dst_gsc = dst_fm.join(&gsc_name);
        if dst_gsc.exists() {
            if create_backup {
                backup_file_if_missing(&dst_gsc, &bak_fm.join(&gsc_name))?;
            }
            fs::remove_file(&dst_gsc)
                .map_err(|e| format!("Ошибка удаления кэша {}: {}", gsc_name, e))?;
        }
    }
    Ok(total_files)
}

pub fn run_install<F>(opts: &InstallOptions, on_progress: F) -> Result<(), String>
where
    F: Fn(u32, &str),
{
    let game_pc = opts.game_dir.join("ContentBaked").join("pc");
    if !game_pc.exists() {
        return Err(format!(
            "В указанной папке не найдена директория ContentBaked\\pc:\n{}",
            opts.game_dir.display()
        ));
    }

    let bak_root = opts.game_dir.join(BACKUP_REL);
    let bak_pc = bak_root.join("ContentBaked").join("pc");

    // 1. Text & UI (0..30%)
    if opts.install_text {
        let src_pc = opts.data_dir.join("text").join("ContentBaked").join("pc");
        if !src_pc.exists() {
            return Err(format!(
                "Не найдена папка с файлами перевода текста:\n{}",
                src_pc.display()
            ));
        }

        let lore_lbf = src_pc.join("Localizedint_lore_ru.lbf");
        let use_lore_ru = opts.install_lore_ru && lore_lbf.is_file();
        let src_lbf = if use_lore_ru {
            lore_lbf
        } else {
            src_pc.join("Localizedint.lbf")
        };
        on_progress(
            2,
            if use_lore_ru {
                "Установка перевода текста + новых дневников и газет (Localizedint.lbf)..."
            } else {
                "Установка перевода текста (Localizedint.lbf, новые дневники на англ.)..."
            },
        );
        let dst_lbf = game_pc.join("Localizedint.lbf");
        if opts.create_backup {
            backup_file_if_missing(&dst_lbf, &bak_pc.join("Localizedint.lbf"))?;
        }
        fs::copy(&src_lbf, &dst_lbf)
            .map_err(|e| format!("Ошибка копирования Localizedint.lbf: {}", e))?;

        let src_fm = src_pc.join("FlashMovies");
        let dst_fm = game_pc.join("FlashMovies");
        let bak_fm = bak_pc.join("FlashMovies");

        for (idx, swf) in TEXT_SWFS.iter().enumerate() {
            let pct = 5 + ((idx as u32) * 25) / (TEXT_SWFS.len() as u32);
            on_progress(pct, &format!("Интерфейс: {}", swf));

            let dst_swf = dst_fm.join(swf);
            if opts.create_backup {
                backup_file_if_missing(&dst_swf, &bak_fm.join(swf))?;
            }
            fs::copy(src_fm.join(swf), &dst_swf)
                .map_err(|e| format!("Ошибка копирования {}: {}", swf, e))?;

            // Remove incompatible .swf.gsc cache (fixes gameswf crash on save load/maps/HUD)
            let gsc_name = format!("{}.gsc", swf);
            let dst_gsc = dst_fm.join(&gsc_name);
            if dst_gsc.exists() {
                if opts.create_backup {
                    backup_file_if_missing(&dst_gsc, &bak_fm.join(&gsc_name))?;
                }
                fs::remove_file(&dst_gsc)
                    .map_err(|e| format!("Ошибка удаления кэша {}: {}", gsc_name, e))?;
            }
        }
        on_progress(25, "Адаптация шрифтов на картах (maps*.swf)...");
        let patched_maps = patch_bs2_map_swfs(&dst_fm, &bak_fm, opts.create_backup)?;
        on_progress(
            30,
            &format!(
                "Перевод текста и шрифтов установлен (карты: {} файл., кэши .swf.gsc очищены, интерфейс Legacy Edition сохранён).",
                patched_maps
            ),
        );
    }

    // 2. Voice & Videos (30..100%)
    if opts.install_voice {
        let src_voice = opts.data_dir.join("voice");
        let src_sw = src_voice
            .join("ContentBaked")
            .join("pc")
            .join("Sounds_Windows");
        let src_pmp = src_sw.join("LocalizedPrefixMap.pmp");
        let bink_pak = src_voice.join("bink_audio.pak");

        if !src_sw.exists() || !src_pmp.exists() {
            return Err(format!(
                "Не найдены файлы озвучки в:\n{}",
                src_voice.display()
            ));
        }

        let dst_sw = game_pc.join("Sounds_Windows");
        let bak_sw = bak_pc.join("Sounds_Windows");

        for (idx, fsb) in FSB_NAMES.iter().enumerate() {
            let pct = 31 + ((idx as u32) * 35) / (FSB_NAMES.len() as u32);
            on_progress(pct, &format!("Озвучка: {}", fsb));
            let dst_file = dst_sw.join(fsb);
            if opts.create_backup {
                backup_file_if_missing(&dst_file, &bak_sw.join(fsb))?;
            }
            fs::copy(src_sw.join(fsb), &dst_file)
                .map_err(|e| format!("Ошибка копирования {}: {}", fsb, e))?;
        }

        on_progress(68, "Обновление индекса озвучки (LocalizedPrefixMap.pmp)...");
        let dst_pmp = dst_sw.join("LocalizedPrefixMap.pmp");
        if opts.create_backup {
            backup_file_if_missing(&dst_pmp, &bak_sw.join("LocalizedPrefixMap.pmp"))?;
        }
        let (rus_cnt, kept_cnt) = merge_and_write_pmp(&dst_pmp, &src_pmp)?;
        on_progress(
            72,
            &format!(
                "LocalizedPrefixMap.pmp объединён ({} рус. записей + {} оригинальных DLC/SFX).",
                rus_cnt, kept_cnt
            ),
        );

        let bink_dir = game_pc.join("BinkMovies");
        if bink_pak.exists() && bink_dir.exists() {
            let bak_bink = bak_pc.join("BinkMovies");
            let patched_vids = patch_bink_dir(
                &bink_dir,
                &bink_pak,
                if opts.create_backup {
                    Some(bak_bink.as_path())
                } else {
                    None
                },
                74,
                99,
                &on_progress,
            )?;
            on_progress(
                99,
                &format!("Видеоролики пропатчены ({} шт.).", patched_vids),
            );
        }
    }

    on_progress(100, "Установка успешно завершена!");
    Ok(())
}

fn collect_files(root: &Path, rel: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let cur = root.join(rel);
    for entry in fs::read_dir(&cur).map_err(|e| format!("Чтение {}: {}", cur.display(), e))? {
        let e = entry.map_err(|e| e.to_string())?;
        let p = e.path();
        let next_rel = rel.join(e.file_name());
        if p.is_dir() {
            collect_files(root, &next_rel, out)?;
        } else {
            out.push(next_rel);
        }
    }
    Ok(())
}

pub fn run_uninstall<F>(game_dir: &Path, on_progress: F) -> Result<usize, String>
where
    F: Fn(u32, &str),
{
    let bak_root = game_dir.join(BACKUP_REL);
    if !bak_root.exists() {
        return Err(format!(
            "Резервная копия не найдена ({}).\nЕсли при установке отключалось резервное копирование, восстановите оригинальные файлы через проверку целостности в Steam.",
            bak_root.display()
        ));
    }

    let mut files = Vec::new();
    collect_files(&bak_root, Path::new(""), &mut files)?;
    let total = files.len().max(1);

    for (idx, rel) in files.iter().enumerate() {
        let pct = ((idx as u32) * 95) / (total as u32);
        let src = bak_root.join(rel);
        let dst = game_dir.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Ошибка создания папки {}: {}", parent.display(), e))?;
        }
        fs::copy(&src, &dst)
            .map_err(|e| format!("Ошибка восстановления {}: {}", rel.display(), e))?;
        on_progress(pct, &format!("Восстановлен: {}", rel.display()));
    }

    let _ = fs::remove_dir_all(&bak_root);
    let _ = fs::remove_dir(game_dir.join("Install_Rus_Legacy"));
    on_progress(
        100,
        &format!("Откат завершён! Восстановлено файлов: {}.", files.len()),
    );
    Ok(files.len())
}
