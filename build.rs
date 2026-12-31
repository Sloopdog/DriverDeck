use std::{env, fs, path::PathBuf};

// Rasterize the same layered diamond for the title bar and Explorer without
// shipping a separate icon file. All coordinates are on a 64 unit grid.
fn sample(x: f32, y: f32) -> [u8; 4] {
    let dx = (x - 32.).abs();
    let dy = (y - 32.).abs();
    if (dx - 18.).max(0.).hypot((dy - 18.).max(0.)) > 14. {
        return [0; 4];
    }
    if dx * 0.5 + (y - 22.).abs() <= 11. {
        [114, 251, 215, 255]
    } else if dx <= 22. && (36. ..=43.).contains(&(y + dx * 0.5)) {
        [53, 215, 186, 255]
    } else if dx <= 22. && (46. ..=53.).contains(&(y + dx * 0.5)) {
        [34, 159, 151, 255]
    } else {
        [12, 26, 35, 255]
    }
}

fn pixels(n: usize) -> Vec<u8> {
    let mut image = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let mut sums = [0u32; 4];
            for v in 0..4 {
                for u in 0..4 {
                    let coord = |i: usize| (i as f32 + 0.5) * 16. / n as f32;
                    for (sum, byte) in sums
                        .iter_mut()
                        .zip(sample(coord(4 * x + u), coord(4 * y + v)))
                    {
                        *sum += u32::from(byte);
                    }
                }
            }
            let count = (sums[3] / 255).max(1);
            for sum in &sums[..3] {
                image.push((sum / count) as u8);
            }
            image.push((sums[3] / 16) as u8);
        }
    }
    image
}

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("icon.rgba"), pixels(64))?;
    let sizes = [16usize, 32, 48, 64, 128, 256];
    let mut directory = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for n in sizes {
        let offset = 6 + sizes.len() * 16 + data.len();
        let mask = n.div_ceil(32) * 4 * n;
        directory.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        directory.extend(((40 + n * n * 4 + mask) as u32).to_le_bytes());
        directory.extend((offset as u32).to_le_bytes());
        for field in [
            40u32,
            n as u32,
            (n * 2) as u32,
            0x00200001,
            0,
            0,
            0,
            0,
            0,
            0,
        ] {
            data.extend(field.to_le_bytes());
        }
        for row in pixels(n).chunks_exact(n * 4).rev() {
            for px in row.as_chunks::<4>().0 {
                data.extend([px[2], px[1], px[0], px[3]]);
            }
        }
        data.resize(data.len() + mask, 0);
    }
    directory.extend(data);
    let icon = out.join("driverdeck.ico");
    fs::write(&icon, directory)?;
    winresource::WindowsResource::new()
        .set_icon(&icon.to_string_lossy())
        .set("FileDescription", "DriverDeck")
        .set("ProductName", "DriverDeck")
        .set("CompanyName", "DriverDeck contributors")
        .set("OriginalFilename", "DriverDeck.exe")
        .compile()
}
