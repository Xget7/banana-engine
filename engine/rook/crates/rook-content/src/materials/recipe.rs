//! A material combines one or two inputs. Send the same recipe to either
//! decoder so that packing, tint, compression and mips have a single owner.
use super::*;

pub(crate) fn recipe(
    map: MaterialMap,
    tint: bool,
    correction: u8,
    main: &[u8],
    metal: Option<&[u8]>,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(7 + main.len() + metal.map_or(0, <[u8]>::len));
    let flags = u8::from(tint) | correction << 1;
    out.extend_from_slice(&[map as u8, flags, u8::from(metal.is_some())]);
    out.extend_from_slice(&(main.len() as u32).to_le_bytes());
    out.extend_from_slice(main);
    if let Some(bytes) = metal {
        out.extend_from_slice(bytes);
    }
    out
}

pub fn build_recipe(bytes: &[u8]) -> Result<Image, ImageError> {
    let (header, images) = bytes.split_at_checked(7).ok_or(ImageError::NotAnImage)?;
    let map = *MaterialMap::ALL
        .get(usize::from(header[0]))
        .ok_or(ImageError::NotAnImage)?;
    let len = u32::from_le_bytes(
        header[3..7]
            .try_into()
            .map_err(|_| ImageError::NotAnImage)?,
    ) as usize;
    let (main, extra) = images.split_at_checked(len).ok_or(ImageError::NotAnImage)?;
    if header[1] > 5 || header[2] > 1 || (header[2] == 0 && !extra.is_empty()) {
        return Err(ImageError::NotAnImage);
    }
    build(
        map,
        main,
        (header[2] == 1).then_some(extra),
        header[1] & 1 != 0,
        header[1] >> 1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_decoders_pack_the_same_maps() {
        let mut image = std::io::Cursor::new(Vec::new());
        ::image::RgbaImage::from_pixel(8, 8, ::image::Rgba([20, 80, 120, 190]))
            .write_to(&mut image, ::image::ImageFormat::Png)
            .unwrap();
        let png = image.into_inner();
        for map in MaterialMap::ALL {
            let metal = (map == MaterialMap::RoughnessMetalness).then_some(png.as_slice());
            for (tint, correction) in [(true, 0), (false, 0), (true, 1), (true, 2)] {
                let input = recipe(map, tint, correction, &png, metal);
                let worker = build_recipe(&input).unwrap();
                let local = build(map, &png, metal, tint, correction).unwrap();
                assert_eq!(worker, local);
                assert!(build_recipe(&input[..8]).is_err());
            }
        }
    }
}
