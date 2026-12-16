//! 펫 레이어(CALayer + IOSurface) (계획 4 Task 7).
//!
//! 시트마다 IOSurface(BGRA, premultiplied) 하나를 두고 `pet-render`가 잠근 메모리에 줄 단위로 바로 쓴다
//! (앱 메모리에 시트 사본을 두지 않는다, 계획 1 질문 7 `surfaces`). 레이어는 사각형 하나마다 CALayer 하나이고
//! `contents`가 시트 IOSurface다. 매 프레임 `contentsRect`와 자리만 바꾸고, 모든 변경을 한 `CATransaction`에서
//! `setDisableActions(true)`로 한다. 확대는 `kCAFilterNearest`다(픽셀 아트).
//! 멈춘 펫의 시트 재생([`QuadLoop`])은 `contentsRect` 키프레임 애니메이션(discrete, 반복 시트는 무한 반복, 한 번 재생은
//! 마지막 프레임에 머묾)으로 레이어가 한다.
//! 앱이 프레임마다 깨어 바꾸지 않아도 같은 프레임이 같은 시각에 보인다(계획 4 Task 12 CPU).

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::{
    CFDictionary, CFRetained, CFString, CGAffineTransform, CGPoint, CGRect, CGSize,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSRect, NSString, NSValue};
use objc2_io_surface::{
    IOSurfaceLockOptions, IOSurfaceRef, kIOSurfaceBytesPerElement, kIOSurfaceHeight,
    kIOSurfacePixelFormat, kIOSurfaceWidth,
};
use objc2_quartz_core::{
    CACurrentMediaTime, CAKeyframeAnimation, CALayer, CAMediaTiming, CATransaction,
    kCAAnimationDiscrete, kCAFillModeForwards, kCAFilterNearest,
};
use pet_core::event::SessionKey;
use pet_render::{BodyMask, Rect, RenderError, Rgba};

use crate::ui::overlay_view::{ImageId, LayerId, Quad, QuadLoop, SheetId};

/// 반복 애니메이션의 키.
const LOOP_KEY: &str = "busypets.loop";

/// 레이어·IOSurface 오류. 실패한 시트는 쓰지 않는다(같은 크기를 다시 쓰던 IOSurface는 이전 시트 그대로).
#[derive(Debug)]
pub enum PlatformError {
    /// 크기가 0이다.
    EmptySize { w: u32, h: u32 },
    /// `IOSurfaceCreate`가 실패했다.
    Create { w: u32, h: u32 },
    /// `IOSurfaceLock`이 실패했다(kern_return_t).
    Lock(i32),
    /// 픽셀을 채우다 실패했다.
    Fill(RenderError),
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::EmptySize { w, h } => write!(f, "empty surface {w}×{h}"),
            PlatformError::Create { w, h } => write!(f, "IOSurfaceCreate failed for {w}×{h}"),
            PlatformError::Lock(kr) => write!(f, "IOSurfaceLock failed: {kr:#x}"),
            PlatformError::Fill(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PlatformError {}

struct Surface {
    surf: CFRetained<IOSurfaceRef>,
    w: u32,
    h: u32,
    /// 쓸 때마다 하나씩 는다. 레이어가 본 값과 다르면 `contents`를 다시 넣는다(같은 IOSurface를 다시 쓴 경우).
    generation: u64,
}

struct LayerEntry {
    layer: Retained<CALayer>,
    sheet: Option<SheetId>,
    generation: u64,
    /// 마지막으로 넣은 자리(`contentsRect`, 크기, 가운데, 뒤집기, z). 같으면 setter를 부르지 않는다.
    geometry: Option<Geometry>,
    /// 붙여 둔 재생 애니메이션(시작 시각, fps, 프레임, 반복, 시트 세대, 뒤집힘). 같으면 다시 붙이지 않는다.
    looping: Option<(u64, u32, Vec<Rect>, bool, u64, bool)>,
}

/// 레이어에 넣는 값: (contentsRect x, y, w, h, 폭, 높이, 가운데 x, y, 뒤집기, z).
type Geometry = [f64; 10];

/// 오버레이 창 루트 CALayer 아래의 펫·mini·이펙트·이름표·말풍선 레이어.
pub struct LayerPresenter {
    root: Retained<CALayer>,
    surfaces: HashMap<SheetId, Surface>,
    layers: HashMap<LayerId, LayerEntry>,
    generation: u64,
}

impl LayerPresenter {
    pub fn new(root: Retained<CALayer>) -> LayerPresenter {
        LayerPresenter {
            root,
            surfaces: HashMap::new(),
            layers: HashMap::new(),
            generation: 0,
        }
    }

    /// 그 펫의 시트 IOSurface를 잠그고 `fill`(= `compose_into`)로 채운다. 크기가 같으면 기존 IOSurface를 다시 쓰고
    /// (펫마다 시트 하나), 다르면 새로 만들고 앞 것은 놓는다.
    pub fn upload_pet(
        &mut self,
        key: &SessionKey,
        size: (u32, u32),
        fill: impl FnOnce(&mut [u8], usize) -> Result<BodyMask, RenderError>,
    ) -> Result<BodyMask, PlatformError> {
        self.write(SheetId::Pet(key.clone()), size, fill)
    }

    /// 그 펫의 잠깐 시트(enter, walk, idle-hop 등). 상태 시트([`LayerPresenter::upload_pet`])와 따로 둔다.
    pub fn upload_pet_extra(
        &mut self,
        key: &SessionKey,
        size: (u32, u32),
        fill: impl FnOnce(&mut [u8], usize) -> Result<BodyMask, RenderError>,
    ) -> Result<BodyMask, PlatformError> {
        self.write(SheetId::PetExtra(key.clone()), size, fill)
    }

    /// 그 지휘자의 mini 시트(지휘자와 같은 색). mini 레이어 여럿이 같이 쓴다.
    pub fn upload_mini(
        &mut self,
        key: &SessionKey,
        size: (u32, u32),
        fill: impl FnOnce(&mut [u8], usize) -> Result<BodyMask, RenderError>,
    ) -> Result<BodyMask, PlatformError> {
        self.write(SheetId::Mini(key.clone()), size, fill)
    }

    /// 이펙트 시트(이름별로 하나, `fill` = `decode_into`). 쓰는 레이어가 없어지면 `present`가 놓는다.
    pub fn upload_effect(
        &mut self,
        name: &str,
        size: (u32, u32),
        fill: impl FnOnce(&mut [u8], usize) -> Result<(), RenderError>,
    ) -> Result<(), PlatformError> {
        self.write(SheetId::Effect(name.to_string()), size, fill)
    }

    /// 이름표·말풍선 같은 작은 이미지(premultiplied RGBA → BGRA).
    pub fn set_image(&mut self, id: ImageId, img: &Rgba) -> Result<(), PlatformError> {
        let w = img.w as usize;
        self.write(SheetId::Image(id), (img.w, img.h), |dst, stride| {
            for (y, row) in img.px.chunks_exact(w * 4).enumerate() {
                let (out, _) = dst[y * stride..y * stride + w * 4].as_chunks_mut::<4>();
                let (row, _) = row.as_chunks::<4>();
                for (o, p) in out.iter_mut().zip(row) {
                    *o = [p[2], p[1], p[0], p[3]];
                }
            }
            Ok(())
        })
    }

    pub fn has_sheet(&self, id: &SheetId) -> bool {
        self.surfaces.contains_key(id)
    }

    /// 시트를 놓는다. 그 시트를 쓰던 레이어는 다음 `present`에서 빠진다.
    pub fn release(&mut self, id: &SheetId) {
        self.surfaces.remove(id);
    }

    /// 시트의 IOSurface id(확인용).
    pub fn surface_id(&self, id: &SheetId) -> Option<u32> {
        self.surfaces.get(id).map(|s| s.surf.id())
    }

    /// 레이어(확인용).
    pub fn layer(&self, id: &LayerId) -> Option<Retained<CALayer>> {
        self.layers.get(id).map(|e| e.layer.clone())
    }

    /// 레이어 수(확인용).
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// `quads`대로 레이어를 놓는다. 한 `CATransaction`에서 암묵 애니메이션 없이 바꾸고, `quads`에 없는 레이어는
    /// 지운다. 시트가 없는 사각형은 그리지 않는다. 쓰는 레이어가 없는 이펙트 시트는 놓는다.
    pub fn present(&mut self, quads: &[Quad]) {
        let root_h = self.root.bounds().size.height;
        // 루트가 뒤집혀 있지 않으면(y가 위로) 띠 좌표(y가 아래로)와 contentsRect를 뒤집는다(계획 1 `PetLayers`).
        let from_bottom = !self.root.isGeometryFlipped();
        let mut used: HashSet<&LayerId> = HashSet::new();
        // 바뀐 레이어가 하나도 없으면 CATransaction을 열지 않는다(멈춘 이름표·펫은 매 프레임 일이 없다).
        let mut open = false;
        let mut begin = || {
            if !open {
                open = true;
                CATransaction::begin();
                CATransaction::setDisableActions(true);
            }
        };
        for q in quads {
            let Some(surface) = self.surfaces.get(&q.sheet) else {
                continue;
            };
            let entry = match self.layers.entry(q.layer.clone()) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => {
                    begin();
                    e.insert(LayerEntry {
                        layer: new_layer(&self.root),
                        sheet: None,
                        generation: 0,
                        geometry: None,
                        looping: None,
                    })
                }
            };
            let l = &entry.layer;
            if entry.sheet.as_ref() != Some(&q.sheet) || entry.generation != surface.generation {
                begin();
                let obj: &AnyObject = (*surface.surf).as_ref();
                // SAFETY: CALayer `contents`에는 IOSurface를 넣을 수 있다(CALayer 문서).
                unsafe { l.setContents(Some(obj)) };
                entry.sheet = Some(q.sheet.clone());
                entry.generation = surface.generation;
            }
            let g = geometry(q, (surface.w, surface.h), root_h, from_bottom);
            // 바뀐 속성만 넣는다(멈춘 펫은 프레임마다 contentsRect 하나만 바뀐다).
            let old = entry.geometry;
            let changed = |r: std::ops::Range<usize>| old.is_none_or(|o| o[r.clone()] != g[r]);
            let [fx, fy, fw, fh, w, h, cx, cy, a, z] = g;
            let want_loop = q.looped.as_ref().map(|lp| {
                (
                    lp.since_ms,
                    lp.fps,
                    lp.frames.clone(),
                    lp.repeat,
                    surface.generation,
                    from_bottom,
                )
            });
            let mut force_rect = false;
            if want_loop != entry.looping {
                begin();
                let key = NSString::from_str(LOOP_KEY);
                match &q.looped {
                    Some(lp) => {
                        let anim = loop_animation(l, lp, (surface.w, surface.h), from_bottom);
                        l.addAnimation_forKey(&anim, Some(&key));
                    }
                    None => {
                        l.removeAnimationForKey(&key);
                        // 반복 동안 넣지 않은 contentsRect를 지금 프레임으로 맞춘다.
                        force_rect = true;
                    }
                }
                entry.looping = want_loop;
            }
            // 반복 중에는 레이어가 프레임을 돌린다: 모델 값은 붙일 때의 것 그대로 둔다.
            if (changed(0..4) || force_rect) && (q.looped.is_none() || old.is_none()) {
                begin();
                l.setContentsRect(CGRect::new(CGPoint::new(fx, fy), CGSize::new(fw, fh)));
            }
            if changed(4..6) {
                begin();
                l.setBounds(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h)));
            }
            if changed(6..8) {
                begin();
                l.setPosition(CGPoint::new(cx, cy));
            }
            if changed(8..9) {
                begin();
                l.setAffineTransform(CGAffineTransform {
                    a,
                    b: 0.0,
                    c: 0.0,
                    d: 1.0,
                    tx: 0.0,
                    ty: 0.0,
                });
            }
            if changed(9..10) {
                begin();
                l.setZPosition(z);
            }
            entry.geometry = Some(g);
            used.insert(&q.layer);
        }
        self.layers.retain(|id, e| {
            let keep = used.contains(id);
            if !keep {
                begin();
                e.layer.removeFromSuperlayer();
            }
            keep
        });
        if open {
            CATransaction::commit();
        }
        let effects: HashSet<&SheetId> = quads
            .iter()
            .map(|q| &q.sheet)
            .filter(|s| matches!(s, SheetId::Effect(_)))
            .collect();
        self.surfaces
            .retain(|id, _| !matches!(id, SheetId::Effect(_)) || effects.contains(id));
    }

    /// 시트 IOSurface를 (다시 쓰거나 새로 만들어) 잠그고 채운다. 잠그지 못하면 아무것도 바꾸지 않는다.
    fn write<T>(
        &mut self,
        id: SheetId,
        (w, h): (u32, u32),
        fill: impl FnOnce(&mut [u8], usize) -> Result<T, RenderError>,
    ) -> Result<T, PlatformError> {
        if w == 0 || h == 0 {
            return Err(PlatformError::EmptySize { w, h });
        }
        let reused = self.surfaces.get(&id).filter(|s| (s.w, s.h) == (w, h));
        let surf = match reused {
            Some(s) => s.surf.clone(),
            None => new_surface(w, h).ok_or(PlatformError::Create { w, h })?,
        };
        let reused = reused.is_some();
        // SAFETY: seed 포인터는 null이어도 된다. 잠근 동안만 base address를 쓴다.
        let kr = unsafe { surf.lock(IOSurfaceLockOptions::empty(), ptr::null_mut()) };
        if kr != 0 {
            return Err(PlatformError::Lock(kr));
        }
        let stride = surf.bytes_per_row();
        let len = (stride * h as usize).min(surf.alloc_size());
        // SAFETY: 잠근 IOSurface의 메모리이고 길이는 `alloc_size` 안이다. 잠금을 풀기 전에 slice를 놓는다.
        let dst = unsafe {
            std::slice::from_raw_parts_mut(surf.base_address().cast::<u8>().as_ptr(), len)
        };
        let out = fill(dst, stride);
        // SAFETY: 위에서 잠근 것을 푼다.
        unsafe { surf.unlock(IOSurfaceLockOptions::empty(), ptr::null_mut()) };
        let out = out.map_err(PlatformError::Fill);
        if out.is_err() && reused {
            // 다시 쓰던 IOSurface를 반쯤 덮었을 수 있다: 이 시트는 쓰지 않는다.
            self.surfaces.remove(&id);
        }
        let out = out?;
        self.generation += 1;
        self.surfaces.insert(
            id,
            Surface {
                surf,
                w,
                h,
                generation: self.generation,
            },
        );
        Ok(out)
    }
}

impl Drop for LayerPresenter {
    fn drop(&mut self) {
        for e in self.layers.values() {
            e.layer.removeFromSuperlayer();
        }
    }
}

/// 시트 안 사각형 `src`의 `contentsRect`(시트 `(sw, sh)`에 대한 비율, 루트가 뒤집혀 있지 않으면 y를 뒤집는다).
fn contents_rect(src: Rect, (sw, sh): (u32, u32), from_bottom: bool) -> [f64; 4] {
    let (sw, sh) = (sw as f64, sh as f64);
    let (fw, fh) = (src.w as f64 / sw, src.h as f64 / sh);
    let fx = src.x as f64 / sw;
    let fy = src.y as f64 / sh;
    let fy = if from_bottom { 1.0 - fy - fh } else { fy };
    [fx, fy, fw, fh]
}

/// `lp.frames`를 `lp.fps`로 재생하는 `contentsRect` 애니메이션. 프레임 i는 시작 뒤 [i/fps, (i+1)/fps)초에 보인다
/// (`frame_at`과 같다). 반복이 아니면 끝난 뒤 마지막 프레임에 머문다. 시작 시각은 레이어 시계로 옮긴다.
fn loop_animation(
    layer: &CALayer,
    lp: &QuadLoop,
    sheet: (u32, u32),
    from_bottom: bool,
) -> Retained<CAKeyframeAnimation> {
    let n = lp.frames.len().max(1);
    let values: Vec<Retained<NSValue>> = lp
        .frames
        .iter()
        .map(|&r| {
            let [x, y, w, h] = contents_rect(r, sheet, from_bottom);
            // SAFETY: NSRect 값 하나를 담는 NSValue를 만든다.
            unsafe { NSValue::valueWithRect(NSRect::new(CGPoint::new(x, y), CGSize::new(w, h))) }
        })
        .collect();
    let values: Vec<&AnyObject> = values.iter().map(|v| v.as_ref()).collect();
    // discrete: keyTimes는 values보다 하나 많고 0에서 1까지다.
    let times: Vec<Retained<NSNumber>> = (0..=n)
        .map(|i| NSNumber::new_f64(i as f64 / n as f64))
        .collect();
    let anim = CAKeyframeAnimation::animationWithKeyPath(Some(&NSString::from_str("contentsRect")));
    // SAFETY: contentsRect 키프레임 값은 CGRect를 담은 NSValue다.
    unsafe { anim.setValues(Some(&NSArray::from_slice(&values))) };
    anim.setKeyTimes(Some(&NSArray::from_retained_slice(&times)));
    // SAFETY: QuartzCore의 상수 문자열이다.
    anim.setCalculationMode(unsafe { kCAAnimationDiscrete });
    anim.setDuration(n as f64 / lp.fps.max(1) as f64);
    if lp.repeat {
        anim.setRepeatCount(f32::INFINITY);
    } else {
        // SAFETY: QuartzCore의 상수 문자열이다.
        anim.setFillMode(unsafe { kCAFillModeForwards });
    }
    anim.setRemovedOnCompletion(false);
    let elapsed = lp.now_ms.saturating_sub(lp.since_ms) as f64 / 1000.0;
    anim.setBeginTime(layer.convertTime_fromLayer(CACurrentMediaTime(), None) - elapsed);
    anim
}

/// 사각형 하나를 `(sw, sh)` 시트, 높이 `root_h` 루트에 놓는 값.
fn geometry(q: &Quad, sheet: (u32, u32), root_h: f64, from_bottom: bool) -> Geometry {
    let [fx, fy, fw, fh] = contents_rect(q.src, sheet, from_bottom);
    let (x, y) = q.origin_pt;
    let (w, h) = q.size_pt;
    let y = if from_bottom { root_h - y - h } else { y };
    let flip = if q.flip { -1.0 } else { 1.0 };
    [fx, fy, fw, fh, w, h, x + w / 2.0, y + h / 2.0, flip, q.z]
}

fn new_layer(root: &CALayer) -> Retained<CALayer> {
    let l = CALayer::new();
    // SAFETY: kCAFilterNearest는 QuartzCore의 상수 문자열이다.
    let nearest = unsafe { kCAFilterNearest };
    l.setMagnificationFilter(nearest);
    l.setMinificationFilter(nearest);
    root.addSublayer(&l);
    l
}

/// BGRA(premultiplied, 메모리상 `0xAARRGGBB` little-endian) IOSurface.
fn new_surface(w: u32, h: u32) -> Option<CFRetained<IOSurfaceRef>> {
    // CFString과 NSString, NSDictionary와 CFDictionary는 toll-free bridged다.
    // SAFETY: IOSurface 속성 키는 IOSurface 프레임워크의 상수 문자열이다.
    let keys: [&CFString; 4] = unsafe {
        [
            kIOSurfaceWidth,
            kIOSurfaceHeight,
            kIOSurfaceBytesPerElement,
            kIOSurfacePixelFormat,
        ]
    };
    // SAFETY: CFString은 NSString과 toll-free bridged다.
    let keys: Vec<&NSString> = keys
        .iter()
        .map(|k| unsafe { &*(*k as *const CFString).cast::<NSString>() })
        .collect();
    let vals = [
        NSNumber::new_i32(w as i32),
        NSNumber::new_i32(h as i32),
        NSNumber::new_i32(4),
        NSNumber::new_i32(i32::from_be_bytes(*b"BGRA")),
    ];
    let vals: Vec<&NSNumber> = vals.iter().map(|v| &**v).collect();
    let dict = NSDictionary::<NSString, NSNumber>::from_slices(&keys, &vals);
    // SAFETY: NSDictionary는 CFDictionary와 toll-free bridged다. 키와 값 형식은 IOSurfaceCreate가 기대하는 것과 같다.
    unsafe {
        let props = &*Retained::as_ptr(&dict).cast::<CFDictionary>();
        IOSurfaceRef::new(props)
    }
}
