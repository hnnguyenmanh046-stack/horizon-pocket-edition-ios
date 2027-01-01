//! Face and hat coordinates from a normalized 64x64 Minecraft skin.
/// Returns two RGBA layers in row-major order: 8x8 face, then 8x8 hat.
pub fn face_layers(rgba: &[u8]) -> Option<Vec<u8>> {
    if rgba.len() != 64 * 64 * 4 { return None; }
    let mut layers = Vec::with_capacity(8 * 8 * 4 * 2);
    for left in [8, 40] {
        for y in 8..16 {
            let start = (y * 64 + left) * 4;
            layers.extend_from_slice(&rgba[start..start + 8 * 4]);
        }
    }
    Some(layers)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn copies_face_and_hat_in_order() {
        let mut pixels=vec![0u8;64*64*4];
        for y in 0..64 { for x in 0..64 { let i=(y*64+x)*4; pixels[i..i+4].copy_from_slice(&[x as u8,y as u8,2,3]); } }
        let out=face_layers(&pixels).unwrap(); assert_eq!(out.len(),512);
        assert_eq!(&out[0..4], &[8,8,2,3]); assert_eq!(&out[252..256], &[15,15,2,3]);
        assert_eq!(&out[256..260], &[40,8,2,3]); assert_eq!(&out[508..512], &[47,15,2,3]);
    }
    #[test] fn rejects_wrong_length() { assert!(face_layers(&[]).is_none()); assert!(face_layers(&vec![0;64*64*4-1]).is_none()); }
}
