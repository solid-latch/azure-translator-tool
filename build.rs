use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

include!("src/app_icon.rs");

fn encode_dib_ico_entry(size: u32, rgba: &[u8]) -> Vec<u8> {
    let sz = size as usize;
    let xor_len = sz * sz * 4;
    let and_stride = sz.div_ceil(32) * 4;
    let and_len = and_stride * sz;
    let mut out = Vec::with_capacity(40 + xor_len + and_len);

    // BITMAPINFOHEADER (40 bytes); biHeight is doubled in ICO DIBs (XOR + AND masks).
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size as i32) * 2).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&((xor_len + and_len) as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    // Bottom-up 32-bit BGRA XOR bitmap
    for y in (0..sz).rev() {
        for x in 0..sz {
            let idx = (y * sz + x) * 4;
            out.push(rgba[idx + 2]); // B
            out.push(rgba[idx + 1]); // G
            out.push(rgba[idx]); // R
            out.push(rgba[idx + 3]); // A
        }
    }

    // Bottom-up 1-bpp AND mask padded to 32-bit DWORD boundaries per scanline
    let mut and_row = vec![0u8; and_stride];
    for y in (0..sz).rev() {
        and_row.fill(0);
        for x in 0..sz {
            let alpha = rgba[(y * sz + x) * 4 + 3];
            if alpha == 0 {
                and_row[x / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&and_row);
    }

    out
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in bytes {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let crc = crc32_ieee(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn encode_rgba_png(size: u32, rgba: &[u8]) -> Vec<u8> {
    let sz = size as usize;
    let mut raw = Vec::with_capacity(sz * (1 + sz * 4));
    for y in 0..sz {
        raw.push(0); // Filter: None
        let row_start = y * sz * 4;
        raw.extend_from_slice(&rgba[row_start..row_start + sz * 4]);
    }

    // Zlib stream with stored (uncompressed) DEFLATE blocks
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let chunks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let is_last = i + 1 == chunks.len();
        zlib.push(if is_last { 0x01 } else { 0x00 });
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 128);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn build_multi_size_ico(sizes: &[u32]) -> Vec<u8> {
    let payloads: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&sz| {
            let rgba = generate_app_icon_rgba(sz);
            let data = if sz >= 256 {
                encode_rgba_png(sz, &rgba)
            } else {
                encode_dib_ico_entry(sz, &rgba)
            };
            (sz, data)
        })
        .collect();

    let header_bytes = 6 + payloads.len() * 16;
    let total_payload: usize = payloads.iter().map(|(_, d)| d.len()).sum();
    let mut ico = Vec::with_capacity(header_bytes + total_payload);

    // ICONDIR
    ico.extend_from_slice(&0u16.to_le_bytes()); // Reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // Type = 1 (ICO)
    ico.extend_from_slice(&(payloads.len() as u16).to_le_bytes());

    let mut offset = header_bytes as u32;
    for (sz, data) in &payloads {
        let dim_byte = if *sz >= 256 { 0u8 } else { *sz as u8 };
        ico.push(dim_byte);
        ico.push(dim_byte);
        ico.push(0); // bColorCount
        ico.push(0); // bReserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        ico.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in &payloads {
        ico.extend_from_slice(data);
    }

    ico
}

fn find_windows_rc_exe() -> Option<PathBuf> {
    if let Some(path_os) = env::var_os("PATH") {
        for dir in env::split_paths(&path_os) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if let Some(ver_bin) = env::var_os("WindowsSdkVerBinPath") {
        let candidate = PathBuf::from(ver_bin).join("x64").join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    let mut kit_roots = Vec::new();
    if let Some(sdk_dir) = env::var_os("WindowsSdkDir") {
        kit_roots.push(PathBuf::from(sdk_dir).join("bin"));
    }
    if let Some(pf86) = env::var_os("ProgramFiles(x86)") {
        kit_roots.push(
            PathBuf::from(pf86)
                .join("Windows Kits")
                .join("10")
                .join("bin"),
        );
    }
    if let Some(pf) = env::var_os("ProgramFiles") {
        kit_roots.push(
            PathBuf::from(pf)
                .join("Windows Kits")
                .join("10")
                .join("bin"),
        );
    }

    for bin_root in kit_roots {
        let Ok(entries) = fs::read_dir(&bin_root) else {
            continue;
        };
        let mut candidates: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        candidates.sort();
        if let Some(best) = candidates.pop() {
            return Some(best);
        }
    }

    None
}

fn embed_windows_exe_icon(out_dir: &Path) {
    let ico_path = out_dir.join("azure_translator_app.ico");
    let rc_path = out_dir.join("azure_translator_app.rc");
    let res_path = out_dir.join("azure_translator_app.res");

    let ico_bytes = build_multi_size_ico(&[16, 24, 32, 48, 64, 128, 256]);
    fs::write(&ico_path, ico_bytes).expect("Failed to write generated multi-size .ico");

    // Escape backslashes for Windows RC string literal
    let ico_rc_escaped = ico_path.to_string_lossy().replace('\\', "\\\\");
    let rc_script = format!("1 ICON \"{ico_rc_escaped}\"\r\n");
    fs::write(&rc_path, rc_script).expect("Failed to write .rc resource script");

    let rc_exe = find_windows_rc_exe()
        .expect("Could not locate Windows SDK rc.exe to compile executable icon resource");

    let status = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .expect("Failed to invoke Windows SDK rc.exe");

    assert!(
        status.success() && res_path.is_file(),
        "rc.exe failed to compile Win32 icon resource (status: {status})"
    );

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/app_icon.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR missing"));
        embed_windows_exe_icon(&out_dir);
    }
}
