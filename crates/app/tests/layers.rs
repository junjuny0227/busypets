//! 펫 레이어 확인(계획 4 Task 7, macOS에서만). AppKit 창은 메인 스레드에서만 만들 수 있으므로
//! `harness = false`로 `main()`에서 차례로 확인한다. 화면 세션이 없으면 `BUSYPETS_SKIP_GUI_TESTS=1`로 건너뛴다.

#[cfg(target_os = "macos")]
mod macos {
    use std::path::PathBuf;

    use busypets::platform::OverlayEvent;
    use busypets::platform::macos::layers::LayerPresenter;
    use busypets::platform::macos::overlay::OverlayWindow;
    use busypets::ui::overlay_view::{LayerId, Quad, QuadLoop, SheetId};
    use objc2::MainThreadMarker;
    use objc2_quartz_core::{CATransaction, kCAFilterNearest};
    use pet_core::event::{AgentId, SessionKey};
    use pet_render::{BodyMask, PaletteMap, PetAnim, Rect, compose_into, load_pack};
    use winit::event_loop::EventLoop;
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("harness = false라 메인 스레드다");
        let event_loop = EventLoop::<OverlayEvent>::with_user_event()
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false)
            .with_default_menu(false)
            .build()
            .expect("event loop");
        let overlay = OverlayWindow::new(mtm, event_loop.create_proxy());
        overlay.place_bottom_band(200.0).expect("화면");
        let mut p = LayerPresenter::new(overlay.root_layer());
        pet_layers_use_nearest_and_no_actions(&mut p);
        state_change_reuses_same_size_surface(&mut p);
        steady_loop_runs_on_the_layer(&mut p);
        drop(p);
        drop(overlay);
        println!("layers: 3 passed");
    }

    fn key(id: &str) -> SessionKey {
        SessionKey {
            agent: AgentId::Claude,
            id: id.to_string(),
        }
    }

    fn quad(k: &SessionKey, x: f64) -> Quad {
        Quad {
            layer: LayerId::Pet(k.clone()),
            sheet: SheetId::Pet(k.clone()),
            src: Rect {
                x: 0,
                y: 0,
                w: 4,
                h: 4,
            },
            origin_pt: (x, 100.0),
            size_pt: (8.0, 8.0),
            flip: false,
            z: 0.0,
            looped: None,
        }
    }

    fn pet_layers_use_nearest_and_no_actions(p: &mut LayerPresenter) {
        let k = key("nearest");
        p.upload_pet(&k, (8, 4), |dst, stride| {
            for row in dst.chunks_mut(stride).take(4) {
                row[..32].fill(0xff);
            }
            Ok(BodyMask::new(8, 4))
        })
        .expect("upload");
        p.present(&[quad(&k, 10.0)]);
        CATransaction::flush();
        let layer = p.layer(&LayerId::Pet(k.clone())).expect("pet layer");
        // SAFETY: kCAFilterNearest는 QuartzCore의 상수 문자열이다.
        let nearest = unsafe { kCAFilterNearest };
        assert_eq!(&*layer.magnificationFilter(), nearest);
        assert_eq!(&*layer.minificationFilter(), nearest);
        // 한 번 화면에 올라간 레이어를 옮겨도 암묵 애니메이션이 붙지 않는다(setDisableActions).
        p.present(&[quad(&k, 40.0)]);
        let anims = layer.animationKeys().map_or(0, |a| a.count());
        assert_eq!(anims, 0, "암묵 애니메이션: {:?}", layer.animationKeys());
        let f = layer.frame();
        assert_eq!((f.origin.x, f.size.width, f.size.height), (40.0, 8.0, 8.0));
        // 시트 안 사각형은 시트(8×4) 크기에 대한 비율이다.
        assert_eq!(layer.contentsRect().size.width, 0.5);
        // quads에 없는 레이어는 지운다.
        p.present(&[]);
        assert_eq!(p.layer_count(), 0);
        assert!(layer.superlayer().is_none());
        p.release(&SheetId::Pet(k));
    }

    fn steady_loop_runs_on_the_layer(p: &mut LayerPresenter) {
        let k = key("loop");
        p.upload_pet(&k, (8, 4), |dst, stride| {
            for row in dst.chunks_mut(stride).take(4) {
                row[..32].fill(0xff);
            }
            Ok(BodyMask::new(8, 4))
        })
        .expect("upload");
        let frames = vec![
            Rect {
                x: 0,
                y: 0,
                w: 4,
                h: 4,
            },
            Rect {
                x: 4,
                y: 0,
                w: 4,
                h: 4,
            },
        ];
        let looped = |since_ms| Quad {
            looped: Some(QuadLoop {
                since_ms,
                now_ms: since_ms + 100,
                fps: 12,
                frames: frames.clone(),
                repeat: true,
            }),
            ..quad(&k, 10.0)
        };
        let key_name = "busypets.loop";
        let keys = |l: &objc2_quartz_core::CALayer| -> Vec<String> {
            l.animationKeys()
                .map(|a| a.iter().map(|s| s.to_string()).collect())
                .unwrap_or_default()
        };
        // 멈춘 펫의 반복은 레이어의 키프레임 애니메이션 하나가 돌린다.
        p.present(&[looped(1_000)]);
        let layer = p.layer(&LayerId::Pet(k.clone())).expect("pet layer");
        assert_eq!(keys(&layer), [key_name]);
        // 같은 반복을 다시 놓아도 하나뿐이다.
        p.present(&[looped(1_000)]);
        assert_eq!(keys(&layer), [key_name]);
        // 무대가 다시 프레임을 돌리면 애니메이션을 떼고 지금 프레임을 넣는다.
        let mut next = quad(&k, 10.0);
        next.src.x = 4;
        p.present(&[next]);
        assert!(keys(&layer).is_empty(), "{:?}", keys(&layer));
        assert_eq!(layer.contentsRect().origin.x, 0.5);
        p.present(&[]);
        p.release(&SheetId::Pet(k));
    }

    fn state_change_reuses_same_size_surface(p: &mut LayerPresenter) {
        let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let pack = load_pack(&assets.join("pets/slime")).expect("slime pack");
        let size = |a: PetAnim| pack.sheets[&a].meta.size;
        // 크기가 같은 두 상태와 다른 한 상태.
        let (a, b) = PetAnim::ALL
            .iter()
            .flat_map(|&a| PetAnim::ALL.iter().map(move |&b| (a, b)))
            .find(|&(a, b)| {
                a != b
                    && pack.sheets.contains_key(&a)
                    && pack.sheets.contains_key(&b)
                    && size(a) == size(b)
            })
            .expect("같은 크기의 두 시트");
        let c = *PetAnim::ALL
            .iter()
            .find(|&&c| pack.sheets.contains_key(&c) && size(c) != size(a))
            .expect("크기가 다른 시트");
        let k = key("reuse");
        let map = PaletteMap::for_color(&pack, 1);
        let upload = |p: &mut LayerPresenter, anim: PetAnim| {
            let sheet = &pack.sheets[&anim];
            let glow = sheet.glow_png[1].clone();
            p.upload_pet(&k, sheet.meta.size, |dst, stride| {
                compose_into(&sheet.color_png, glow.as_deref(), &map, dst, stride)
            })
            .expect("compose into IOSurface")
        };
        let mask_a = upload(p, a);
        assert!(mask_a.bits.iter().any(|&w| w != 0), "몸 픽셀이 있다");
        let id = SheetId::Pet(k.clone());
        let first = p.surface_id(&id).expect("surface");
        upload(p, b);
        assert_eq!(
            p.surface_id(&id),
            Some(first),
            "{a:?} → {b:?}: 같은 크기면 다시 쓴다"
        );
        upload(p, c);
        let third = p.surface_id(&id).expect("surface");
        assert_ne!(third, first, "{c:?}: 크기가 다르면 새로 만든다");
        p.release(&id);
        assert!(!p.has_sheet(&id));
    }
}

fn main() {
    if std::env::var_os("BUSYPETS_SKIP_GUI_TESTS").is_some_and(|v| v == "1") {
        println!("layers: skipped (BUSYPETS_SKIP_GUI_TESTS=1)");
        return;
    }
    #[cfg(target_os = "macos")]
    macos::run();
}
