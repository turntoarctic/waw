//! 剪贴板面板的尺寸基准（参考 Paste 视频里的底部悬浮窗口）。
//! 布局与组件共用这里的数值，避免各自写一份魔法数。

pub const PANEL_WIDTH_RATIO: f32 = 0.98;
pub const PANEL_MIN_WIDTH: f32 = 860.;
pub const PANEL_SIDE_MARGIN: f32 = 16.;
pub const PANEL_BOTTOM_MARGIN: f32 = 10.;
/// 剪贴板外窗与其它窗口统一使用 16px 圆角。
pub const PANEL_RADIUS: f32 = 16.;

pub const CONTENT_PADDING_X: f32 = 20.;
pub const CONTENT_TOP_PADDING: f32 = 18.;
pub const CONTENT_BOTTOM_PADDING: f32 = 42.;

pub const HEADER_HEIGHT: f32 = 36.;
pub const CARD_WIDTH: f32 = 200.;
pub const CARD_HEIGHT: f32 = 180.;
pub const CARD_RADIUS: f32 = 18.;
pub const CARD_GAP: f32 = 10.;
/// 顶部栏再收紧后，把空间留给卡片区更舒展的上下内边距（底部同时给 toast 留位置），窗口总高度保持 276px。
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
