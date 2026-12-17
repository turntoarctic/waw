//! 剪贴板图片的懒加载缩略图缓存。

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::RenderImage;

use crate::store::ClipItem;

#[derive(Clone)]
pub struct Thumb {
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
}

/// `None` 也是缓存值：坏图只尝试解码一次，不会在每次重绘时反复失败。
#[derive(Default)]
pub struct ThumbCache {
    entries: HashMap<u64, Option<Thumb>>,
}

impl ThumbCache {
    /// 确保图片项有缩略图，并返回一份可渲染的句柄。
    ///
    /// 非图片项直接返回 `None`。
    pub fn ensure(&mut self, item: &ClipItem) -> Option<Thumb> {
        let png = item.image_png.as_deref()?;
        if self.entries.len() > 256 {
            self.entries.clear();
        }
        self.entries
            .entry(item.hash)
            .or_insert_with(|| make_thumb(png))
            .clone()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

fn make_thumb(png: &[u8]) -> Option<Thumb> {
    let dyn_img = image::load_from_memory(png).ok()?;
    let (width, height) = (dyn_img.width(), dyn_img.height());
    // `thumbnail` 保持宽高比，足够同时服务 214px 卡片和 300px 预览。
    let thumb = dyn_img.thumbnail(640, 640).to_rgba8();
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(thumb)]));
    Some(Thumb {
        image,
        width,
        height,
    })
}
