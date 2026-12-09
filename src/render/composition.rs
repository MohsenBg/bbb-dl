use std::error::Error;

use resvg::tiny_skia::{
    Color, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, PixmapRef,
    Stroke,
};
use resvg::usvg::Transform;

use crate::{
    presentation::{cursor::CursorEvent, tldraw::Shape},
    render::geometry::FrameTransform,
};

pub struct CursorSprite(Pixmap);

impl CursorSprite {
    pub fn new(radius: f32) -> Self {
        let glow = (radius * 0.6).max(2.0);
        let padding = 2.0;
        let size = ((radius + glow + padding) * 2.0).ceil() as u32;
        let center = size as f32 / 2.0;

        let ring_width = (radius * 0.18).max(1.2);
        let core_radius = radius * 0.28;

        const FILL: [f32; 3] = [168.0, 85.0, 247.0];
        const RING: [f32; 3] = [245.0, 230.0, 255.0];
        const CORE: [f32; 3] = [255.0, 255.0, 255.0];
        const HALO: [f32; 3] = [126.0, 34.0, 206.0];

        let mut pixmap = Pixmap::new(size, size).expect("Failed to create cursor pixmap");

        let pixels = pixmap.data_mut();

        for y in 0..size {
            for x in 0..size {
                let dx = x as f32 + 0.5 - center;
                let dy = y as f32 + 0.5 - center;
                let distance = (dx * dx + dy * dy).sqrt();

                let inside = |radius: f32| (radius - distance + 0.5).clamp(0.0, 1.0);

                // Outer glow.
                let glow_t = ((distance - radius) / glow).clamp(0.0, 1.0);
                let glow_alpha = (1.0 - glow_t).powi(2) * 0.45;

                // Translucent body.
                let body_alpha = inside(radius) * 0.55;

                // Outer ring.
                let ring_outer = inside(radius);
                let ring_inner = inside(radius - ring_width);
                let ring_alpha = (ring_outer - ring_inner).clamp(0.0, 1.0) * 0.95;

                // Inner core.
                let core_alpha = inside(core_radius) * 0.95;

                // Composite layers from back to front.
                let mut rgb = [0.0f32; 3];
                let mut alpha = 0.0f32;

                for (color, layer_alpha) in [
                    (HALO, glow_alpha),
                    (FILL, body_alpha),
                    (RING, ring_alpha),
                    (CORE, core_alpha),
                ] {
                    let out_alpha = layer_alpha + alpha * (1.0 - layer_alpha);

                    if out_alpha > 0.0 {
                        for i in 0..3 {
                            rgb[i] = (color[i] * layer_alpha
                                + rgb[i] * alpha * (1.0 - layer_alpha))
                                / out_alpha;
                        }
                    }

                    alpha = out_alpha;
                }

                // tiny-skia uses premultiplied RGBA.
                let offset = ((y * size + x) * 4) as usize;

                pixels[offset] = (rgb[0] * alpha).round() as u8;
                pixels[offset + 1] = (rgb[1] * alpha).round() as u8;
                pixels[offset + 2] = (rgb[2] * alpha).round() as u8;
                pixels[offset + 3] = (alpha * 255.0).round() as u8;
            }
        }

        Self(pixmap)
    }

    pub fn pixmap(&self) -> PixmapRef {
        self.0.as_ref()
    }
}

// Composer
pub struct Composer {
    cursor_sprite: CursorSprite,
}

impl Composer {
    pub fn new(cursor_radius: f32) -> Self {
        Self {
            cursor_sprite: CursorSprite::new(cursor_radius),
        }
    }

    // Shape properties
    fn color(&self, name: &str) -> Option<(u8, u8, u8)> {
        let rgb = match name {
            "black" => (0x1d, 0x1d, 0x1d),
            "grey" => (0x86, 0x8e, 0x96),
            "light-violet" => (0xe5, 0x99, 0xf7),
            "violet" => (0xae, 0x3e, 0xc9),
            "blue" => (0x19, 0x71, 0xc2),
            "light-blue" => (0x4d, 0xab, 0xf7),
            "yellow" => (0xf5, 0x9f, 0x00),
            "orange" => (0xf7, 0x67, 0x07),
            "green" => (0x2f, 0x9e, 0x44),
            "light-green" => (0x82, 0xc9, 0x1e),
            "light-red" => (0xff, 0x87, 0x87),
            "red" => (0xe0, 0x31, 0x31),
            _ => return None,
        };

        Some(rgb)
    }

    fn stroke_width(&self, size: &str, scale: f64) -> f32 {
        let units = match size {
            "s" => 2.0,
            "m" => 4.0,
            "l" => 8.0,
            "xl" => 16.0,
            _ => 4.0,
        };

        (units * scale) as f32
    }

    pub fn visible(&self, shape: &Shape, time: f64) -> bool {
        shape.timestamp <= time && shape.undo.is_none_or(|undo| undo > time)
    }

    pub fn draw_cursor(
        &self,
        canvas: &mut Pixmap,
        cursor: &CursorEvent,
        transform: &FrameTransform,
    ) {
        let (x, y) = transform.apply(cursor.x, cursor.y);
        let half = (self.cursor_sprite.pixmap().width() / 2) as i32;
        let (x, y) = (x as i32, y as i32);

        canvas.draw_pixmap(
            x - half,
            y - half,
            self.cursor_sprite.pixmap(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    /// Paint every stroke visible at `time`, in z-order.
    pub fn draw_strokes(
        &self,
        canvas: &mut Pixmap,
        strokes: &[Shape],
        time: f64,
        transform: &FrameTransform,
    ) {
        let mut visible: Vec<&Shape> = strokes
            .iter()
            .filter(|shape| self.visible(shape, time))
            .collect();

        visible.sort_by(|a, b| a.index.cmp(&b.index));

        for shape in visible {
            self.draw_stroke(canvas, shape, transform);
        }
    }

    fn draw_stroke(&self, canvas: &mut Pixmap, shape: &Shape, transform: &FrameTransform) {
        let Some(draw) = &shape.draw else {
            return;
        };

        let Some((r, g, b)) = self.color(&draw.color) else {
            return;
        };

        let width = self.stroke_width(&draw.size, transform.zoom);

        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, (shape.opacity * 255.0).round() as u8);
        paint.anti_alias = true;

        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };

        for segment in &draw.segments {
            let mut builder = PathBuilder::new();

            for (i, point) in segment.iter().enumerate() {
                let (x, y) = transform.apply(shape.x + point.x, shape.y + point.y);

                if i == 0 {
                    builder.move_to(x as f32, y as f32);
                } else {
                    builder.line_to(x as f32, y as f32);
                }
            }

            let Some(path) = builder.finish() else {
                continue;
            };

            canvas.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn resize_canvas(
        &self,
        image: &Pixmap,
        width: u32,
        height: u32,
    ) -> Result<Pixmap, Box<dyn Error>> {
        let scale =
            (width as f32 / image.width() as f32).min(height as f32 / image.height() as f32);

        let resized_width = (image.width() as f32 * scale).round() as u32;
        let resized_height = (image.height() as f32 * scale).round() as u32;

        let offset_x = (width - resized_width) as i32 / 2;
        let offset_y = (height - resized_height) as i32 / 2;

        let mut canvas = Pixmap::new(width, height).ok_or("Failed to create canvas")?;

        // Black background.
        canvas.fill(Color::BLACK);

        let paint = PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..Default::default()
        };

        canvas.draw_pixmap(
            offset_x,
            offset_y,
            image.as_ref(),
            &paint,
            Transform::from_scale(scale, scale),
            None,
        );

        Ok(canvas)
    }
}
