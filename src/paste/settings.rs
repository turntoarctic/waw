//! 设置窗口：管理自定义分类（重命名、删除）。

use std::sync::{Arc, Mutex};

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Div, ElementId, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, rgba,
};

use super::model::Filter;
use crate::overlay::Overlay;
use crate::store::Store;
use crate::ui::theme::*;
use crate::ui::widgets::icon;

pub struct SettingsView {
    overlay: Arc<Mutex<Overlay>>,
    rename_input: Entity<InputState>,
    rename_target: Option<i64>,
    message: Option<SharedString>,
    _subscription: Subscription,
}

fn category_color(id: i64) -> u32 {
    match id.rem_euclid(4) {
        0 => DOT_TEXT,
        1 => DOT_LINK,
        2 => DOT_IMAGE,
        _ => DOT_PINNED,
    }
}

fn small_button(
    id: impl Into<ElementId>,
    label: &'static str,
    icon_name: IconName,
    danger: bool,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .h(px(28.))
        .px(px(8.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(4.))
        .flex_shrink_0()
        .cursor_pointer()
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM);
    if danger {
        button = button
            .text_color(rgba(DANGER))
            .bg(rgba(DANGER_BG))
            .hover(|style| style.bg(rgba(0xF4DCD5FF)));
    } else {
        button = button
            .text_color(rgba(TEXT_SECONDARY))
            .bg(rgba(SURFACE_3))
            .hover(|style| style.bg(rgba(0xEFE4D2FF)).text_color(rgba(TEXT_PRIMARY)));
    }
    button.child(icon(icon_name, 13.)).child(label)
}

impl SettingsView {
    pub fn new(overlay: Arc<Mutex<Overlay>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rename_input = cx.new(|cx| InputState::new(window, cx).placeholder("分类名称"));
        let subscription = cx.subscribe(
            &rename_input,
            move |this: &mut SettingsView,
                  state: Entity<InputState>,
                  event: &InputEvent,
                  cx: &mut Context<SettingsView>| {
                match event {
                    InputEvent::PressEnter { .. } if this.rename_target.is_some() => {
                        let name = state.read(cx).value().to_string();
                        this.commit_rename(&name, cx);
                    }
                    InputEvent::Change if this.rename_target.is_some() => cx.notify(),
                    _ => {}
                }
            },
        );
        Self {
            overlay,
            rename_input,
            rename_target: None,
            message: None,
            _subscription: subscription,
        }
    }

    fn refresh_clipboard(&self, cx: &mut Context<Self>) {
        let handle = self.overlay.lock().unwrap().window;
        if let Some(handle) = handle {
            let _ = handle.update(cx, |_, window, _| window.refresh());
        }
    }

    fn begin_rename(&mut self, id: i64, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.rename_target = Some(id);
        self.message = None;
        self.rename_input.update(cx, |state, cx| {
            state.set_value(name, window, cx);
            state.select_all(window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    fn commit_rename(&mut self, raw_name: &str, cx: &mut Context<Self>) {
        let Some(category_id) = self.rename_target else {
            return;
        };
        let raw_name = raw_name.trim();
        let base_name: String = if raw_name.is_empty() {
            "新分类".to_string()
        } else {
            raw_name.chars().take(24).collect()
        };
        let (current_name, existing_names) = {
            let shared = self.overlay.lock().unwrap();
            let current_name = shared
                .paste
                .categories
                .iter()
                .find(|category| category.id == category_id)
                .map(|category| category.name.clone())
                .unwrap_or_default();
            let existing_names = shared
                .paste
                .categories
                .iter()
                .filter(|category| category.id != category_id)
                .map(|category| category.name.clone())
                .collect::<Vec<_>>();
            (current_name, existing_names)
        };
        let mut name = base_name.clone();
        if existing_names.contains(&name) {
            let mut suffix = 2usize;
            loop {
                let candidate = format!("{base_name} {suffix}");
                if !existing_names.contains(&candidate) {
                    name = candidate;
                    break;
                }
                suffix += 1;
            }
        }
        if name != current_name {
            let store = self.overlay.lock().unwrap().store.clone();
            let renamed = store.lock().unwrap().rename_category(category_id, &name);
            match renamed {
                Ok(_) => {
                    if let Some(category) = self
                        .overlay
                        .lock()
                        .unwrap()
                        .paste
                        .categories
                        .iter_mut()
                        .find(|category| category.id == category_id)
                    {
                        category.name = name;
                    }
                    self.message = Some("已保存分类名称".into());
                }
                Err(error) => {
                    self.message = Some(format!("保存失败：{error}").into());
                    cx.notify();
                    return;
                }
            }
        }
        self.rename_target = None;
        self.refresh_clipboard(cx);
        cx.notify();
    }

    fn delete_category(&mut self, category_id: i64, cx: &mut Context<Self>) {
        let store: Arc<Mutex<Store>> = self.overlay.lock().unwrap().store.clone();
        let deleted = store.lock().unwrap().delete_category(category_id);
        match deleted {
            Ok(true) => {
                let mut shared = self.overlay.lock().unwrap();
                shared
                    .paste
                    .categories
                    .retain(|category| category.id != category_id);
                shared.paste.category_items.remove(&category_id);
                if shared.paste.active_category == Some(category_id) {
                    shared.paste.active_category = None;
                    shared.paste.filter = Filter::All;
                    shared.paste.selected = 0;
                }
                drop(shared);
                if self.rename_target == Some(category_id) {
                    self.rename_target = None;
                }
                self.message = Some("已删除分类".into());
                self.refresh_clipboard(cx);
            }
            Ok(false) => self.message = Some("分类不存在，可能已被删除".into()),
            Err(error) => self.message = Some(format!("删除失败：{error}").into()),
        }
        cx.notify();
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let categories = self.overlay.lock().unwrap().paste.categories.clone();

        let mut list = div().flex().flex_col().gap(px(8.));
        for category in categories {
            let id = category.id;
            let name = category.name.clone();
            let dot = div()
                .size(px(9.))
                .rounded_full()
                .bg(rgba(category_color(id)));
            if self.rename_target == Some(id) {
                list = list.child(
                    div()
                        .h(px(46.))
                        .px(px(10.))
                        .rounded(px(12.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .bg(rgba(CARD_BODY))
                        .border_1()
                        .border_color(rgba(ACCENT))
                        .child(dot)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .h_full()
                                .flex()
                                .items_center()
                                .child(
                                    Input::new(&self.rename_input)
                                        .appearance(false)
                                        .bordered(false)
                                        .cleanable(false)
                                        .h_full()
                                        .w_full()
                                        .px(px(6.))
                                        .py_0()
                                        .text_size(px(13.))
                                        .text_color(rgba(TEXT_PRIMARY)),
                                ),
                        )
                        .child(
                            small_button(
                                format!("save-category-{id}"),
                                "保存",
                                IconName::Check,
                                false,
                            )
                            .on_click(cx.listener({
                                let rename_input = self.rename_input.clone();
                                move |this, _, _, cx| {
                                    let name = rename_input.read(cx).value().to_string();
                                    this.commit_rename(&name, cx);
                                }
                            })),
                        )
                        .child(
                            small_button(
                                format!("cancel-category-{id}"),
                                "取消",
                                IconName::X,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.rename_target = None;
                                    this.message = None;
                                    cx.notify();
                                },
                            )),
                        ),
                );
            } else {
                list = list.child(
                    div()
                        .h(px(42.))
                        .px(px(10.))
                        .rounded(px(12.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .bg(rgba(CARD_BODY))
                        .border_1()
                        .border_color(rgba(BORDER_SOFT))
                        .child(dot)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .overflow_hidden()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgba(TEXT_PRIMARY))
                                .child(name.clone()),
                        )
                        .child(
                            small_button(
                                format!("rename-category-{id}"),
                                "重命名",
                                IconName::Pencil,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.begin_rename(id, name.clone(), window, cx);
                                },
                            )),
                        )
                        .child(
                            small_button(
                                format!("delete-category-{id}"),
                                "删除",
                                IconName::X,
                                true,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.delete_category(id, cx);
                                },
                            )),
                        ),
                );
            }
        }

        let empty = div()
            .w_full()
            .py(px(34.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .text_color(rgba(TEXT_MUTED))
            .text_size(px(12.))
            .child(icon(IconName::Folder, 26.))
            .child("还没有自定义分类")
            .child("在剪贴板窗口顶部点击 + 新建，新建后可直接输入名称");

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(18.))
            .bg(rgba(PANEL))
            .text_color(rgba(TEXT_PRIMARY))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("分类管理"),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgba(TEXT_MUTED))
                            .child("重命名或删除自定义分类"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .child(if self.rename_target.is_some() {
                        list
                    } else if self.overlay.lock().unwrap().paste.categories.is_empty() {
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(empty)
                    } else {
                        list
                    }),
            )
            .child(if let Some(message) = &self.message {
                div()
                    .text_size(px(11.5))
                    .text_color(rgba(TEXT_SECONDARY))
                    .child(message.clone())
            } else {
                div()
                    .text_size(px(11.))
                    .text_color(rgba(TEXT_MUTED))
                    .child("新建、重命名或删除后，剪贴板窗口的分类会同步更新。")
            })
    }
}
