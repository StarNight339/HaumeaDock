//! `IconCache`: app key → texture (plan.md §6.6).
//!
//! Requests go to the icon-loader thread once per key; results are uploaded as
//! textures when they arrive. Icons stay cached after an app closes (re-opening
//! is instant), up to [`MAX_ICONS`].

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

use crate::core::model::{AppKey, DockItem};
use crate::platform::{IconLoader, IconRequest, spawn_icon_loader};

pub const MAX_ICONS: usize = 256;

pub struct IconCache {
    loader: Option<IconLoader>,
    textures: HashMap<AppKey, TextureHandle>,
    /// Requested, waiting for a result (prevents duplicate requests).
    pending: HashSet<AppKey>,
    /// No icon found; don't ask again.
    failed: HashSet<AppKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconStats {
    pub loaded: usize,
    pub pending: usize,
    pub failed: usize,
}

impl IconCache {
    pub fn new(ctx: &egui::Context) -> Self {
        let repaint_ctx = ctx.clone();
        let loader = spawn_icon_loader(Box::new(move || repaint_ctx.request_repaint()));
        if loader.is_none() {
            log::info!("icon loader unavailable; using letter icons");
        }
        Self {
            loader,
            textures: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
        }
    }

    pub fn get(&self, key: &AppKey) -> Option<&TextureHandle> {
        self.textures.get(key)
    }

    pub fn stats(&self) -> IconStats {
        IconStats {
            loaded: self.textures.len(),
            pending: self.pending.len(),
            failed: self.failed.len(),
        }
    }

    /// Asks for icons of any items not yet loaded, requested, or failed.
    pub fn request_missing(&mut self, items: &[DockItem], size_px: u32) {
        let Some(loader) = &self.loader else {
            return;
        };
        for item in items {
            let key = &item.key;
            if self.textures.contains_key(key)
                || self.pending.contains(key)
                || self.failed.contains(key)
            {
                continue;
            }
            let (aumid, exe) = match key {
                AppKey::Aumid(id) => (Some(id.clone()), None),
                AppKey::Exe(path) => (None, Some(path.clone())),
                AppKey::Unknown(_) => (None, None),
            };
            let request = IconRequest {
                key: key.clone(),
                aumid,
                exe,
                window: item.windows.first().copied(),
                size: size_px,
            };
            if loader.requests.send(request).is_ok() {
                self.pending.insert(key.clone());
            }
        }
    }

    /// Uploads finished icons. Call once per frame.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(loader) = &self.loader else {
            return;
        };
        while let Ok(ready) = loader.results.try_recv() {
            self.pending.remove(&ready.key);
            let Some(image) = ready.image else {
                self.failed.insert(ready.key);
                continue;
            };
            let side = image.size as usize;
            if image.rgba_premultiplied.len() != side * side * 4 {
                log::warn!("icon for {:?} has the wrong size; ignoring", ready.key);
                self.failed.insert(ready.key);
                continue;
            }
            if self.textures.len() >= MAX_ICONS {
                // Evict an arbitrary entry; it'll be re-requested if still needed.
                if let Some(old) = self.textures.keys().next().cloned() {
                    self.textures.remove(&old);
                }
            }
            let color =
                ColorImage::from_rgba_premultiplied([side, side], &image.rgba_premultiplied);
            let texture = ctx.load_texture(
                format!("icon:{:?}", ready.key),
                color,
                TextureOptions::LINEAR,
            );
            self.textures.insert(ready.key, texture);
        }
    }
}
