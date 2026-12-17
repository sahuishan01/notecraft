fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    windows_build();
}

#[cfg(windows)]
fn windows_build() {
    use std::path::PathBuf;

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR missing"));
    let ico_path = out_dir.join("notecraft.ico");
    let ico_bytes = build_notecraft_ico();
    std::fs::write(&ico_path, ico_bytes).expect("failed to write notecraft.ico");

    let mut res = winres::WindowsResource::new();
    let rc_ico_path = ico_path.to_string_lossy().replace('\\', "/");
    res.set_icon(&rc_ico_path);
    res.set_manifest(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="0.1.0.0" processorArchitecture="*" name="NoteCraft.Desktop" type="win32"/>
  <description>NoteCraft Desktop Companion</description>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
    );
    res.compile().expect("failed to compile Windows resources");
}

#[cfg(windows)]
fn build_notecraft_ico() -> Vec<u8> {
    let mut images: Vec<(u8, Vec<u8>)> = Vec::new();
    for size in [16_u8, 32_u8] {
        images.push((size, render_bmp_dib(size)));
    }

    let mut ico = Vec::new();
    // ICONDIR header: reserved=0, type=1 (icon), count=2
    ico.extend_from_slice(&0_u16.to_le_bytes());
    ico.extend_from_slice(&1_u16.to_le_bytes());
    ico.extend_from_slice(&(images.len() as u16).to_le_bytes());

    let mut offset: u32 = 6 + (images.len() as u32) * 16;
    for (size, dib) in &images {
        ico.push(*size); // width
        ico.push(*size); // height
        ico.push(0); // colors
        ico.push(0); // reserved
        ico.extend_from_slice(&1_u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32_u16.to_le_bytes()); // bpp
        ico.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += dib.len() as u32;
    }

    for (_, dib) in images {
        ico.extend_from_slice(&dib);
    }
    ico
}

#[cfg(windows)]
fn render_bmp_dib(size: u8) -> Vec<u8> {
    let s = size as usize;
    // BITMAPINFOHEADER (40 bytes), height = s * 2 (XOR + AND masks)
    let mut dib = Vec::with_capacity(40 + s * s * 4 + s * ((s + 31) / 32) * 4);
    dib.extend_from_slice(&40_u32.to_le_bytes());
    dib.extend_from_slice(&(s as i32).to_le_bytes());
    dib.extend_from_slice(&((s * 2) as i32).to_le_bytes());
    dib.extend_from_slice(&1_u16.to_le_bytes());
    dib.extend_from_slice(&32_u16.to_le_bytes());
    dib.extend_from_slice(&0_u32.to_le_bytes()); // BI_RGB
    dib.extend_from_slice(&((s * s * 4) as u32).to_le_bytes());
    dib.extend_from_slice(&0_i32.to_le_bytes());
    dib.extend_from_slice(&0_i32.to_le_bytes());
    dib.extend_from_slice(&0_u32.to_le_bytes());
    dib.extend_from_slice(&0_u32.to_le_bytes());

    let scale = 108.0_f32 / (s as f32);
    // DIB pixel order is bottom-to-top
    for row_inv in 0..s {
        let y = (s - 1 - row_inv) as f32 * scale + scale * 0.5;
        for col in 0..s {
            let x = col as f32 * scale + scale * 0.5;
            let [r, g, b, a] = sample_icon_pixel(x, y);
            dib.push(b);
            dib.push(g);
            dib.push(r);
            dib.push(a);
        }
    }

    // AND mask rows must be padded to 4-byte boundary
    let row_bytes = ((s + 31) / 32) * 4;
    dib.resize(dib.len() + row_bytes * s, 0);
    dib
}

#[cfg(windows)]
fn in_rounded_rect(x: f32, y: f32, rx: f32, ry: f32, rw: f32, rh: f32, rad: f32) -> bool {
    if x < rx || x > rx + rw || y < ry || y > ry + rh {
        return false;
    }
    let cx = (rx + rad).max(x.min(rx + rw - rad));
    let cy = (ry + rad).max(y.min(ry + rh - rad));
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= rad * rad
}

#[cfg(windows)]
fn sample_icon_pixel(x: f32, y: f32) -> [u8; 4] {
    if !in_rounded_rect(x, y, 6.0, 6.0, 96.0, 96.0, 24.0) {
        return [0, 0, 0, 0];
    }

    // Base card: #1D211F
    let mut color = [0x1D_u8, 0x21_u8, 0x1F_u8, 0xFF_u8];

    // Secondary sheet accent: #4F7462
    if in_rounded_rect(x, y, 30.0, 31.0, 34.0, 46.0, 4.0) {
        color = [0x4F, 0x74, 0x62, 0xFF];
    }

    // Front note card: #F4F1EA with folded top-right corner
    if in_rounded_rect(x, y, 36.0, 27.0, 40.0, 48.0, 4.0) && (x + y <= 104.0) {
        color = [0xF4, 0xF1, 0xEA, 0xFF];
        if (x >= 42.0 && x <= 57.0 && (41.0..=45.0).contains(&y))
            || (x >= 42.0 && x <= 68.0 && (50.0..=54.0).contains(&y))
            || (x >= 42.0 && x <= 62.0 && (59.0..=63.0).contains(&y))
        {
            color = [0x4F, 0x74, 0x62, 0xFF];
        }
    }

    // Folded corner triangle highlight: #84AC97
    if x >= 65.0 && y >= 27.0 && y <= 38.0 && (x - 65.0) + (38.0 - y) <= 11.0 {
        color = [0x84, 0xAC, 0x97, 0xFF];
    }

    // Spark / lock dot: #84AC97 inside #1D211F ring
    let dx = x - 69.0;
    let dy = y - 69.0;
    let dist2 = dx * dx + dy * dy;
    if dist2 <= 100.0 {
        color = if dist2 <= 42.0 {
            [0x84, 0xAC, 0x97, 0xFF]
        } else {
            [0x1D, 0x21, 0x1F, 0xFF]
        };
    }

    color
}
