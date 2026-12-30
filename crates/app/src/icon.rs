//! The app icon, drawn in code. `assets/icon.ico` is the same drawing saved as
//! a file, for the program itself and its installer.

/// A square RGBA image of the icon: a rose disc inside a paler ring on a
/// dark rounded tile.
pub fn rgba(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let half = size as f32 / 2.0;
    // How much of a shape covers a pixel, given its signed distance in pixels.
    let cover = |distance: f32| (0.5 - distance).clamp(0.0, 1.0);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let r = (dx * dx + dy * dy).sqrt() / half;
            // Rounded tile.
            let corner = 0.44 * half;
            let (qx, qy) = (
                (dx.abs() - (half - corner)).max(0.0),
                (dy.abs() - (half - corner)).max(0.0),
            );
            let tile = cover((qx * qx + qy * qy).sqrt() - corner);
            let ring = cover(((r - 0.66).abs() - 0.07) * half);
            let disc = cover((r - 0.40) * half);

            let mut color = [0x1E as f32, 0x18 as f32, 0x28 as f32];
            let mut blend = |over: [f32; 3], amount: f32| {
                for (channel, value) in color.iter_mut().zip(over) {
                    *channel += (value - *channel) * amount;
                }
            };
            blend([0xF4 as f32, 0xB5 as f32, 0x7C as f32], ring * 0.85);
            blend([0xF0 as f32, 0x8F as f32, 0xB4 as f32], disc);
            pixels.extend([
                color[0] as u8,
                color[1] as u8,
                color[2] as u8,
                (tile * 255.0) as u8,
            ]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    use image::{ExtendedColorType, ImageFormat};

    /// After changing the drawing, run this with `UPDATE_ICON` set to where
    /// the new file should go, and build again.
    #[test]
    fn the_icon_file_matches_the_drawing() {
        if let Some(path) = std::env::var_os("UPDATE_ICON") {
            let frames = [16, 20, 24, 32, 40, 48, 64, 256].map(|size| {
                IcoFrame::as_png(&super::rgba(size), size, size, ExtendedColorType::Rgba8).unwrap()
            });
            IcoEncoder::new(std::fs::File::create(path).unwrap())
                .encode_images(&frames)
                .unwrap();
        }
        let saved = image::load(
            std::io::Cursor::new(include_bytes!("../assets/icon.ico")),
            ImageFormat::Ico,
        );
        // The largest size in the file is the one that is read back.
        assert_eq!(saved.unwrap().into_rgba8().into_raw(), super::rgba(256));
    }
}
