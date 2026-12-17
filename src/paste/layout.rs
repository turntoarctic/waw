//! 剪贴板面板的尺寸基准。布局与组件共用这里的数值，避免各自写一份魔法数。

pub const CONTENT_PADDING_X: f32 = 16.;

pub const HEADER_HEIGHT: f32 = 48.;
pub const CONTENT_HEIGHT: f32 = 188.;
pub const FOOTER_HEIGHT: f32 = 34.;
pub const PANEL_HEIGHT: f32 = HEADER_HEIGHT + CONTENT_HEIGHT + FOOTER_HEIGHT;
pub const OVERLAY_HEIGHT: f32 = PANEL_HEIGHT;

pub const CARD_WIDTH: f32 = 214.;
pub const CARD_HEIGHT: f32 = 154.;
pub const CARD_GAP: f32 = 10.;
pub const PAGE_SIZE: usize = 100;

/// 低于这个逻辑宽度时，头部搜索框和底栏使用更紧凑的版本。
pub const COMPACT_BELOW_WIDTH: f32 = 900.;

/// 窗口宽度完全跟随主显示器宽度（贴齐左右/顶部边缘，不留透明外间距）；
/// 卡片数量变化时窗口宽度保持不变，由卡片轨道滚动承载。
pub fn overlay_width_for_screen(display_width: f32) -> f32 {
    display_width.max(1.)
}

#[cfg(target_os = "macos")]
pub const MOD_KEY: &str = "⌘";
#[cfg(not(target_os = "macos"))]
pub const MOD_KEY: &str = "Ctrl";
