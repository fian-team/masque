use skia_safe::{images, AlphaType, ColorSpace, ColorType, ISize, Image, ImageInfo};
use std::collections::HashMap;
use std::path::PathBuf;

/// The images an `Image { path }` can draw: files under a root, read once
/// and kept, and pixels the host registered under a name of its own.
///
/// A registered image is how a host shows pixels that are not a file —
/// an avatar fetched from a platform, a thumbnail rendered offscreen —
/// without writing them somewhere the document can find them. The
/// document names it exactly as it names a file (`Image { path: key }`),
/// and a registered key outranks a file at the same path. Registered
/// images are the host's, so neither a new root nor a hot reload drops
/// them (`Masque::register_image` carries them across a reload).
pub struct ImageCache {
    images: HashMap<String, Option<Image>>,
    /// Host-supplied pixels by key, consulted before any file.
    registered: HashMap<String, Option<Image>>,
    /// Base directory for image paths. `None` falls back to the historical
    /// `data/assets/` prefix, resolved against the process working directory.
    root: Option<PathBuf>,
}

impl Default for ImageCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Why [`ImageCache::register_rgba`] refused a buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterImageError {
    /// A side of zero pixels.
    Empty,
    /// `width * height * 4` is not the buffer's length.
    WrongLength { expected: usize, got: usize },
}

impl std::fmt::Display for RegisterImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "an image needs at least one pixel on each side"),
            Self::WrongLength { expected, got } => {
                write!(f, "expected {expected} bytes of RGBA, got {got}")
            }
        }
    }
}

impl std::error::Error for RegisterImageError {}

/// One raster from tightly packed 8-bit RGBA. The file path and the
/// registered path both build through here, so a registered image draws
/// exactly as the same pixels read from a PNG would.
fn raster(width: u32, height: u32, rgba: &[u8], alpha: AlphaType) -> Option<Image> {
    let data = skia_safe::Data::new_copy(rgba);
    images::raster_from_data(
        &ImageInfo::new(
            ISize::new(width as i32, height as i32),
            ColorType::RGBA8888,
            alpha,
            ColorSpace::new_srgb_linear(),
        ),
        &data,
        width as usize * 4,
    )
}

impl ImageCache {
    pub fn new() -> Self {
        Self {
            images: HashMap::new(),
            registered: HashMap::new(),
            root: None,
        }
    }

    /// Resolve image paths against `root` instead of `data/assets/` under
    /// the process working directory. Clears the cache so already-missed
    /// paths get another look under the new root. Registered images stay.
    pub fn set_root(&mut self, root: impl Into<PathBuf>) {
        self.root = Some(root.into());
        self.images.clear();
    }

    /// Register `width`×`height` pixels of straight (unpremultiplied)
    /// 8-bit RGBA, row-major with no padding, under `key`. Replaces any
    /// image already registered there.
    pub fn register_rgba(
        &mut self,
        key: impl Into<String>,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), RegisterImageError> {
        let image = registered_raster(width, height, rgba)?;
        self.insert_registered(key.into(), image);
        Ok(())
    }

    /// Put an already-built raster under `key`.
    pub(crate) fn insert_registered(&mut self, key: String, image: Image) {
        self.registered.insert(key, Some(image));
    }

    /// Drop the image registered under `key`; the path falls back to a
    /// file, if there is one. Whether one was registered.
    pub fn unregister(&mut self, key: &str) -> bool {
        self.images.remove(key);
        self.registered.remove(key).is_some()
    }

    /// Whether `key` names a registered image.
    pub fn is_registered(&self, key: &str) -> bool {
        self.registered.contains_key(key)
    }

    pub fn get(&mut self, path: &str) -> &Option<Image> {
        if self.registered.contains_key(path) {
            return &self.registered[path];
        }
        if let None = self.images.get(path) {
            let full_path = match &self.root {
                Some(root) => root.join(path),
                None => PathBuf::from(format!("data/assets/{}", path)),
            };
            let maybe_image = lodepng::decode32_file(full_path);
            if let Ok(image) = maybe_image {
                // Convert RGBA struct to raw bytes
                let raw_bytes: Vec<u8> = image
                    .buffer
                    .iter()
                    .flat_map(|rgba| [rgba.r, rgba.g, rgba.b, rgba.a])
                    .collect();
                let image = raster(
                    image.width as u32,
                    image.height as u32,
                    &raw_bytes,
                    AlphaType::Premul,
                );
                self.images.insert(path.to_string(), image);
            } else {
                self.images.insert(path.to_string(), None);
            }
        }
        &self.images.get(path).unwrap()
    }
}

/// Check a host's buffer and build its raster. Straight alpha, because
/// that is what platforms hand out (Steam's avatars, decoded PNGs).
pub(crate) fn registered_raster(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<Image, RegisterImageError> {
    if width == 0 || height == 0 {
        return Err(RegisterImageError::Empty);
    }
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        return Err(RegisterImageError::WrongLength { expected, got: rgba.len() });
    }
    raster(width, height, rgba, AlphaType::Unpremul).ok_or(RegisterImageError::Empty)
}
