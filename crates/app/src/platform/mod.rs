//! OS 연결부. macOS 구현만 있다(`macos`). 다른 모듈은 여기 타입만 본다.

#[cfg(target_os = "macos")]
pub mod macos;

/// 오버레이 창이 이벤트 루프에 보내는 이벤트.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverlayEvent {
    /// 창 안 클릭. 띠 왼쪽 위가 원점인 pt 좌표다(y는 아래로 커진다).
    Click { x_pt: f64, y_pt: f64 },
}

/// 주 모니터 아래 띠의 자리.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandGeometry {
    /// 띠 왼쪽 아래 모서리(AppKit 전역 좌표, pt. 주 모니터 왼쪽 아래가 원점).
    pub origin_pt: (f64, f64),
    /// (폭, 높이) pt.
    pub size_pt: (f64, f64),
    /// 주 모니터의 배율(pt 하나의 물리 픽셀 수).
    pub scale_factor: f64,
}
