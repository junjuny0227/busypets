//! 새 펫 자리와 이름표 배치(계획 4 Task 4). 좌표는 띠 왼쪽 위 원점, y는 아래로 커지는 pt다.

/// 펫 몸 폭(1배율 픽셀). 슬라임 idle 몸은 34px이고(계획 3 변경 기록), 웅덩이·출렁임 여유를 더했다.
/// 펫끼리 겹침 판정과 띠 안쪽 한계에 쓴다.
pub const PET_W_PX: u32 = 40;
/// 걸어가던 펫이 다른 펫 옆에서 멈출 때 두 펫 몸 사이의 빈칸(pt).
pub const MIN_PET_GAP_PT: f64 = 8.0;
/// 이름표 줄 사이 간격(pt). 한 줄 위 = 이름표 높이 + 이 값.
pub const TAG_ROW_GAP_PT: f64 = 4.0;
/// 같은 줄 이름표 사이 빈칸(pt).
pub const TAG_GAP_PT: f64 = 4.0;
/// 머리 위와 이름표 아래 사이(pt).
pub const TAG_HEAD_GAP_PT: f64 = 4.0;
/// 이름표 최대 줄 수.
pub const TAG_MAX_ROWS: usize = 3;
/// 이름표를 자를 때 붙이는 말줄임.
pub const ELLIPSIS: char = '…';

/// 새 펫이 들어설 빈 자리(2026-12-17 사용자 결정: 정해진 자리가 없다). 띠 양 끝(0, `band_w`)과 다른 펫들
/// `xs` 사이의 가장 넓은 틈 가운데이고(같으면 왼쪽), `half`(펫 반폭) 안쪽으로 맞춘다. 펫이 없으면 띠 가운데다.
/// 있던 펫은 옮기지 않으므로 틈이 펫 폭보다 좁으면 겹쳐 들어선다.
pub fn free_spot(xs: &[f64], band_w: f64, half: f64) -> f64 {
    let mut edges: Vec<f64> = xs.iter().map(|x| x.clamp(0.0, band_w)).collect();
    edges.push(0.0);
    edges.push(band_w);
    edges.sort_by(f64::total_cmp);
    let (mut best, mut width) = (band_w / 2.0, f64::NEG_INFINITY);
    for w in edges.windows(2) {
        if w[1] - w[0] > width + 1e-9 {
            width = w[1] - w[0];
            best = (w[0] + w[1]) / 2.0;
        }
    }
    clamp_x(best, band_w, half)
}

/// 펫 x를 띠 안(몸이 잘리지 않게)으로. 띠가 펫보다 좁으면 가운데.
pub fn clamp_x(x: f64, band_w: f64, half: f64) -> f64 {
    if band_w <= 2.0 * half {
        band_w / 2.0
    } else {
        x.clamp(half, band_w - half)
    }
}

/// 이름표 하나의 측정값(1배율 픽셀). `ellipsized[k]`는 앞 `k`글자 + `…`의 이름표 폭이다.
#[derive(Clone, Debug)]
pub(crate) struct TagMetrics {
    pub chars: Vec<char>,
    pub full_w: u32,
    pub h: u32,
    pub ellipsized: Vec<u32>,
}

impl TagMetrics {
    pub fn new(text: &str, measure: &dyn Fn(&str) -> (u32, u32)) -> TagMetrics {
        let chars: Vec<char> = text.chars().collect();
        let (full_w, h) = measure(text);
        let ellipsized = (0..chars.len())
            .map(|k| {
                let mut s: String = chars[..k].iter().collect();
                s.push(ELLIPSIS);
                measure(&s).0
            })
            .collect();
        TagMetrics {
            chars,
            full_w,
            h,
            ellipsized,
        }
    }
}

/// 배치한 이름표: (글자, 가운데 x, 아래 y).
pub(crate) type PlacedTag = (String, f64, f64);

/// 이름표를 배치한다. `items`는 (펫 x, 머리 바로 위 이름표 아래 y, 측정값)이고 결과는 같은 순서다.
/// 1) 왼쪽 펫부터 자기 머리 위에서 가장 낮은 줄 중 앞서 둔 이름표와 겹치지 않는 줄에 온전히 둔다(겹치면 한 줄 위로).
/// 2) 그렇게 모두 들어가지 않으면(펫이 많아 띠가 좁으면) 가장 큰 펫의 머리에 맞춘 줄을 차례로 돌려 쓰고, 같은 줄 이웃 펫과의 중간까지를
///    그 이름표 칸으로 삼아 칸보다 긴 이름표를 말줄임(`…`)으로 자른다. 칸끼리 겹치지 않으므로 이름표도 겹치지 않는다.
///    `…`조차 칸에 안 들어가면 그 이름표는 None이다.
pub(crate) fn layout_tags(
    items: &[(f64, f64, &TagMetrics)],
    band_w: f64,
    scale: f64,
) -> Vec<Option<PlacedTag>> {
    let mut out = vec![None; items.len()];
    let Some(tag_h) = items.iter().map(|(_, _, m)| m.h).max() else {
        return out;
    };
    let row_h = tag_h as f64 * scale + TAG_ROW_GAP_PT;
    let base_bottom = items.iter().map(|i| i.1).fold(f64::INFINITY, f64::min);
    // 띠 위로 넘치지 않는 줄만 쓴다(최소 1줄).
    let rows = (1..=TAG_MAX_ROWS)
        .take_while(|r| base_bottom - (*r - 1) as f64 * row_h - tag_h as f64 * scale >= 0.0)
        .count()
        .max(1);
    let bottom = |r: usize| base_bottom - r as f64 * row_h;

    let mut order: Vec<usize> = (0..items.len())
        .filter(|&i| !items[i].2.chars.is_empty())
        .collect();
    order.sort_by(|&a, &b| items[a].0.total_cmp(&items[b].0).then(a.cmp(&b)));

    // 1) 온전히 넣기.
    // 둔 이름표의 (왼쪽, 오른쪽, 아래).
    let mut taken: Vec<(f64, f64, f64)> = Vec::with_capacity(order.len());
    let mut whole = Vec::with_capacity(order.len());
    for &i in &order {
        let (cx, base, m) = items[i];
        let w = m.full_w as f64 * scale;
        let left = (cx - w / 2.0).clamp(0.0, (band_w - w).max(0.0));
        let free = (0..rows).map(|r| base - r as f64 * row_h).find(|&b| {
            w <= band_w
                && taken.iter().all(|&(l, right, tb)| {
                    left >= right + TAG_GAP_PT
                        || l >= left + w + TAG_GAP_PT
                        || (tb - b).abs() >= row_h - 1e-6
                })
        });
        let Some(b) = free else {
            whole.clear();
            break;
        };
        taken.push((left, left + w, b));
        whole.push((i, m.chars.iter().collect::<String>(), left + w / 2.0, b));
    }
    if whole.len() == order.len() {
        for (i, text, cx, b) in whole {
            out[i] = Some((text, cx, b));
        }
        return out;
    }

    // 2) 줄을 돌려 쓰고 칸 안으로 자르기.
    for (n, &i) in order.iter().enumerate() {
        let r = n % rows;
        let (cx, _, m) = items[i];
        let cx = cx.clamp(0.0, band_w);
        let lo = match n.checked_sub(rows) {
            Some(p) => (items[order[p]].0.clamp(0.0, band_w) + cx) / 2.0 + TAG_GAP_PT / 2.0,
            None => 0.0,
        };
        let hi = match order.get(n + rows) {
            Some(&q) => (cx + items[q].0.clamp(0.0, band_w)) / 2.0 - TAG_GAP_PT / 2.0,
            None => band_w,
        };
        let room = hi - lo;
        let (text, w) = if m.full_w as f64 * scale <= room {
            (m.chars.iter().collect::<String>(), m.full_w as f64 * scale)
        } else {
            let Some(k) = (0..m.ellipsized.len())
                .rev()
                .find(|&k| m.ellipsized[k] as f64 * scale <= room)
            else {
                continue;
            };
            let mut text: String = m.chars[..k].iter().collect();
            text.push(ELLIPSIS);
            (text, m.ellipsized[k] as f64 * scale)
        };
        let left = (cx - w / 2.0).clamp(lo, hi - w);
        out[i] = Some((text, left + w / 2.0, bottom(r)));
    }
    out
}
