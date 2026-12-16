//! 에이전트 색별 팔레트 치환표.

use crate::pack::PetPack;

/// color 층 치환표: RGB가 `from[i]`와 정확히 같은 픽셀을 `to[i]`로 바꾼다(`0xRRGGBB`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteMap {
    pub from: [u32; 7],
    pub to: [u32; 7],
}

impl PaletteMap {
    /// 팩의 기준 팔레트에서 에이전트 색 `color`의 팔레트로. 팩에 없는 색 번호면 치환하지 않는다(`to == from`).
    pub fn for_color(pack: &PetPack, color: u8) -> PaletteMap {
        let to = pack
            .agent_palettes
            .get(color as usize)
            .copied()
            .unwrap_or(pack.base_palette);
        PaletteMap {
            from: pack.base_palette,
            to,
        }
    }

    /// `rgb`(`0xRRGGBB`)를 치환한 색. 표에 없으면 그대로다.
    pub fn map(&self, rgb: u32) -> u32 {
        match self.from.iter().position(|&c| c == rgb) {
            Some(i) => self.to[i],
            None => rgb,
        }
    }
}
