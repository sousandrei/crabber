#[derive(Debug)]
pub struct Image {
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}

impl Image {
    // Serve only recognized raster formats, never HTML or executable SVG.
    pub(super) fn parse(bytes: Vec<u8>) -> Option<Self> {
        let content_type = match bytes.as_slice() {
            [0xff, 0xd8, 0xff, ..] => "image/jpeg",
            bytes if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => "image/png",
            bytes if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") => {
                "image/webp"
            }
            bytes if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") => "image/gif",
            _ => return None,
        };
        Some(Self {
            content_type,
            bytes,
        })
    }
}
