//! 剪贴板面板的尺寸基准（参考 Paste 视频里的底部悬浮窗口）。
//! 布局与组件共用这里的数值，避免各自写一份魔法数。

pub const PANEL_WIDTH_RATIO: f32 = 0.98;
pub const PANEL_MIN_WIDTH: f32 = 860.;
pub const PANEL_SIDE_MARGIN: f32 = 16.;
pub const PANEL_BOTTOM_MARGIN: f32 = 10.;
pub const PANEL_RADIUS: f32 = 24.;

pub const CONTENT_PADDING_X: f32 = 16.;
pub const CONTENT_PADDING_Y: f32 = 16.;

pub const HEADER_HEIGHT: f32 = 58.;
pub const CARD_WIDTH: f32 = 200.;
pub const CARD_HEIGHT: f32 = 180.;
pub const CARD_RADIUS: f32 = 18.;
pub const CARD_GAP: f32 = 12.;
pub const CONTENT_HEIGHT: f32 = CARD_HEIGHT + CONTENT_PADDING_Y * 2.;
pub const FOOTER_HEIGHT: f32 = 30.;
pub const PANEL_HEIGHT: f32 = HEADER_HEIGHT + CONTENT_HEIGHT + FOOTER_HEIGHT;

pub const PAGE_SIZE: usize = 100;

/// 低于这个逻辑宽度时，底栏使用更紧凑的版本。
pub const COMPACT_BELOW_WIDTH: f32 = 900.;

/// 悬浮窗口宽度跟随主显示器：约为屏幕宽度的 98%，
/// 小屏时至少保留 860px 的可用宽度，但最多贴齐左右各 16px 的屏幕边距。
pub fn overlay_width_for_screen(display_width: f32) -> f32 {
    if display_width <= 320. {
        return display_width.max(1.);
    }
    let preferred = (display_width * PANEL_WIDTH_RATIO)
        .max(PANEL_MIN_WIDTH)
        .round();
    preferred.min((display_width - PANEL_SIDE_MARGIN * 2.).floor())
}

#[cfg(target_os = "macos")]
pub const MOD_KEY: &str = "⌘";
#[cfg(not(target_os = "macos"))]
pub const MOD_KEY: &str = "Ctrl";
