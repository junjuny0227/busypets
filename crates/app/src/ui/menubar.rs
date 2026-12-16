//! 메뉴바 아이템 (계획 4 Task 8). `tray-icon`(메뉴는 `muda`)으로 템플릿 아이콘과 제목을 띄우고,
//! `menu_model`의 모델을 실제 메뉴로 그린다. NSStatusItem을 objc2로 직접 만들지 않는다.
//!
//! - macOS에서는 이벤트 루프가 돈 뒤 메인 스레드에서 만들어야 하므로 winit
//!   `new_events(StartCause::Init)`에서 [`MenuBar::new`]를 부른다.
//! - 갱신(계획 1 질문 6): 열린 메뉴에서도 `set_text`로 행이 바로 바뀐다. 그래서 메뉴가 열리는 순간을
//!   잡지 않고, snapshot이 바뀔 때와 1초 tick마다 [`MenuBar::update`]에 새 모델을 넘긴다. 앞 모델과
//!   비교해 바뀐 행만 고치고, 행 수가 바뀌면 메뉴를 다시 만든다.
//! - 체크 항목은 `muda`가 누를 때 스스로 체크를 뒤집는다. 실제 상태는 모델이 정하므로 갱신 때마다
//!   모든 체크를 모델 값으로 다시 맞춘다.
#![cfg(target_os = "macos")]

use std::path::Path;
use std::sync::Arc;

use tray_icon::menu::{
    CheckMenuItem, Icon as MenuIcon, IconMenuItem, IsMenuItem, Menu, MenuEvent, MenuEventHandler,
    MenuItem as TextItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use super::menu_model::{MenuDiff, MenuId, MenuItem, MenuModel, diff};

/// 세션 행 앞 색 점의 크기(px). muda는 메뉴 아이콘을 px = pt로 그린다.
const DOT_PX: u32 = 12;
/// 팔레트에 없는 색 번호의 점 색.
const DOT_FALLBACK: u32 = 0x8a8a8a;
/// 충돌 카드 세부 행의 들여쓰기.
const DETAIL_INDENT: &str = "    ";

/// 모델 행 하나에 대응하는 muda 항목.
enum Row {
    /// Header, Action
    Text(TextItem),
    /// Conflict: 제목 행과 세부 행
    Pair(TextItem, TextItem),
    /// Session: 색 점 + 한 줄
    Dot(IconMenuItem),
    Check(CheckMenuItem),
    Sub(Submenu, Vec<Row>),
    /// 구분선(고칠 것이 없다. 항목은 메뉴가 들고 있다)
    Sep,
}

/// 메뉴바 아이템과 그 메뉴.
pub struct MenuBar {
    tray: TrayIcon,
    rows: Vec<Row>,
    model: MenuModel,
    title: String,
    /// 에이전트 색 번호 → 점 색(`0xRRGGBB`). 펫 팩의 에이전트 팔레트에서 조립 쪽이 정한다.
    dot_colors: Vec<u32>,
}

impl MenuBar {
    /// 메뉴바 아이템을 만든다. `icon_png`는 RGBA8 템플릿 아이콘(`assets/icons/menubar-template@2x.png`,
    /// 2배율로 그린다). 메인 스레드에서, 이벤트 루프가 돈 뒤(`StartCause::Init`)에 부른다.
    pub fn new(
        icon_png: &Path,
        title: &str,
        model: MenuModel,
        dot_colors: Vec<u32>,
    ) -> Result<MenuBar, String> {
        let icon = load_template_icon(icon_png)?;
        let menu = Menu::new();
        let rows = build_rows(&model.items, &dot_colors, &|item| menu.append(item))?;
        let tray = TrayIconBuilder::new()
            .with_icon_templated(icon)
            .with_title(title)
            .with_menu(Box::new(menu))
            .build()
            .map_err(|e| format!("메뉴바 아이템을 만들지 못함: {e}"))?;
        Ok(MenuBar {
            tray,
            rows,
            model,
            title: title.to_string(),
            dot_colors,
        })
    }

    /// 메뉴 동작을 받을 함수. 정보 행처럼 동작이 없는 행은 부르지 않는다.
    /// 조립 쪽은 여기서 `EventLoopProxy::send_event`로 메인 루프에 넘긴다.
    pub fn set_handler(f: impl Fn(MenuId) + Send + Sync + 'static) {
        let handler: MenuEventHandler = Arc::new(move |e: MenuEvent| {
            if let Some(id) = MenuId::from_key(e.id().as_ref()) {
                f(id);
            }
        });
        MenuEvent::set_event_handler(Some(handler));
    }

    /// 제목과 메뉴를 새 모델로 고친다. 구조가 같으면 바뀐 행만, 아니면 메뉴를 다시 만든다.
    pub fn update(&mut self, title: &str, model: MenuModel) -> Result<(), String> {
        if title != self.title {
            self.tray.set_title(Some(title));
            self.title = title.to_string();
        }
        match diff(&self.model, &model) {
            MenuDiff::Rebuild => {
                let menu = Menu::new();
                self.rows = build_rows(&model.items, &self.dot_colors, &|item| menu.append(item))?;
                self.tray.set_menu(Some(Box::new(menu)));
            }
            MenuDiff::Patch(paths) => {
                for path in paths {
                    self.patch(&model, &path);
                }
            }
        }
        sync_checks(&self.rows, &model.items);
        self.model = model;
        Ok(())
    }

    /// 체크를 지금 모델 값으로 다시 맞춘다. 메뉴 동작 뒤마다 부른다: 모델이 그대로면(동작이 아무것도 바꾸지
    /// 못했을 때) [`MenuBar::update`]가 불리지 않아 `muda`가 뒤집은 체크가 남는다.
    pub fn resync_checks(&self) {
        sync_checks(&self.rows, &self.model.items);
    }

    /// 지금 보이는 모델.
    pub fn model(&self) -> &MenuModel {
        &self.model
    }

    fn patch(&self, model: &MenuModel, path: &[usize]) {
        let (row, item) = match *path {
            [i] => (&self.rows[i], &model.items[i]),
            [i, j] => match (&self.rows[i], &model.items[i]) {
                (Row::Sub(_, rows), MenuItem::Submenu { items, .. }) => (&rows[j], &items[j]),
                _ => return,
            },
            _ => return,
        };
        apply(row, item, &self.dot_colors);
    }
}

/// 같은 모양의 행에 새 문구·상태를 넣는다.
fn apply(row: &Row, item: &MenuItem, colors: &[u32]) {
    match (row, item) {
        (Row::Text(t), MenuItem::Header(text)) => t.set_text(text),
        (Row::Text(t), MenuItem::Action { label, enabled, .. }) => {
            t.set_text(label);
            t.set_enabled(*enabled);
        }
        (Row::Pair(a, b), MenuItem::Conflict { title, detail }) => {
            a.set_text(title);
            b.set_text(format!("{DETAIL_INDENT}{detail}"));
        }
        (
            Row::Dot(d),
            MenuItem::Session {
                color,
                text,
                detail,
            },
        ) => {
            d.set_text(session_line(text, detail));
            d.set_icon(Some(dot_icon(*color, colors)));
        }
        (
            Row::Check(c),
            MenuItem::Toggle {
                label,
                checked,
                enabled,
                ..
            },
        ) => {
            c.set_text(label);
            c.set_checked(*checked);
            c.set_enabled(*enabled);
        }
        (Row::Sub(s, _), MenuItem::Submenu { label, .. }) => s.set_text(label),
        _ => {}
    }
}

/// muda는 누른 체크 항목을 스스로 뒤집는다. 모델 값으로 다시 맞춘다.
fn sync_checks(rows: &[Row], items: &[MenuItem]) {
    for (row, item) in rows.iter().zip(items) {
        match (row, item) {
            (Row::Check(c), MenuItem::Toggle { checked, .. }) if c.is_checked() != *checked => {
                c.set_checked(*checked);
            }
            (Row::Sub(_, rows), MenuItem::Submenu { items, .. }) => sync_checks(rows, items),
            _ => {}
        }
    }
}

fn session_line(text: &str, detail: &str) -> String {
    format!("{text} — {detail}")
}

type Append<'a> = dyn Fn(&dyn IsMenuItem) -> tray_icon::menu::Result<()> + 'a;

/// 모델 행들을 만들어 `append`로 붙인다. 정보 행(Header, Conflict, Session)은 누를 수 없게 둔다.
fn build_rows(items: &[MenuItem], colors: &[u32], append: &Append) -> Result<Vec<Row>, String> {
    let err = |e: tray_icon::menu::Error| format!("메뉴 항목을 붙이지 못함: {e}");
    let mut rows = Vec::with_capacity(items.len());
    for item in items {
        let row = match item {
            MenuItem::Header(text) => {
                let t = TextItem::new(text, false, None);
                append(&t).map_err(err)?;
                Row::Text(t)
            }
            MenuItem::Conflict { title, detail } => {
                let a = TextItem::new(title, false, None);
                let b = TextItem::new(format!("{DETAIL_INDENT}{detail}"), false, None);
                append(&a).map_err(err)?;
                append(&b).map_err(err)?;
                Row::Pair(a, b)
            }
            MenuItem::Session {
                color,
                text,
                detail,
            } => {
                let d = IconMenuItem::new(
                    session_line(text, detail),
                    false,
                    Some(dot_icon(*color, colors)),
                    None,
                );
                append(&d).map_err(err)?;
                Row::Dot(d)
            }
            MenuItem::Toggle {
                id,
                label,
                checked,
                enabled,
            } => {
                let c = CheckMenuItem::with_id(id.key(), label, *enabled, *checked, None);
                append(&c).map_err(err)?;
                Row::Check(c)
            }
            MenuItem::Action { id, label, enabled } => {
                let t = TextItem::with_id(id.key(), label, *enabled, None);
                append(&t).map_err(err)?;
                Row::Text(t)
            }
            MenuItem::Submenu { label, items } => {
                let s = Submenu::new(label, true);
                let children = build_rows(items, colors, &|child| s.append(child))?;
                append(&s).map_err(err)?;
                Row::Sub(s, children)
            }
            MenuItem::Separator => {
                let p = PredefinedMenuItem::separator();
                append(&p).map_err(err)?;
                Row::Sep
            }
        };
        rows.push(row);
    }
    Ok(rows)
}

/// 에이전트 색 점(가장자리를 부드럽게 한 원).
fn dot_icon(color: u8, colors: &[u32]) -> MenuIcon {
    let rgb = colors.get(color as usize).copied().unwrap_or(DOT_FALLBACK);
    let [_, r, g, b] = rgb.to_be_bytes();
    let n = DOT_PX as usize;
    let c = (DOT_PX as f32 - 1.0) / 2.0;
    let radius = DOT_PX as f32 / 2.0 - 1.0;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let a = (radius + 0.5 - d).clamp(0.0, 1.0);
            rgba[(y * n + x) * 4..][..4].copy_from_slice(&[r, g, b, (a * 255.0).round() as u8]);
        }
    }
    MenuIcon::from_rgba(rgba, DOT_PX, DOT_PX).expect("점 아이콘 크기는 상수다")
}

/// RGBA8 PNG 템플릿 아이콘을 2배율 아이콘으로 읽는다(템플릿은 알파만 쓴다).
fn load_template_icon(path: &Path) -> Result<Icon, String> {
    let head = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // PNG IHDR: 8바이트 서명 + 길이 4 + "IHDR" 4 뒤에 너비, 높이(big endian).
    let (w, h) = match head.get(16..24) {
        Some(b) if head.starts_with(b"\x89PNG\r\n\x1a\n") => (
            u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            u32::from_be_bytes([b[4], b[5], b[6], b[7]]),
        ),
        _ => return Err(format!("{}: PNG가 아님", path.display())),
    };
    let mut bgra = vec![0u8; w as usize * h as usize * 4];
    pet_render::decode_into(path, &mut bgra, w as usize * 4).map_err(|e| e.to_string())?;
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    Icon::from_rgba_with_scale(bgra, w, h, 2.0).map_err(|e| format!("{}: {e}", path.display()))
}
