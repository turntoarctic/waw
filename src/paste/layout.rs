//! 剪贴板面板的尺寸基准（参考 Paste 视频里的底部悬浮窗口）。
//! 布局与组件共用这里的数值，避免各自写一份魔法数。

pub const PANEL_WIDTH_RATIO: f32 = 0.98;
pub const PANEL_MIN_WIDTH: f32 = 860.;
pub const PANEL_SIDE_MARGIN: f32 = 16.;
pub const PANEL_BOTTOM_MARGIN: f32 = 10.;
/// 外窗圆角 = 卡片圆角 18px + 水平内边距 16px，与外层卡片同心。
pub const PANEL_RADIUS: f32 = 34.;

pub const CONTENT_PADDING_X: f32 = 16.;
pub const CONTENT_TOP_PADDING: f32 = 8.;
pub const CONTENT_BOTTOM_PADDING: f32 = 30.;

pub const HEADER_HEIGHT: f32 = 58.;
pub const CARD_WIDTH: f32 = 200.;
pub const CARD_HEIGHT: f32 = 180.;
pub const CARD_RADIUS: f32 = 18.;
pub const CARD_GAP: f32 = 12.;
/// 底栏提示已隐藏，卡片紧贴分类栏下方（只留 8px），下边距保留 toast 的空间。
pub const PANEL_HEIGHT: f32 =
    HEADER_HEIGHT + CONTENT_TOP_PADDING + CARD_HEIGHT + CONTENT_BOTTOM_PADDING;

pub const PAGE_SIZE: usize = 100;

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
