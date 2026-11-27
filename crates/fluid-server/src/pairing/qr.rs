//! QR code as inline SVG (ADR-0049). Fixed black on white so dark themes still scan.

use qrcode::{QrCode, render::svg};

/// Returns markup that starts at `<svg`: the renderer's XML prolog is dropped.
pub(crate) fn svg_for(data: &str) -> Result<String, qrcode::types::QrError> {
    let code = QrCode::new(data.as_bytes())?;
    let markup = code
        .render::<svg::Color>()
        .min_dimensions(256, 256)
        .quiet_zone(true)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();
    Ok(markup
        .find("<svg")
        .map_or_else(|| markup.clone(), |start| markup[start..].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_svg_without_the_xml_prolog() {
        let markup = svg_for("https://192.168.1.24:4301/pair#abc").expect("qr");
        assert!(markup.starts_with("<svg"));
        assert!(markup.contains("#ffffff"));
    }

    #[test]
    fn a_long_url_still_fits() {
        let url = format!("https://192.168.100.200:65000/pair#{}", "a".repeat(64));
        assert!(svg_for(&url).is_ok());
    }
}
