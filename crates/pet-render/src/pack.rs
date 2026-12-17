//! 펫 팩(`pet.toml` + 상태별 시트)과 공용 이펙트(`effects.toml`) 로딩. 메타데이터와 경로만 읽는다.
//! 픽셀은 표시 계층이 시트를 올릴 때 `compose_into`·`decode_into`로 읽는다.
//!
//! 파일 형식은 계획 3 Task 1을 따른다: `<이름>.png`(color 층, straight RGBA), `<이름>.glow.p<색>.png`
//! (에이전트 색별 light 층), `<이름>.json`(Aseprite JSON). 이펙트는 `<sheet>.png`(premultiplied 합성 시트)와 `<sheet>.json`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::sheet::{RenderError, SheetMeta, load_meta};

/// 펫 애니메이션. `pet.toml`의 상태 이름과 1:1이다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PetAnim {
    Idle,
    IdleHop,
    Walk,
    Enter,
    Exit,
    Thinking,
    Typing,
    Building,
    Juggling,
    Conducting,
    Mini,
    Waiting,
    Done,
    Error,
    Glare,
    Fight,
    Shocked,
    /// 잡혀 있는 모습(2026-12-17 사용자 결정). 선택 상태다: 시트가 없는 팩은 idle로 그린다([`PetAnim::OPTIONAL`]).
    Held,
}

impl PetAnim {
    /// 팩에 시트도 `[fallback]`도 없어도 되는 상태와 그때 그릴 시트(이펙트 없음). 사용자 펫 폴더의 예전 팩이
    /// 새 상태 때문에 읽히지 않게 하지 않는다.
    pub const OPTIONAL: [(PetAnim, PetAnim); 1] = [(PetAnim::Held, PetAnim::Idle)];

    pub const ALL: [PetAnim; 18] = [
        PetAnim::Idle,
        PetAnim::IdleHop,
        PetAnim::Walk,
        PetAnim::Enter,
        PetAnim::Exit,
        PetAnim::Thinking,
        PetAnim::Typing,
        PetAnim::Building,
        PetAnim::Juggling,
        PetAnim::Conducting,
        PetAnim::Mini,
        PetAnim::Waiting,
        PetAnim::Done,
        PetAnim::Error,
        PetAnim::Glare,
        PetAnim::Fight,
        PetAnim::Shocked,
        PetAnim::Held,
    ];

    /// `pet.toml`의 상태 이름(`idle-hop` 등).
    pub fn name(self) -> &'static str {
        match self {
            PetAnim::Idle => "idle",
            PetAnim::IdleHop => "idle-hop",
            PetAnim::Walk => "walk",
            PetAnim::Enter => "enter",
            PetAnim::Exit => "exit",
            PetAnim::Thinking => "thinking",
            PetAnim::Typing => "typing",
            PetAnim::Building => "building",
            PetAnim::Juggling => "juggling",
            PetAnim::Conducting => "conducting",
            PetAnim::Mini => "mini",
            PetAnim::Waiting => "waiting",
            PetAnim::Done => "done",
            PetAnim::Error => "error",
            PetAnim::Glare => "glare",
            PetAnim::Fight => "fight",
            PetAnim::Shocked => "shocked",
            PetAnim::Held => "held",
        }
    }

    pub fn from_name(name: &str) -> Option<PetAnim> {
        PetAnim::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// 상태 하나의 시트: 메타데이터와 PNG 경로.
#[derive(Clone, Debug, PartialEq)]
pub struct PetSheet {
    pub meta: SheetMeta,
    /// color 층(straight RGBA, RGB는 기준 팔레트 색 그대로).
    pub color_png: PathBuf,
    /// 에이전트 색 번호별 light(glow) 층. 길이는 `agent_palettes.len()`이고, 파일이 없는 색은 None이다.
    pub glow_png: Vec<Option<PathBuf>>,
}

/// 팔레트 7단계 중 본체 색 단계(`pet.toml`). 메뉴바 색 점과 이름표 점이 이 색을 쓴다.
pub const BODY_SHADE: usize = 4;

/// 펫 팩 하나(`assets/pets/<id>`).
#[derive(Clone, Debug, PartialEq)]
pub struct PetPack {
    pub id: String,
    pub name: String,
    /// 1배율 픽셀 하나를 몇 pt로 그리는가.
    pub scale: u32,
    /// 기준 팔레트 7단계(`0xRRGGBB`). color 층의 RGB가 이 값과 정확히 같은 픽셀만 치환한다.
    pub base_palette: [u32; 7],
    /// 에이전트 색 번호별 팔레트(`0xRRGGBB`). 0은 기준 팔레트와 같다.
    pub agent_palettes: Vec<[u32; 7]>,
    /// 시트가 있는 상태.
    pub sheets: HashMap<PetAnim, PetSheet>,
    /// 시트가 없을 때 쓸 base 시트와 얹을 이펙트 이름(`[fallback]`).
    pub fallback: HashMap<PetAnim, (PetAnim, String)>,
}

impl PetPack {
    /// 에이전트 색 번호의 본체 색([`BODY_SHADE`] 단계, `0xRRGGBB`). 없는 번호면 None.
    pub fn body_color(&self, color: u8) -> Option<u32> {
        self.agent_palettes
            .get(color as usize)
            .map(|p| p[BODY_SHADE])
    }

    /// 그 상태를 그릴 시트와 얹을 이펙트. 시트가 있으면 이펙트는 None이고, 없으면 fallback의 base 시트와 이펙트,
    /// 그것도 없는 선택 상태([`PetAnim::OPTIONAL`])면 그 대신 그릴 시트(이펙트 없음)다.
    /// `load_pack`이 모든 `PetAnim`이 이렇게 해결되는지 검사했으므로 실패하지 않는다.
    pub fn resolve(&self, anim: PetAnim) -> (&PetSheet, Option<&str>) {
        if let Some(sheet) = self.sheets.get(&anim) {
            return (sheet, None);
        }
        if let Some((base, effect)) = self.fallback.get(&anim)
            && let Some(sheet) = self.sheets.get(base)
        {
            return (sheet, Some(effect.as_str()));
        }
        (&self.sheets[&optional_base(anim)], None)
    }

    /// 그 상태를 그리는 시트의 상태: 시트가 있으면 그 상태, 없으면 fallback의 base나 선택 상태의 대신 그릴 시트.
    pub fn sheet_anim(&self, anim: PetAnim) -> PetAnim {
        if self.sheets.contains_key(&anim) {
            return anim;
        }
        match self.fallback.get(&anim) {
            Some((base, _)) if self.sheets.contains_key(base) => *base,
            _ => optional_base(anim),
        }
    }
}

/// 선택 상태의 대신 그릴 시트. 선택 상태가 아니면 idle(검사를 통과한 팩에서는 쓰이지 않는다).
fn optional_base(anim: PetAnim) -> PetAnim {
    PetAnim::OPTIONAL
        .iter()
        .find(|(a, _)| *a == anim)
        .map_or(PetAnim::Idle, |(_, base)| *base)
}

#[derive(Deserialize)]
struct RawPack {
    id: String,
    name: String,
    scale: u32,
    base_palette: Vec<String>,
    agent_palettes: Vec<Vec<String>>,
    states: BTreeMap<String, String>,
    #[serde(default)]
    fallback: BTreeMap<String, RawFallback>,
}

#[derive(Deserialize)]
struct RawFallback {
    base: String,
    overlay: String,
}

fn parse_hex(path: &Path, s: &str) -> Result<u32, RenderError> {
    s.strip_prefix('#')
        .filter(|h| h.len() == 6)
        .and_then(|h| u32::from_str_radix(h, 16).ok())
        .ok_or_else(|| RenderError::invalid(path, format!("색 {s:?}가 #rrggbb 형식이 아니다")))
}

fn parse_palette(path: &Path, colors: &[String]) -> Result<[u32; 7], RenderError> {
    if colors.len() != 7 {
        return Err(RenderError::invalid(
            path,
            format!("팔레트가 7색이 아니다: {colors:?}"),
        ));
    }
    let mut out = [0u32; 7];
    for (o, c) in out.iter_mut().zip(colors) {
        *o = parse_hex(path, c)?;
    }
    Ok(out)
}

fn anim(path: &Path, name: &str) -> Result<PetAnim, RenderError> {
    PetAnim::from_name(name)
        .ok_or_else(|| RenderError::invalid(path, format!("모르는 상태 이름 {name:?}")))
}

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, RenderError> {
    let text = std::fs::read_to_string(path).map_err(|e| RenderError::io(path, e))?;
    toml::from_str(&text).map_err(|e| RenderError::format(path, e))
}

/// 펫 팩 폴더를 읽는다. `[states]`의 시트 중 `<이름>.json`과 `<이름>.png`가 둘 다 있는 것만 시트로 쓰고,
/// 없는 상태는 `[fallback]`으로 해결한다. 선택 상태([`PetAnim::OPTIONAL`], `held`)는 둘 다 없으면 대신 그릴
/// 시트(idle)로 해결한다. 어느 쪽으로도 해결되지 않는 `PetAnim`이 있으면 오류다.
pub fn load_pack(dir: &Path) -> Result<PetPack, RenderError> {
    let toml_path = dir.join("pet.toml");
    let raw: RawPack = read_toml(&toml_path)?;
    let base_palette = parse_palette(&toml_path, &raw.base_palette)?;
    let agent_palettes = raw
        .agent_palettes
        .iter()
        .map(|p| parse_palette(&toml_path, p))
        .collect::<Result<Vec<_>, _>>()?;
    if agent_palettes.is_empty() {
        return Err(RenderError::invalid(
            &toml_path,
            "agent_palettes가 비어 있다",
        ));
    }
    if raw.scale == 0 {
        return Err(RenderError::invalid(&toml_path, "scale이 0이다"));
    }

    let mut sheets = HashMap::new();
    for (state, file) in &raw.states {
        let a = anim(&toml_path, state)?;
        let (json, color_png) = (
            dir.join(format!("{file}.json")),
            dir.join(format!("{file}.png")),
        );
        if !json.is_file() || !color_png.is_file() {
            continue;
        }
        let meta = load_meta(&json)?;
        let glow_png = (0..agent_palettes.len())
            .map(|c| Some(dir.join(format!("{file}.glow.p{c}.png"))).filter(|p| p.is_file()))
            .collect();
        sheets.insert(
            a,
            PetSheet {
                meta,
                color_png,
                glow_png,
            },
        );
    }

    let mut fallback = HashMap::new();
    for (state, fb) in &raw.fallback {
        fallback.insert(
            anim(&toml_path, state)?,
            (anim(&toml_path, &fb.base)?, fb.overlay.clone()),
        );
    }

    for a in PetAnim::ALL {
        let optional = PetAnim::OPTIONAL
            .iter()
            .any(|(o, base)| *o == a && sheets.contains_key(base));
        let ok = sheets.contains_key(&a)
            || optional
            || fallback
                .get(&a)
                .is_some_and(|(base, _)| sheets.contains_key(base));
        if !ok {
            return Err(RenderError::invalid(
                &toml_path,
                format!("상태 {:?}의 시트도, 시트가 있는 fallback도 없다", a.name()),
            ));
        }
    }

    Ok(PetPack {
        id: raw.id,
        name: raw.name,
        scale: raw.scale,
        base_palette,
        agent_palettes,
        sheets,
        fallback,
    })
}

/// 이펙트를 놓는 기준 자리.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
    /// 펫 시트의 `anchors.head`(pivot 기준).
    Head,
    /// 펫 pivot(발).
    Feet,
    /// 두 펫 사이(충돌 장면).
    Between,
}

/// 공용 이펙트 목록. 값은 (메타데이터, 구운 시트 PNG 경로(premultiplied), 기준 자리).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub map: HashMap<String, (SheetMeta, PathBuf, Anchor)>,
}

#[derive(Deserialize)]
struct RawEffects {
    effects: BTreeMap<String, RawEffect>,
}

#[derive(Deserialize)]
struct RawEffect {
    sheet: String,
    anchor: String,
}

/// 이펙트 폴더(`effects.toml`과 시트들)를 읽는다. 시트 JSON이나 PNG가 없으면 오류다.
pub fn load_effects(dir: &Path) -> Result<Effects, RenderError> {
    let toml_path = dir.join("effects.toml");
    let raw: RawEffects = read_toml(&toml_path)?;
    let mut map = HashMap::new();
    for (name, e) in raw.effects {
        let anchor = match e.anchor.as_str() {
            "head" => Anchor::Head,
            "feet" => Anchor::Feet,
            "between" => Anchor::Between,
            other => {
                return Err(RenderError::invalid(
                    &toml_path,
                    format!("{name}: 모르는 anchor {other:?}"),
                ));
            }
        };
        let meta = load_meta(&dir.join(format!("{}.json", e.sheet)))?;
        let png = dir.join(format!("{}.png", e.sheet));
        if !png.is_file() {
            return Err(RenderError::invalid(
                &png,
                format!("이펙트 {name}의 시트 PNG가 없다"),
            ));
        }
        map.insert(name, (meta, png, anchor));
    }
    Ok(Effects { map })
}
