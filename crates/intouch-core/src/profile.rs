//! Structured personal profile: the public face of an identity.
//!
//! The profile is deliberately richer than a flat "display name + handle". It
//! carries an avatar (photo, gradient, initials or solid), a status line, a
//! short biography, identity details and an ordered list of links. Everything
//! lives inside the encrypted vault; only the fields a user chooses to share
//! travel in an invitation or a profile card.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{Error, Result};
use crate::identity::{Identity, validate_display_name, validate_handle};

pub const PROFILE_VERSION: u32 = 1;
pub const MAX_LINKS: usize = 8;

/// How the avatar should be rendered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AvatarMode {
    /// Deterministic two-colour gradient with the person's initials.
    #[default]
    Gradient,
    /// A photograph stored on this device.
    Photo,
    /// Flat colour with initials.
    Initials,
    /// A single solid colour, no initials.
    Solid,
}

/// Avatar presentation state, including the photo transform so the image can
/// be repositioned and zoomed non-destructively.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Avatar {
    #[serde(default)]
    pub mode: AvatarMode,
    /// Accent colour as `#RRGGBB`.
    #[serde(default = "default_accent")]
    pub color: String,
    /// Absolute path to the locally stored photo (never leaves the device).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    /// Photo zoom, clamped to 1.0 – 4.0.
    #[serde(default = "default_scale")]
    pub scale: f32,
    /// Normalised pan offset in the range -1.0 – 1.0.
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    /// Presence marker: `active`, `away`, `focus`, `offline`.
    #[serde(default = "default_presence")]
    pub presence: String,
}

fn default_accent() -> String {
    "#2DD4BF".into()
}

fn default_scale() -> f32 {
    1.0
}

fn default_presence() -> String {
    "active".into()
}

impl Default for Avatar {
    fn default() -> Self {
        Self {
            mode: AvatarMode::Gradient,
            color: default_accent(),
            photo: None,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            presence: default_presence(),
        }
    }
}

/// Cover/banner presentation state. It shares the same non-destructive photo,
/// colour, zoom and pan model as [`Avatar`] so every picture surface in a
/// product can reuse one behaviour and one picker.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cover {
    #[serde(default)]
    pub mode: AvatarMode,
    #[serde(default = "default_accent")]
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
}

impl Default for Cover {
    fn default() -> Self {
        Self {
            mode: AvatarMode::Gradient,
            color: default_accent(),
            photo: None,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

/// A labelled link or social profile.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfileLink {
    pub label: String,
    pub url: String,
}

/// The complete, structured profile of one identity.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub version: u32,
    pub display_name: String,
    pub handle: String,
    /// One-line status, e.g. "Building calm software".
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub pronouns: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub website: String,
    #[serde(default)]
    pub avatar: Avatar,
    #[serde(default)]
    pub cover: Cover,
    #[serde(default)]
    pub links: Vec<ProfileLink>,
    pub updated_at: DateTime<Utc>,
}

impl Profile {
    pub fn for_identity(identity: &Identity) -> Self {
        Self {
            version: PROFILE_VERSION,
            display_name: identity.display_name().to_string(),
            handle: identity.handle().to_string(),
            status: String::new(),
            bio: String::new(),
            pronouns: String::new(),
            location: String::new(),
            website: String::new(),
            avatar: Avatar::default(),
            cover: Cover::default(),
            links: Vec::new(),
            updated_at: identity.created_at(),
        }
    }

    /// Normalise and validate every field, returning a canonical profile.
    pub fn sanitised(mut self, identity: &Identity) -> Result<Self> {
        self.version = PROFILE_VERSION;
        self.handle = validate_handle(&self.handle)?;
        self.display_name = validate_display_name(&self.display_name)?;
        self.status = trimmed(&self.status, 80, "status")?;
        self.bio = trimmed(&self.bio, 280, "bio")?;
        self.pronouns = trimmed(&self.pronouns, 32, "pronouns")?;
        self.location = trimmed(&self.location, 64, "location")?;
        self.website = optional_url(&self.website, "website")?;

        self.avatar.color = validate_color(&self.avatar.color)?;
        self.avatar.scale = self.avatar.scale.clamp(1.0, 4.0);
        self.avatar.offset_x = self.avatar.offset_x.clamp(-1.0, 1.0);
        self.avatar.offset_y = self.avatar.offset_y.clamp(-1.0, 1.0);
        self.avatar.presence = match self.avatar.presence.as_str() {
            "active" | "away" | "focus" | "offline" => self.avatar.presence,
            _ => "active".into(),
        };
        sanitise_picture(&self.avatar.mode, self.avatar.photo.as_deref(), "avatar")?;
        self.cover.color = validate_color(&self.cover.color)?;
        self.cover.scale = self.cover.scale.clamp(1.0, 4.0);
        self.cover.offset_x = self.cover.offset_x.clamp(-1.0, 1.0);
        self.cover.offset_y = self.cover.offset_y.clamp(-1.0, 1.0);
        sanitise_picture(&self.cover.mode, self.cover.photo.as_deref(), "cover")?;

        if self.links.len() > MAX_LINKS {
            return Err(Error::InvalidProfile(format!(
                "a profile can carry at most {MAX_LINKS} links"
            )));
        }
        let mut seen = std::collections::HashSet::new();
        let mut links = Vec::with_capacity(self.links.len());
        for link in self.links {
            let label = trimmed(&link.label, 32, "link label")?;
            if label.is_empty() {
                return Err(Error::InvalidProfile("link label cannot be empty".into()));
            }
            let url = optional_url(&link.url, "link")?;
            if url.is_empty() {
                return Err(Error::InvalidProfile("link URL cannot be empty".into()));
            }
            let key = url.to_ascii_lowercase();
            if seen.insert(key) {
                links.push(ProfileLink { label, url });
            }
        }
        self.links = links;
        self.updated_at = Utc::now();
        let _ = identity;
        Ok(self)
    }
}

fn sanitise_picture(mode: &AvatarMode, photo: Option<&str>, kind: &str) -> Result<()> {
    if let Some(photo) = photo {
        if photo.trim().is_empty() || photo.len() > 512 || photo.contains('\0') {
            return Err(Error::InvalidProfile(format!("invalid {kind} photo path")));
        }
    } else if *mode == AvatarMode::Photo {
        return Err(Error::InvalidProfile(format!(
            "a photo {kind} needs a photo path"
        )));
    }
    Ok(())
}

fn trimmed(value: &str, limit: usize, field: &str) -> Result<String> {
    let value = value.trim();
    if value.chars().count() > limit {
        return Err(Error::InvalidProfile(format!(
            "{field} cannot exceed {limit} characters"
        )));
    }
    Ok(value.to_string())
}

fn optional_url(value: &str, field: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.len() > 256 {
        return Err(Error::InvalidProfile(format!("{field} is too long")));
    }
    // A website without a scheme is treated as https.
    let candidate = if value.contains("://") || value.starts_with("mailto:") {
        value.to_string()
    } else {
        format!("https://{value}")
    };
    let parsed = Url::parse(&candidate)
        .map_err(|_| Error::InvalidProfile(format!("{field} is not a valid URL")))?;
    if !matches!(
        parsed.scheme(),
        "https" | "http" | "mailto" | "tel" | "matrix" | "xmpp"
    ) {
        return Err(Error::InvalidProfile(format!(
            "{field} must use https, http, mailto, tel, matrix or xmpp"
        )));
    }
    Ok(candidate)
}

fn validate_color(value: &str) -> Result<String> {
    let value = value.trim();
    let valid = value.len() == 7
        && value.starts_with('#')
        && value[1..]
            .chars()
            .all(|character| character.is_ascii_hexdigit());
    if valid {
        Ok(value.to_ascii_uppercase())
    } else {
        Err(Error::InvalidProfile(
            "avatar colour must look like #RRGGBB".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_is_canonicalised() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let mut profile = Profile::for_identity(&identity);
        profile.handle = "@Alice".into();
        profile.status = "  hello  ".into();
        profile.website = "example.com".into();
        profile.links.push(ProfileLink {
            label: " Site ".into(),
            url: "example.com".into(),
        });
        let profile = profile.sanitised(&identity).unwrap();
        assert_eq!(profile.handle, "@alice");
        assert_eq!(profile.status, "hello");
        assert_eq!(profile.website, "https://example.com");
        assert_eq!(profile.links.len(), 1);
        assert_eq!(profile.cover.color, "#2DD4BF");
        assert_eq!(profile.avatar.color, "#2DD4BF");
    }

    #[test]
    fn cover_photo_state_is_sanitised() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let mut profile = Profile::for_identity(&identity);
        profile.cover.mode = AvatarMode::Photo;
        assert!(profile.clone().sanitised(&identity).is_err());
        profile.cover.photo = Some("/tmp/cover.jpg".into());
        profile.cover.scale = 99.0;
        let saved = profile.sanitised(&identity).unwrap();
        assert_eq!(saved.cover.scale, 4.0);
        assert_eq!(saved.cover.photo.as_deref(), Some("/tmp/cover.jpg"));
    }

    #[test]
    fn unsafe_urls_are_rejected() {
        let identity = Identity::new("alice", "Alice").unwrap();
        let mut profile = Profile::for_identity(&identity);
        profile.website = "javascript:alert(1)".into();
        assert!(profile.sanitised(&identity).is_err());
    }
}
