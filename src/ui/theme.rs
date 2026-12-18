//! 剪贴板面板的暖色浅色主题令牌（参考 Paste 的奶油色悬浮面板）。
//!
//! 工具箱仍使用 gpui-kit 的亮色主题；只有悬浮的剪贴板窗口有自己的暖色外观，
//! 因此这里不修改全局主题，只集中管理该窗口的配色。

use gpui_kit::component::Theme;
use gpui_kit::{App, Background, Hsla, linear_color_stop, linear_gradient, rgba};

use crate::paste::ClipKind;

/// 无色透明面板：只有极淡的中性白高光，主背景由 DWM acrylic backdrop 提供模糊与层次。
pub const PANEL: u32 = 0xFFFFFF26;
/// 设置 / 详情独立窗口的无色亚克力表面（白但无色相；卡片/菜单仍用不透明 `CARD_BODY`）。
pub const WINDOW_SURFACE: u32 = 0xFFFFFF99;
pub const PANEL_BORDER: u32 = 0xFFFFFFC7;
pub const SURFACE_3: u32 = 0xFFFFFF4D;
pub const SEARCH_BG: u32 = 0xFFFFFF40;
pub const ACTIVE_PILL_BG: u32 = 0xFFFFFF59;
pub const CARD_BODY: u32 = 0xFFFDF9FF;

pub const TEXT_PRIMARY: u32 = 0x2B2620FF;
pub const TEXT_SECONDARY: u32 = 0x5D5246FF;
pub const TEXT_MUTED: u32 = 0x877968FF;
pub const TEXT_FAINT: u32 = 0xA29380FF;

pub const BORDER: u32 = 0x3C302020;
pub const BORDER_STRONG: u32 = 0x3C30203D;
pub const BORDER_SOFT: u32 = 0x3C302014;
pub const HOVER: u32 = 0x3C302012;

pub const ACCENT: u32 = 0x168CF0FF;
pub const ACCENT_LIGHT: u32 = 0x0F78D4FF;
pub const ACCENT_SOFT: u32 = 0x168CF020;
pub const ACCENT_GLOW: u32 = 0x168CF040;
pub const SELECTION: u32 = 0x168CF04D;

pub const DANGER: u32 = 0xC83745FF;
pub const DANGER_BG: u32 = 0xFBEDEAFF;
pub const DANGER_BORDER: u32 = 0xD5535D66;
pub const SUCCESS: u32 = 0x1F7A4DFF;
pub const SUCCESS_BG: u32 = 0xE8F5EAFF;
pub const SUCCESS_BORDER: u32 = 0x3DA16566;

/// 顶部分类标签的彩色圆点：文本绿、链接红、图片橙、收藏蓝、全部棕。
pub const DOT_TEXT: u32 = 0x45C95AFF;
pub const DOT_LINK: u32 = 0xF23B55FF;
pub const DOT_IMAGE: u32 = 0xF39A32FF;
pub const DOT_PINNED: u32 = 0x1B97F3FF;
pub const DOT_ALL: u32 = 0x8C7A65FF;

/// 自定义分类圆点可选颜色；数据库里只存 palette index。
pub const CATEGORY_COLORS: [u32; 12] = [
    DOT_TEXT, DOT_LINK, DOT_IMAGE, DOT_PINNED, 0x8B5CF6FF, // 紫
    0x14B8A6FF, // 青绿
    0xEC4899FF, // 粉
    0xEAB308FF, // 黄
    0x6366F1FF, // 靛
    0x84CC16FF, // 青柠
    0x06B6D4FF, // 天蓝
    0x64748BFF, // 灰蓝
];

pub fn category_palette_color(index: u8) -> u32 {
    CATEGORY_COLORS[(index as usize) % CATEGORY_COLORS.len()]
}

#[derive(Clone, Copy)]
pub struct KindPalette {
    pub from: u32,
    pub to: u32,
}

/// 卡片头部的高饱和渐变色。与视频一致，同一种类型也会根据来源/条目
/// 出现不同的头部颜色（例如链接卡片有绿、蓝、橙、黑四种变体）。
pub fn kind_palette(kind: ClipKind, variant: u64) -> KindPalette {
    let v = variant % 4;
    match kind {
        ClipKind::Link => match v {
            0 => KindPalette {
                from: 0x49DA66FF,
                to: 0x27C64AFF,
            },
            1 => KindPalette {
                from: 0x1D9DF7FF,
                to: 0x0B87E8FF,
            },
            2 => KindPalette {
                from: 0xF4A13CFF,
                to: 0xED8923FF,
            },
            _ => KindPalette {
                from: 0x35322FFF,
                to: 0x1E1C1BFF,
            },
        },
        ClipKind::Text => {
            if v == 2 {
                KindPalette {
                    from: 0xF5AE4BFF,
                    to: 0xED922CFF,
                }
            } else {
                KindPalette {
                    from: 0xF8D547FF,
                    to: 0xEFC328FF,
                }
            }
        }
        ClipKind::RichText => KindPalette {
            from: if v == 3 { 0xF8D547FF } else { 0xF3A33EFF },
            to: if v == 3 { 0xEFC328FF } else { 0xEB8627FF },
        },
        ClipKind::Image => {
            if v == 1 {
                KindPalette {
                    from: 0xF05280FF,
                    to: 0xE2386AFF,
                }
            } else {
                KindPalette {
                    from: 0xF74963FF,
                    to: 0xE72D4BFF,
                }
            }
        }
        ClipKind::Color => KindPalette {
            from: 0x9B6DF3FF,
            to: 0x7C4DDBFF,
        },
        ClipKind::Email => KindPalette {
            from: 0x38BDF8FF,
            to: 0x0E9CD9FF,
        },
        ClipKind::Phone => KindPalette {
            from: 0x18B98BFF,
            to: 0x07966EFF,
        },
        ClipKind::Path => KindPalette {
            from: 0x64748BFF,
            to: 0x475569FF,
        },
        ClipKind::Json => KindPalette {
            from: 0xEC4899FF,
            to: 0xD12678FF,
        },
    }
}

/// 输入框光标和选区来自 gpui-kit 的全局亮色主题；这里把强调色调成
/// 蓝色系，让它们在奶油色面板和浅色输入框里都自然。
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
