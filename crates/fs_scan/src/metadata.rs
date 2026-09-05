use chrono::{DateTime, Local};
use nom_exif::{Exif, ExifTag, MediaParser, MediaSource};
use std::path::Path;
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct ImageMetadata {
    pub name: String,
    pub path: String,
    pub date: String,
    pub size: u64,
    pub width: u32,
    pub height: u32,
    pub megapixels: f32,
    pub camera_model: Option<String>,
    pub iso: Option<String>,
    pub focal_length: Option<String>,
    pub exposure_bias: Option<String>,
    pub aperture: Option<String>,
    pub shutter_speed: Option<String>,
}

#[derive(Debug, Default)]
struct ExifFields {
    camera: Option<String>,
    iso: Option<String>,
    focal_length: Option<String>,
    exposure_bias: Option<String>,
    aperture: Option<String>,
    shutter_speed: Option<String>,
}

impl ImageMetadata {
    pub fn from_entry(entry: &super::ImageEntry, width: u32, height: u32) -> Self {
        let start = std::time::Instant::now();

        let name = entry
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        let path = entry
            .path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let exif = Self::read_exif(&entry.path);

        let date = exif
            .as_ref()
            .and_then(Self::date_from_exif)
            .unwrap_or_else(|| Self::format_mtime(entry.mtime));

        let megapixels = if width > 0 && height > 0 {
            (width as f32 * height as f32) / 1_000_000.0
        } else {
            0.0
        };

        let fields = exif
            .as_ref()
            .map(Self::read_exif_fields)
            .unwrap_or_default();
        log::trace!("Metadata for {} acquired in {:?}", name, start.elapsed());
        Self {
            name,
            path,
            date,
            size: entry.size,
            width,
            height,
            megapixels,
            camera_model: fields.camera,
            iso: fields.iso,
            focal_length: fields.focal_length,
            exposure_bias: fields.exposure_bias,
            aperture: fields.aperture,
            shutter_speed: fields.shutter_speed,
        }
    }

    fn read_exif(path: &Path) -> Option<Exif> {
        let ms = MediaSource::open(path).ok()?;
        let iter = MediaParser::new().parse_exif(ms).ok()?;
        Some(iter.into())
    }

    /// DateTimeOriginal, then CreateDate, then ModifyDate
    fn date_from_exif(exif: &Exif) -> Option<String> {
        [
            ExifTag::DateTimeOriginal,
            ExifTag::CreateDate,
            ExifTag::ModifyDate,
        ]
        .into_iter()
        .find_map(|tag| exif.get(tag))
        .and_then(|value| {
            value
                .as_datetime()
                .map(|dt| dt.into_naive().format("%Y/%m/%d - %H:%M:%S").to_string())
                .or_else(|| {
                    value
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                })
        })
    }

    /// Fallback date for fn data_from_exif
    fn format_mtime(mtime: SystemTime) -> String {
        let datetime: DateTime<Local> = mtime.into();
        datetime.format("%Y/%m/%d - %H:%M:%S").to_string()
    }

    fn read_exif_fields(exif: &Exif) -> ExifFields {
        let mut fields = ExifFields::default();

        fields.camera = exif
            .get(ExifTag::Model)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);

        fields.iso = exif.get(ExifTag::ISOSpeedRatings).map(|v| {
            v.as_u16()
                .map(|n| n.to_string())
                .or_else(|| v.as_u32().map(|n| n.to_string()))
                .unwrap_or_else(|| v.to_string())
        });

        fields.focal_length = exif
            .get(ExifTag::FocalLength)
            .and_then(|v| v.as_urational())
            .and_then(|r| r.to_f64())
            .map(|f| format!("{f}mm"));

        fields.exposure_bias = exif
            .get(ExifTag::ExposureBiasValue)
            .and_then(|v| v.as_irational())
            .and_then(|r| r.to_f64())
            .map(|f| format!("{f:+.1} EV"));

        fields.aperture = exif
            .get(ExifTag::FNumber)
            .and_then(|v| v.as_urational())
            .and_then(|r| r.to_f64())
            .map(|f| format!("F{f:.1}"));

        fields.shutter_speed = exif
            .get(ExifTag::ExposureTime)
            .and_then(|v| v.as_urational())
            .and_then(|r| r.to_f64())
            .map(|secs| {
                if secs < 1.0 {
                    format!("1/{} s", (1.0 / secs).round() as u32)
                } else {
                    format!("{secs} s")
                }
            });

        fields
    }
}

/// Format file size into human readable form
pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}
