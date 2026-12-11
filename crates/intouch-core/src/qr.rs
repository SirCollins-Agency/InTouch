//! QR rendering shared by every client.
//!
//! The matrix is produced in Rust so Android, the CLI and future desktop
//! clients draw exactly the same code. Modules are emitted row-major as a
//! compact `0`/`1` string, which Kotlin can paint without a bitmap or an extra
//! image dependency.

use qrcode::{EcLevel, QrCode};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// A rendered QR matrix. `rows[y]` contains one character per module.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QrMatrix {
    pub version: usize,
    pub size: usize,
    pub error_correction: String,
    pub rows: Vec<String>,
}

impl QrMatrix {
    pub fn modules(&self) -> usize {
        self.rows.iter().filter(|row| row.contains('1')).count()
    }
}

/// Encode `value` as a QR matrix.
///
/// Error-correction level `Q` is the default because profile and invitation
/// QR codes are often shown on screens with glare or printed small.
pub fn encode(value: &str, error_correction: Option<&str>) -> Result<QrMatrix> {
    if value.trim().is_empty() {
        return Err(Error::Qr("QR content cannot be empty".into()));
    }
    if value.len() > 4096 {
        return Err(Error::Qr("QR content is too long".into()));
    }
    let (level, label) = match error_correction
        .unwrap_or("q")
        .to_ascii_lowercase()
        .as_str()
    {
        "l" => (EcLevel::L, "L"),
        "m" => (EcLevel::M, "M"),
        "h" => (EcLevel::H, "H"),
        _ => (EcLevel::Q, "Q"),
    };
    let code = QrCode::with_error_correction_level(value.as_bytes(), level)
        .map_err(|error| Error::Qr(error.to_string()))?;
    let width = code.width();
    let mut rows = Vec::with_capacity(width);
    for y in 0..width {
        let mut row = String::with_capacity(width);
        for x in 0..width {
            row.push(if code[(x, y)] == qrcode::Color::Dark {
                '1'
            } else {
                '0'
            });
        }
        rows.push(row);
    }
    Ok(QrMatrix {
        version: (width.saturating_sub(17)) / 4,
        size: width,
        error_correction: label.into(),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitation_qr_is_square_and_dense() {
        let matrix = encode("intouch://s/Ab3kP9xQ", Some("q")).unwrap();
        assert_eq!(matrix.rows.len(), matrix.size);
        assert!(matrix.size >= 21);
        assert!(matrix.rows.iter().all(|row| row.len() == matrix.size));
        assert!(matrix.modules() > 0);
    }

    #[test]
    fn empty_content_is_rejected() {
        assert!(encode("  ", None).is_err());
    }
}
