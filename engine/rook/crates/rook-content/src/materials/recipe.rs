//! A material combines one or two inputs. Send the same recipe to either
//! decoder so that packing, tint, compression and mips have a single owner.
use super::*;

pub(crate) fn recipe(
    map: MaterialMap,
    tint: bool,
    tiled: bool,
    main: &[u8],
    metal: Option<&[u8]>,
    emissive: Option<&[u8]>,
) -> Vec<u8> {
    let parts = [Some(main), metal, emissive].map(Option::unwrap_or_default);
    let mut out = vec![map as u8, u8::from(tint) | u8::from(tiled) << 1];
    for part in parts {
        out.extend_from_slice(&(part.len() as u32).to_le_bytes());
    }
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

pub fn build_recipe(bytes: &[u8]) -> Result<Image, ImageError> {
    let (header, mut images) = bytes.split_at_checked(14).ok_or(ImageError::NotAnImage)?;
    let map = *MaterialMap::ALL
        .get(usize::from(header[0]))
        .ok_or(ImageError::NotAnImage)?;
    let mut parts = [None; 3];
    for (part, len) in parts.iter_mut().zip(header[2..].as_chunks::<4>().0) {
        let len = u32::from_le_bytes(*len) as usize;
        let (first, rest) = images.split_at_checked(len).ok_or(ImageError::NotAnImage)?;
        *part = (len > 0).then_some(first);
        images = rest;
    }
    let [Some(main), metal, emissive] = parts else {
        return Err(ImageError::NotAnImage);
    };
    if header[1] > 3 || !images.is_empty() {
        return Err(ImageError::NotAnImage);
    }
    let image = build(map, main, metal, emissive, header[1] & 1 != 0)?;
    Ok(if header[1] & 2 != 0 {
        atlas_tile(&image)
    } else {
        image
    })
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
            for tint in [true, false] {
                let input = recipe(map, tint, false, &png, metal, metal);
                let worker = build_recipe(&input).unwrap();
                let local = build(map, &png, metal, metal, tint).unwrap();
                assert_eq!(worker, local);
                assert!(build_recipe(&input[..15]).is_err());
            }
        }
    }
}
