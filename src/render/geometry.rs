use crate::presentation::panzooms::ViewBox;

/// The tldraw coordinate system. Strokes and cursors live here.
/// BBB ≥ 2.6.1 uses 1440x1080; older versions used 2048x1536.
pub const TL_DRAW_CANVAS: (u32, u32) = (1440, 1080);

/// Maps tldraw canvas coordinates to video pixels, following the BBB playback
/// player's camera model:
///
/// ```text
/// scale_ratio = min(canvas_w / slide_w, canvas_h / slide_h)
/// visible     = panzoom viewBox scaled by scale_ratio
/// zoom        = min(video_w / visible_w, video_h / visible_h)
/// screen      = (canvas_coord + panzoom_origin) * zoom + centring_offset
/// ```
///
/// Rebuild whenever the slide or the panzoom viewBox changes.
#[derive(Debug, Clone, Copy)]
pub struct FrameTransform {
    pub zoom: f64,
    pub panzoom_x: f64,
    pub panzoom_y: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl FrameTransform {
    /// `slide` is the size declared in shapes.svg (`<image width height>`),
    /// not the rendered PNG's size.
    pub fn new(slide: (f64, f64), panzoom: &ViewBox, video: (u32, u32)) -> Self {
        let (canvas_w, canvas_h) = (TL_DRAW_CANVAS.0 as f64, TL_DRAW_CANVAS.1 as f64);
        let (video_w, video_h) = (video.0 as f64, video.1 as f64);

        // Slide coordinates -> tldraw canvas coordinates.
        let scale_ratio = (canvas_w / slide.0).min(canvas_h / slide.1);

        // The visible slice of the canvas, in canvas units.
        let visible_w = panzoom.width * scale_ratio;
        let visible_h = panzoom.height * scale_ratio;

        // Fit that slice into the video frame.
        let zoom = (video_w / visible_w).min(video_h / visible_h);

        Self {
            zoom,
            panzoom_x: panzoom.x,
            panzoom_y: panzoom.y,
            offset_x: (video_w - visible_w * zoom) / 2.0,
            offset_y: (video_h - visible_h * zoom) / 2.0,
        }
    }

    /// Map a point in canvas space to video pixels.
    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            (x + self.panzoom_x) * self.zoom + self.offset_x,
            (y + self.panzoom_y) * self.zoom + self.offset_y,
        )
    }
}
