//! 剪贴板面板的专用深色视觉令牌。
//!
//! 工具箱仍使用 gpui-kit 的亮色主题；只有悬浮的剪贴板窗口有自己的深色外观，
//! 因此这里不修改全局主题，只集中管理该窗口的配色。

use gpui_kit::component::Theme;
use gpui_kit::{App, Background, Hsla, linear_color_stop, linear_gradient, rgba};

use crate::paste::ClipKind;

pub const PANEL: u32 = 0x14161FF7;
pub const SURFACE_3: u32 = 0x292F3EFF;
pub const SEARCH_BG: u32 = 0x1C202BFF;
pub const IMAGE_WELL: u32 = 0x0F1118FF;

pub const TEXT_PRIMARY: u32 = 0xF4F5F8FF;
pub const TEXT_SECONDARY: u32 = 0xC7CCDAFF;
pub const TEXT_MUTED: u32 = 0x989EB2FF;
pub const TEXT_FAINT: u32 = 0x6F758BFF;

pub const BORDER: u32 = 0xFFFFFF17;
pub const BORDER_STRONG: u32 = 0xFFFFFF2B;
pub const BORDER_SOFT: u32 = 0xFFFFFF0C;
pub const HOVER: u32 = 0xFFFFFF0C;

pub const ACCENT: u32 = 0x8B7CFFFF;
pub const ACCENT_LIGHT: u32 = 0xC6BFFFFF;
pub const ACCENT_SOFT: u32 = 0x8B7CFF24;
pub const ACCENT_BORDER: u32 = 0x9B8EFFB3;
pub const ACCENT_GLOW: u32 = 0x8B7CFF42;
pub const SELECTION: u32 = 0x8B7CFF66;

pub const AMBER: u32 = 0xFFC66DFF;
pub const DANGER: u32 = 0xFF8A8AFF;
pub const DANGER_BG: u32 = 0x2B1B1FF2;
pub const DANGER_BORDER: u32 = 0xFF8A8A5C;
pub const SUCCESS: u32 = 0x8CEBC0FF;
pub const SUCCESS_BG: u32 = 0x12251DF2;
pub const SUCCESS_BORDER: u32 = 0x6EE7A85C;

pub const KEYCAP_BG: u32 = 0x252A39FF;
pub const KEYCAP_BORDER: u32 = 0xFFFFFF1F;

#[derive(Clone, Copy)]
pub struct KindPalette {
    pub accent: u32,
    pub soft: u32,
    pub card_from: u32,
    pub card_to: u32,
    pub selected_from: u32,
    pub selected_to: u32,
}

pub fn kind_palette(kind: ClipKind) -> KindPalette {
    match kind {
        ClipKind::Text => KindPalette {
            accent: 0x7DD3FCFF,
            soft: 0x7DD3FC1F,
            card_from: 0x1D2838FF,
            card_to: 0x181C27FF,
            selected_from: 0x263953FF,
            selected_to: 0x1E2535FF,
        },
        ClipKind::RichText => KindPalette {
            accent: 0xC4B5FDFF,
            soft: 0xC4B5FD1F,
            card_from: 0x252137FF,
            card_to: 0x1C1C2AFF,
            selected_from: 0x352D54FF,
            selected_to: 0x24233AFF,
        },
        ClipKind::Link => KindPalette {
            accent: 0x86C5FFFF,
            soft: 0x86C5FF20,
            card_from: 0x1C2A40FF,
            card_to: 0x181F2EFF,
            selected_from: 0x263C5DFF,
            selected_to: 0x1D2639FF,
        },
        ClipKind::Image => KindPalette {
            accent: 0xF5B6E5FF,
            soft: 0xF5B6E51F,
            card_from: 0x2B2235FF,
            card_to: 0x1D1C2AFF,
            selected_from: 0x3F2F51FF,
            selected_to: 0x252236FF,
        },
    }
}

/// 输入框的光标和选区仍来自 gpui-kit 的全局主题，而全局主题是亮色。
/// 只调整这两个前景色，让它们在亮色工具箱和深色搜索框里都清晰可见。
pub fn install_shared_input_accents(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.colors.caret = ink(ACCENT);
        theme.colors.selection = ink(SELECTION);
    });
}

/// 把十六进制 RGBA 转成需要 `Hsla` 的 API（BoxShadow / ThemeColor）可用的颜色。
pub fn ink(hex: u32) -> Hsla {
    rgba(hex).into()
}

/// 两段式线性渐变。gpui 的 `linear_gradient` 只接受 `LinearColorStop`，不能直接传 Rgba。
pub fn gradient(angle: f32, from: u32, to: u32) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(rgba(from), 0.),
        linear_color_stop(rgba(to), 1.),
    )
}
