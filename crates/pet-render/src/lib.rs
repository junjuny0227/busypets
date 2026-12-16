//! pet-render: OS와 무관한 그리기 판단(시트 메타데이터 로딩, color 층 팔레트 치환과 glow 합성,
//! 몸 알파 마스크와 클릭 판정,
//! 픽셀 글꼴 이름표와 말풍선 이미지, 무대 배치·이동과 상태별 연출·프레임 시간). macOS 전용 API를 쓰지 않는다(Linux CI에서 테스트된다).

pub mod compose;
pub mod hit;
pub mod pack;
pub mod palette;
pub mod sheet;
pub mod stage;
pub mod tag;
pub mod text;

pub use compose::{compose_into, compose_pixel, decode_into};
pub use hit::{BodyMask, Placed, frame_origin, hit_test, snap_to_pixel};
pub use pack::{Anchor, BODY_SHADE, Effects, PetAnim, PetPack, PetSheet, load_effects, load_pack};
pub use palette::PaletteMap;
pub use sheet::{Rect, RenderError, Rgba, SheetMeta, load_meta};
pub use stage::{AnimSet, Sprite, Stage};
pub use tag::{
    bubble_height, place_bubble, render_bubble, render_tag, set_bubble_tail, tag_height, tag_size,
};
pub use text::{GALMURI11_PX, TextRenderer};
