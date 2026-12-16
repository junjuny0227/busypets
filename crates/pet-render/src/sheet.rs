//! 시트 메타데이터(Aseprite JSON + `meta.pixelfx`)와 공용 이미지·오류 타입.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// pet-render의 오류. 파일 경로와 무엇이 잘못됐는지를 담는다. 잘못된 팩이나 시트는 패닉하지 않고 이것을 돌려준다.
#[derive(Debug)]
pub enum RenderError {
    /// 파일을 열거나 읽지 못했다.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// JSON·TOML·PNG 형식이 잘못됐다.
    Format { path: PathBuf, msg: String },
    /// 형식은 맞지만 값이 규칙에 맞지 않는다(크기 불일치, 빠진 시트 등).
    Invalid { path: PathBuf, msg: String },
}

impl RenderError {
    pub(crate) fn io(path: &Path, source: std::io::Error) -> Self {
        RenderError::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn format(path: &Path, msg: impl fmt::Display) -> Self {
        RenderError::Format {
            path: path.to_path_buf(),
            msg: msg.to_string(),
        }
    }

    pub(crate) fn invalid(path: &Path, msg: impl fmt::Display) -> Self {
        RenderError::Invalid {
            path: path.to_path_buf(),
            msg: msg.to_string(),
        }
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            RenderError::Format { path, msg } | RenderError::Invalid { path, msg } => {
                write!(f, "{}: {msg}", path.display())
            }
        }
    }
}

impl std::error::Error for RenderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RenderError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// premultiplied RGBA 이미지(빽빽한 줄, 픽셀당 4바이트). 이름표처럼 작은 이미지에만 쓴다.
/// 펫 시트 전체를 이 형식으로 들고 있지 않는다(시트는 `compose_into`가 표시 버퍼에 바로 쓴다).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rgba {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// 시트 안의 사각형(시트 픽셀 좌표).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// 시트 하나의 메타데이터. 크기·pivot·anchors는 시트마다 다르다(펫 상태 96×80, mini 48×44, 이펙트는 제각각).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetMeta {
    /// 시트 PNG 크기(`meta.size`).
    pub size: (u32, u32),
    /// 프레임 순서대로의 사각형(`frames[].frame`).
    pub frames: Vec<Rect>,
    /// 프레임 크기(`meta.pixelfx.frameSize`).
    pub frame_w: u32,
    pub frame_h: u32,
    /// 프레임 왼쪽 위 기준 발 자리(`meta.pixelfx.pivot`). 펫과 이펙트를 놓는 기준점이다.
    pub pivot: (i32, i32),
    pub fps: u32,
    /// `meta.pixelfx.loop`.
    pub looped: bool,
    /// pivot 기준 상대 좌표(`meta.pixelfx.anchors`, 예: `head`).
    pub anchors: HashMap<String, (i32, i32)>,
    /// 한 걸음 주기에 나아가는 1배율 픽셀(walk).
    pub stride_px: Option<u32>,
    /// mini가 뛰는 박자 프레임(conducting, mini).
    pub beat_frames: Vec<u32>,
    /// 발이 처음 바닥에 닿는 프레임(enter).
    pub feet_frame: Option<u32>,
    /// 몸이 터지는 프레임(exit). 그 프레임에 poof를 feet 자리에 얹는다.
    pub pop_frame: Option<u32>,
}

#[derive(Deserialize)]
struct RawSheet {
    frames: Vec<RawFrame>,
    meta: RawMeta,
}

#[derive(Deserialize)]
struct RawFrame {
    frame: RawRect,
}

#[derive(Deserialize)]
struct RawRect {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

#[derive(Deserialize)]
struct RawSize {
    w: u32,
    h: u32,
}

#[derive(Deserialize)]
struct RawMeta {
    size: RawSize,
    pixelfx: RawPixelfx,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPixelfx {
    fps: u32,
    #[serde(rename = "loop")]
    looped: bool,
    frame_size: (u32, u32),
    pivot: (i32, i32),
    #[serde(default)]
    anchors: HashMap<String, (i32, i32)>,
    #[serde(rename = "stride_px")]
    stride_px: Option<u32>,
    #[serde(rename = "beat_frames", default)]
    beat_frames: Vec<u32>,
    #[serde(rename = "feet_frame")]
    feet_frame: Option<u32>,
    #[serde(rename = "pop_frame")]
    pop_frame: Option<u32>,
}

/// pixelfx `--sheet` JSON(Aseprite 배열 형식 + `meta.pixelfx`)을 읽는다.
/// 프레임이 시트 밖으로 나가거나 크기가 `frameSize`와 다르면 오류다.
pub fn load_meta(json: &Path) -> Result<SheetMeta, RenderError> {
    let text = std::fs::read_to_string(json).map_err(|e| RenderError::io(json, e))?;
    let raw: RawSheet = serde_json::from_str(&text).map_err(|e| RenderError::format(json, e))?;
    let p = raw.meta.pixelfx;
    let size = (raw.meta.size.w, raw.meta.size.h);
    let frames: Vec<Rect> = raw
        .frames
        .into_iter()
        .map(|f| Rect {
            x: f.frame.x,
            y: f.frame.y,
            w: f.frame.w,
            h: f.frame.h,
        })
        .collect();
    if frames.is_empty() {
        return Err(RenderError::invalid(json, "frames가 비어 있다"));
    }
    if p.fps == 0 {
        return Err(RenderError::invalid(json, "fps가 0이다"));
    }
    for (i, r) in frames.iter().enumerate() {
        let inside = r.x.checked_add(r.w).is_some_and(|x| x <= size.0)
            && r.y.checked_add(r.h).is_some_and(|y| y <= size.1);
        if !inside || (r.w, r.h) != p.frame_size {
            return Err(RenderError::invalid(
                json,
                format!(
                    "프레임 {i}의 사각형 {r:?}이 시트 {size:?}·frameSize {:?}와 맞지 않는다",
                    p.frame_size
                ),
            ));
        }
    }
    Ok(SheetMeta {
        size,
        frames,
        frame_w: p.frame_size.0,
        frame_h: p.frame_size.1,
        pivot: p.pivot,
        fps: p.fps,
        looped: p.looped,
        anchors: p.anchors,
        stride_px: p.stride_px,
        beat_frames: p.beat_frames,
        feet_frame: p.feet_frame,
        pop_frame: p.pop_frame,
    })
}
