use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled, div, px, rgba,
};

use super::theme::*;

pub fn icon(name: IconName, size: f32) -> Icon {
    Icon::new(name).with_size(px(size))
}

pub fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: IconName,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(34.))
        .flex_1()
        .min_w(px(0.))
        .rounded(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .bg(rgba(SURFACE_3))
        .border_1()
        .border_color(rgba(BORDER_STRONG))
        .text_color(rgba(TEXT_PRIMARY))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| style.bg(rgba(0xEFE4D2FF)).border_color(rgba(0x3C302050)))
        .active(|style| style.bg(rgba(0xD8C9B3FF)))
        .child(icon(icon_name, 14.))
        .child(label.into())
}
