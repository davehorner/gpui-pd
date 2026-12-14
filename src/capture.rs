//! Framebuffer captures of the registered editor window; never the desktop.
use base64::Engine as _;
use gpui_kit::*;
use serde_json::json;
#[derive(Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Options {
    #[serde(default)]
    pub target: Target,
    pub max_width: Option<u32>,
}
#[derive(Default, serde::Deserialize, serde::Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Target {
    #[default]
    Canvas,
    Window,
}
pub(crate) fn capture(
    window: &mut Window,
    view: serde_json::Value,
    argument: &str,
) -> Result<String, String> {
    let options: Options = if argument.is_empty() {
        Options::default()
    } else {
        serde_json::from_str(argument).map_err(|e| e.to_string())?
    };
    let max_width = options.max_width.unwrap_or(1600);
    if !(128..=2048).contains(&max_width) {
        return Err("max_width must be 128..2048".into());
    }
    let image = window
        .render_to_image()
        .map_err(|e| format!("The current renderer could not capture this window: {e}"))?;
    let original = [image.width(), image.height()];
    let logical = window.viewport_size();
    let logical = [f32::from(logical.width), f32::from(logical.height)];
    if logical.iter().any(|v| *v <= 0.) {
        return Err("Window has no visible client area".into());
    }
    let rect = match options.target {
        Target::Window => [0, 0, original[0], original[1]],
        Target::Canvas => crop(
            original,
            logical,
            [
                view["origin"][0].as_f64().unwrap_or(0.) as f32,
                view["origin"][1].as_f64().unwrap_or(0.) as f32,
                view["viewport"][0].as_f64().unwrap_or(0.) as f32,
                view["viewport"][1].as_f64().unwrap_or(0.) as f32,
            ],
        )?,
    };
    let mut image =
        image::imageops::crop_imm(&image, rect[0], rect[1], rect[2], rect[3]).to_image();
    if image.width() > max_width {
        let h = ((image.height() as f64 * max_width as f64 / image.width() as f64).round() as u32)
            .max(1);
        image =
            image::imageops::resize(&image, max_width, h, image::imageops::FilterType::Triangle);
    }
    let width = image.width();
    let height = image.height();
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let bytes = png.into_inner();
    if bytes.len() > 2500000 {
        return Err("Screenshot exceeds the bridge size limit; reduce max_width".into());
    }
    Ok(json!({"target":options.target,"mimeType":"image/png","data":base64::engine::general_purpose::STANDARD.encode(bytes),"width":width,"height":height,"window_pixels":original,"window_logical":logical,"crop_pixels":rect,"view":view,"content":"Rendered editor client area; excludes operating-system window decorations and other applications"}).to_string())
}
fn crop(image: [u32; 2], logical: [f32; 2], rect: [f32; 4]) -> Result<[u32; 4], String> {
    if rect.iter().any(|v| !v.is_finite())
        || logical.iter().any(|v| !v.is_finite() || *v <= 0.)
        || rect[2] <= 0.
        || rect[3] <= 0.
    {
        return Err("The Pd canvas is not visible; open the patch view or hide the dock".into());
    }
    let sx = image[0] as f32 / logical[0];
    let sy = image[1] as f32 / logical[1];
    let left = (rect[0] * sx).floor().clamp(0., image[0] as f32) as u32;
    let top = (rect[1] * sy).floor().clamp(0., image[1] as f32) as u32;
    let right = ((rect[0] + rect[2]) * sx).ceil().clamp(0., image[0] as f32) as u32;
    let bottom = ((rect[1] + rect[3]) * sy).ceil().clamp(0., image[1] as f32) as u32;
    if right <= left || bottom <= top {
        return Err("The Pd canvas is outside the rendered window".into());
    }
    Ok([left, top, right - left, bottom - top])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn canvas_crop_respects_dpi_and_clips_to_client_area() {
        assert_eq!(
            crop([1600, 1200], [800., 600.], [220., 130., 580., 200.]).unwrap(),
            [440, 260, 1160, 400]
        );
        assert_eq!(
            crop([100, 100], [100., 100.], [-10., 80., 50., 40.]).unwrap(),
            [0, 80, 40, 20]
        );
        assert!(crop([100, 100], [100., 100.], [0., 100., 50., 0.]).is_err());
    }
}
