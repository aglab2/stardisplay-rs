use std::f32::consts::TAU;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, FontId, Pos2, Stroke, StrokeKind,
    TextureFilter, TextureHandle, TextureOptions, pos2, vec2,
};
use stardisplay_core::icon::Icon;
use stardisplay_core::layout::{Icons, Layout};
use stardisplay_core::scene::{Align, Color, FontMetrics, Item, Rect, Scene, Sprite};

const FONT: &[u8] = include_bytes!("../assets/LiberationMono-Regular.ttf");
const TEXT_PADDING: f32 = 1.0 / 6.0;
const OUTLINE: f32 = 1.5;
const OUTLINE_STEPS: u32 = 12;
const DIMMED: u8 = 128;

pub fn install_fonts(ctx: &Context, display: Option<Vec<u8>>) {
    let mut fonts = FontDefinitions::empty();
    let built_in = "built-in".to_owned();
    fonts.font_data.insert(built_in.clone(), Arc::new(FontData::from_static(FONT)));
    fonts.families.insert(FontFamily::Proportional, vec![built_in.clone()]);
    let mut names = vec![built_in];
    if let Some(data) = display {
        fonts.font_data.insert("custom".to_owned(), Arc::new(FontData::from_owned(data)));
        names.insert(0, "custom".to_owned());
    }
    fonts.families.insert(FontFamily::Monospace, names);
    ctx.set_fonts(fonts);
}

pub fn font_metrics(ctx: &Context) -> FontMetrics {
    const SIZE: f32 = 100.0;
    let font = FontId::monospace(SIZE);
    ctx.fonts_mut(|fonts| FontMetrics {
        advance: fonts.glyph_width(&font, 'V') / SIZE,
        line_height: fonts.row_height(&font) / SIZE,
    })
}

fn texture(ctx: &Context, name: &str, icon: &Icon) -> TextureHandle {
    let image = ColorImage::from_rgba_unmultiplied([icon.width() as usize, icon.height() as usize], icon.rgba());
    ctx.load_texture(name, image, TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)))
}

struct Stars {
    layout: Arc<Layout>,
    missing: TextureHandle,
    collected: TextureHandle,
    extra: TextureHandle,
    other_player: TextureHandle,
    outline: TextureHandle,
}

impl Stars {
    fn new(ctx: &Context, layout: Arc<Layout>) -> Self {
        let icons: &Icons = &layout.icons;
        Self {
            missing: texture(ctx, "missing", &icons.missing),
            collected: texture(ctx, "collected", &icons.collected),
            extra: texture(ctx, "extra", icons.extra()),
            other_player: texture(ctx, "other player", &icons.collected.inverted()),
            outline: texture(ctx, "outline", &icons.collected.outline()),
            layout,
        }
    }
}

pub struct Painter {
    background: Option<TextureHandle>,
    stars: Stars,
    red_coin: TextureHandle,
    missing_red_coin: TextureHandle,
    secret: TextureHandle,
    missing_secret: TextureHandle,
    panel_on: TextureHandle,
    panel_off: TextureHandle,
}

impl Painter {
    pub fn new(ctx: &Context) -> Self {
        let icon = |data: &[u8]| Icon::decode(data).expect("the bundled icons are valid");
        let red_coin = icon(include_bytes!("../assets/red.png"));
        let secret = icon(include_bytes!("../assets/secret.png"));
        Self {
            background: None,
            stars: Stars::new(ctx, Arc::default()),
            red_coin: texture(ctx, "red coin", &red_coin),
            missing_red_coin: texture(ctx, "missing red coin", &red_coin.desaturated()),
            secret: texture(ctx, "secret", &secret),
            missing_secret: texture(ctx, "missing secret", &secret.desaturated()),
            panel_on: texture(ctx, "panel on", &icon(include_bytes!("../assets/flipswitch_on.png"))),
            panel_off: texture(ctx, "panel off", &icon(include_bytes!("../assets/flipswitch_off.png"))),
        }
    }

    pub fn set_background(&mut self, ctx: &Context, image: Option<&Icon>) {
        self.background = image.map(|image| texture(ctx, "background", image));
    }

    pub fn use_layout(&mut self, ctx: &Context, layout: &Arc<Layout>) {
        if !Arc::ptr_eq(&self.stars.layout, layout) {
            self.stars = Stars::new(ctx, layout.clone());
        }
    }

    fn sprite(&self, sprite: Sprite) -> &TextureHandle {
        match sprite {
            Sprite::MissingStar => &self.stars.missing,
            Sprite::CollectedStar => &self.stars.collected,
            Sprite::ExtraStar => &self.stars.extra,
            Sprite::OtherPlayerStar => &self.stars.other_player,
            Sprite::Outline => &self.stars.outline,
            Sprite::RedCoin => &self.red_coin,
            Sprite::MissingRedCoin => &self.missing_red_coin,
            Sprite::Secret => &self.secret,
            Sprite::MissingSecret => &self.missing_secret,
            Sprite::PanelOn => &self.panel_on,
            Sprite::PanelOff => &self.panel_off,
        }
    }

    pub fn paint(&self, painter: &egui::Painter, scene: &Scene) {
        let origin = painter.clip_rect().min;
        let place = |rect: &Rect| egui::Rect::from_min_size(origin + vec2(rect.x, rect.y), vec2(rect.w, rect.h));
        let whole = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for item in &scene.items {
            match item {
                Item::Background => {
                    if let Some(background) = &self.background {
                        let rect = egui::Rect::from_min_size(origin, vec2(scene.width, scene.height));
                        let part = cover(background.resolution_vec2(), rect.size());
                        painter.image(background.id(), rect, part, Color32::from_gray(DIMMED));
                    }
                }
                Item::Sprite { sprite, rect } => {
                    painter.image(self.sprite(*sprite).id(), place(rect), whole, Color32::WHITE);
                }
                Item::Text { text: string, rect, align, size, color } => {
                    text(painter, string, place(rect), *align, *size, rgb(*color));
                }
                Item::TextFrame { text, x, y, inset, size, color } => {
                    let galley = painter.layout_no_wrap(text.clone(), FontId::monospace(*size), Color32::WHITE);
                    let padding = 2.0 * TEXT_PADDING * size;
                    let frame = vec2(galley.size().x + padding - inset, galley.size().y);
                    let rect = egui::Rect::from_min_size(origin + vec2(*x, *y), frame);
                    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, rgb(*color)), StrokeKind::Middle);
                }
                Item::Fill { rect, color } => {
                    painter.rect_filled(place(rect), 0.0, rgb(*color));
                }
            }
        }
    }
}

fn cover(image: egui::Vec2, area: egui::Vec2) -> egui::Rect {
    let scale = (area.x / image.x).max(area.y / image.y);
    egui::Rect::from_center_size(pos2(0.5, 0.5), area / scale / image)
}

fn text(painter: &egui::Painter, text: &str, rect: egui::Rect, align: Align, size: f32, color: Color32) {
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::monospace(size), color);
    let middle = rect.center() - galley.size() / 2.0;
    let left = rect.left() + size * TEXT_PADDING;
    let at: Pos2 = match align {
        Align::Center => middle,
        Align::Left => pos2(left, middle.y),
        Align::TopLeft => pos2(left, rect.top()),
    };
    for step in 0..OUTLINE_STEPS {
        let offset = OUTLINE * egui::Vec2::angled(TAU * step as f32 / OUTLINE_STEPS as f32);
        painter.galley_with_override_text_color(at + offset, galley.clone(), Color32::BLACK);
    }
    painter.galley(at, galley, color);
}

fn rgb(color: Color) -> Color32 {
    let (r, g, b) = match color {
        Color::White => (255, 255, 255),
        Color::Green => (0, 128, 0),
        Color::LightGreen => (144, 238, 144),
        Color::IndianRed => (205, 92, 92),
        Color::LightBlue => (173, 216, 230),
        Color::Gold => (255, 215, 0),
        Color::DarkGoldenrod => (184, 134, 11),
    };
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_background_covers_without_distortion() {
        let (image, area) = (vec2(1000.0, 500.0), vec2(300.0, 400.0));
        let part = cover(image, area);
        let shown = part.size() * image;
        assert!((shown.x / shown.y - area.x / area.y).abs() < 1e-4);
        assert!((part.height() - 1.0).abs() < 1e-6 && part.width() < 1.0);
        assert!((part.center() - pos2(0.5, 0.5)).length() < 1e-6);
    }
}
