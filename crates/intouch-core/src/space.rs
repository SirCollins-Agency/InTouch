//! Ring 2 — the universal Space engine.
//!
//! A Space is the organisational primitive behind Communities, Agencies and
//! Platforms. It owns membership, roles, channels, announcements, events,
//! resources and organisational boundaries. Space content is exchanged over
//! the same signed, end-to-end encrypted envelopes as direct messages, so a
//! relay never sees a group message in the clear.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::crypto;
use crate::encoding::{b64_decode, b64_encode};
use crate::error::{Error, Result};
use crate::identity::{Identity, IdentityId, validate_display_name, validate_handle};

pub const SPACE_VERSION: u32 = 1;
pub const SPACE_INVITE_PREFIX: &str = "intouch://space/";
pub const SPACE_MESSAGE_CONTENT_TYPE: &str = "application/intouch-space+json";
pub const MAX_MEMBERS: usize = 500;
pub const MAX_CHANNELS: usize = 64;
pub const MAX_BODY_CHARS: usize = 8000;

/// The three organisational configurations of a Space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceKind {
    #[default]
    Community,
    Agency,
    Platform,
}

impl SpaceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Community => "Community",
            Self::Agency => "Agency",
            Self::Platform => "Platform",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceVisibility {
    #[default]
    Private,
    Unlisted,
    Public,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JoinPolicy {
    /// Only a signed space invitation can add a member.
    #[default]
    Invite,
    /// A member may request access; an admin approves.
    Request,
    /// Anyone with the link may join.
    Open,
}

/// Roles are ordered: an owner outranks an admin, who outranks a moderator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceRole {
    Owner,
    Admin,
    Moderator,
    #[default]
    Member,
    Guest,
}

impl SpaceRole {
    pub fn rank(self) -> u8 {
        match self {
            Self::Owner => 4,
            Self::Admin => 3,
            Self::Moderator => 2,
            Self::Member => 1,
            Self::Guest => 0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Owner => "Owner",
            Self::Admin => "Admin",
            Self::Moderator => "Moderator",
            Self::Member => "Member",
            Self::Guest => "Guest",
        }
    }

    pub fn can_manage_space(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_manage_members(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_moderate(self) -> bool {
        self.rank() >= Self::Moderator.rank()
    }

    pub fn can_announce(self) -> bool {
        self.rank() >= Self::Moderator.rank()
    }
}

/// Fine-grained capability checked by the core before every mutation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    ManageSpace,
    ManageMembers,
    ManageChannels,
    PostAnnouncement,
    CreateEvent,
    ManageResources,
    SendMessages,
    Moderate,
}

impl Permission {
    fn allowed(self, role: SpaceRole) -> bool {
        match self {
            Self::ManageSpace => role.can_manage_space(),
            Self::ManageMembers => role.can_manage_members(),
            Self::ManageChannels => role.can_manage_space(),
            Self::PostAnnouncement => role.can_announce(),
            Self::CreateEvent => role.rank() >= SpaceRole::Member.rank(),
            Self::ManageResources => role.rank() >= SpaceRole::Member.rank(),
            Self::SendMessages => role.rank() >= SpaceRole::Guest.rank(),
            Self::Moderate => role.can_moderate(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceMember {
    pub id: IdentityId,
    pub handle: String,
    pub display_name: String,
    pub role: SpaceRole,
    pub joined_at: DateTime<Utc>,
    #[serde(default)]
    pub last_seen: Option<DateTime<Utc>>,
    /// The member's signing key, pinned when they join.
    #[serde(default)]
    pub signing_key: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChannelKind {
    #[default]
    Text,
    Announcement,
    Stage,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: ChannelKind,
    #[serde(default)]
    pub topic: String,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub position: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Announcement {
    pub id: String,
    pub channel_id: String,
    pub author_id: IdentityId,
    pub author_name: String,
    pub title: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceEvent {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub starts_at: DateTime<Utc>,
    #[serde(default)]
    pub ends_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub channel_id: String,
    pub created_by: IdentityId,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceResource {
    pub id: String,
    pub title: String,
    /// A URL, note or reference. Binary attachments arrive in a later ring.
    pub reference: String,
    #[serde(default)]
    pub kind: String,
    pub added_by: IdentityId,
    pub created_at: DateTime<Utc>,
}

/// An explicit organisational boundary, e.g. "Client work · do not share".
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Boundary {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub applies_to_channel: String,
}

/// The full Space record. `secret` is the group capability used to invite and
/// is only ever stored inside the encrypted vault (and inside a signed,
/// expiring invitation).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Space {
    pub version: u32,
    pub id: String,
    #[serde(default)]
    pub kind: SpaceKind,
    pub name: String,
    pub handle: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_color")]
    pub color: String,
    pub owner_id: IdentityId,
    #[serde(default)]
    pub visibility: SpaceVisibility,
    #[serde(default)]
    pub join_policy: JoinPolicy,
    /// Base64url 32-byte group secret. Never serialised to the UI.
    pub secret: String,
    #[serde(default)]
    pub members: Vec<SpaceMember>,
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub announcements: Vec<Announcement>,
    #[serde(default)]
    pub events: Vec<SpaceEvent>,
    #[serde(default)]
    pub resources: Vec<SpaceResource>,
    #[serde(default)]
    pub boundaries: Vec<Boundary>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_color() -> String {
    "#C8FF4D".into()
}

/// A safe projection for clients: everything except the group secret.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceView {
    pub version: u32,
    pub id: String,
    pub kind: SpaceKind,
    pub kind_label: String,
    pub name: String,
    pub handle: String,
    pub description: String,
    pub color: String,
    pub owner_id: IdentityId,
    pub visibility: SpaceVisibility,
    pub join_policy: JoinPolicy,
    pub role: SpaceRole,
    pub member_count: usize,
    pub channel_count: usize,
    pub members: Vec<SpaceMember>,
    pub channels: Vec<Channel>,
    pub announcements: Vec<Announcement>,
    pub events: Vec<SpaceEvent>,
    pub resources: Vec<SpaceResource>,
    pub boundaries: Vec<Boundary>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A lightweight row for the Spaces list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceSummary {
    pub id: String,
    pub kind: SpaceKind,
    pub kind_label: String,
    pub name: String,
    pub handle: String,
    pub description: String,
    pub color: String,
    pub role: SpaceRole,
    pub member_count: usize,
    pub channel_count: usize,
    pub event_count: usize,
    pub resource_count: usize,
    pub last_activity: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceMessage {
    pub version: u32,
    pub space_id: String,
    pub channel_id: String,
    pub space_name: String,
    pub sender_id: IdentityId,
    pub sender_handle: String,
    pub sender_name: String,
    pub body: String,
    pub sent_at: DateTime<Utc>,
    pub nonce: String,
}

/// A message retained locally, with delivery state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceMessageRecord {
    pub id: Uuid,
    pub space_id: String,
    pub channel_id: String,
    pub sender_id: IdentityId,
    pub sender_name: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub direction: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envelope_json: Option<String>,
}

/// A signed, expiring capability that carries a Space and its group secret.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpaceInvite {
    pub space: Space,
    pub inviter_id: IdentityId,
    pub inviter_signing_key: String,
    pub expires_at: DateTime<Utc>,
    pub signature: String,
}

impl Space {
    pub fn new(
        kind: SpaceKind,
        name: &str,
        handle: &str,
        description: &str,
        owner: &Identity,
        color: Option<&str>,
    ) -> Result<Self> {
        let name = validate_name(name)?;
        let handle = validate_handle(handle)?;
        let description = description.trim();
        if description.chars().count() > 500 {
            return Err(Error::InvalidSpace(
                "description cannot exceed 500 characters".into(),
            ));
        }
        let now = Utc::now();
        let id = format!("spc_{}", &Uuid::new_v4().simple().to_string()[..16]);
        let secret = b64_encode(&crypto::random_bytes::<32>());
        let owner_member = SpaceMember {
            id: owner.id().clone(),
            handle: owner.handle().to_string(),
            display_name: owner.display_name().to_string(),
            role: SpaceRole::Owner,
            joined_at: now,
            last_seen: Some(now),
            signing_key: owner.public().signing_key,
        };
        let general = Channel {
            id: "general".into(),
            name: "general".into(),
            kind: ChannelKind::Text,
            topic: "The front door".into(),
            created_at: now,
            archived: false,
            position: 0,
        };
        let announcements = Channel {
            id: "announcements".into(),
            name: "announcements".into(),
            kind: ChannelKind::Announcement,
            topic: "Broadcast updates from the team".into(),
            created_at: now,
            archived: false,
            position: 1,
        };
        Ok(Self {
            version: SPACE_VERSION,
            id,
            kind,
            name,
            handle,
            description: description.to_string(),
            color: validate_color(color.unwrap_or("#C8FF4D"))?,
            owner_id: owner.id().clone(),
            visibility: SpaceVisibility::Private,
            join_policy: JoinPolicy::Invite,
            secret,
            members: vec![owner_member],
            channels: vec![general, announcements],
            announcements: Vec::new(),
            events: Vec::new(),
            resources: Vec::new(),
            boundaries: Vec::new(),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn role_of(&self, id: &IdentityId) -> Option<SpaceRole> {
        self.members
            .iter()
            .find(|member| &member.id == id)
            .map(|member| member.role)
    }

    pub fn is_member(&self, id: &IdentityId) -> bool {
        self.role_of(id).is_some()
    }

    pub fn require(&self, id: &IdentityId, permission: Permission) -> Result<SpaceRole> {
        let role = self
            .role_of(id)
            .ok_or_else(|| Error::PermissionDenied("you are not a member of this Space".into()))?;
        if !permission.allowed(role) {
            return Err(Error::PermissionDenied(format!(
                "{} cannot perform this action",
                role.label()
            )));
        }
        Ok(role)
    }

    pub fn add_member(
        &mut self,
        member_id: &IdentityId,
        handle: &str,
        display_name: &str,
        signing_key: &str,
        role: SpaceRole,
    ) -> Result<()> {
        if role == SpaceRole::Owner {
            return Err(Error::InvalidSpace("a Space has exactly one owner".into()));
        }
        let handle = validate_handle(handle)?;
        let display_name = validate_display_name(display_name)?;
        if let Some(existing) = self
            .members
            .iter_mut()
            .find(|member| &member.id == member_id)
        {
            if existing.role == SpaceRole::Owner {
                return Err(Error::PermissionDenied(
                    "the owner cannot be replaced".into(),
                ));
            }
            existing.handle = handle;
            existing.display_name = display_name;
            existing.signing_key = signing_key.to_string();
            return Ok(());
        }
        if self.members.len() >= MAX_MEMBERS {
            return Err(Error::InvalidSpace("this Space is full".into()));
        }
        self.members.push(SpaceMember {
            id: member_id.clone(),
            handle,
            display_name,
            role,
            joined_at: Utc::now(),
            last_seen: Some(Utc::now()),
            signing_key: signing_key.to_string(),
        });
        self.updated_at = Utc::now();
        Ok(())
    }

    pub fn set_role(
        &mut self,
        actor: &IdentityId,
        target: &IdentityId,
        role: SpaceRole,
    ) -> Result<()> {
        let actor_role = self.require(actor, Permission::ManageMembers)?;
        if role == SpaceRole::Owner {
            return Err(Error::PermissionDenied(
                "ownership transfer is not available in this ring".into(),
            ));
        }
        let target_role = self
            .role_of(target)
            .ok_or_else(|| Error::NotFound("that person is not a member".into()))?;
        if target_role == SpaceRole::Owner {
            return Err(Error::PermissionDenied(
                "the owner's role cannot be changed".into(),
            ));
        }
        if actor_role != SpaceRole::Owner && actor_role.rank() <= target_role.rank() {
            return Err(Error::PermissionDenied(
                "you cannot change a role equal to or above your own".into(),
            ));
        }
        let member = self
            .members
            .iter_mut()
            .find(|member| &member.id == target)
            .ok_or_else(|| Error::NotFound("that person is not a member".into()))?;
        member.role = role;
        self.updated_at = Utc::now();
        Ok(())
    }

    pub fn touch_member(&mut self, id: &IdentityId) {
        if let Some(member) = self.members.iter_mut().find(|member| &member.id == id) {
            member.last_seen = Some(Utc::now());
        }
    }

    pub fn add_channel(
        &mut self,
        actor: &IdentityId,
        name: &str,
        kind: ChannelKind,
        topic: &str,
    ) -> Result<Channel> {
        self.require(actor, Permission::ManageChannels)?;
        if self.channels.len() >= MAX_CHANNELS {
            return Err(Error::InvalidSpace(
                "this Space has too many channels".into(),
            ));
        }
        let name = channel_slug(name)?;
        if self.channels.iter().any(|channel| channel.name == name) {
            return Err(Error::Conflict(format!("#{name} already exists")));
        }
        let topic = topic.trim();
        if topic.chars().count() > 160 {
            return Err(Error::InvalidSpace("channel topic is too long".into()));
        }
        let channel = Channel {
            id: format!("chn_{}", &Uuid::new_v4().simple().to_string()[..10]),
            name,
            kind,
            topic: topic.to_string(),
            created_at: Utc::now(),
            archived: false,
            position: self.channels.len() as i32,
        };
        self.channels.push(channel.clone());
        self.updated_at = Utc::now();
        Ok(channel)
    }

    pub fn post_announcement(
        &mut self,
        author: &Identity,
        channel_id: &str,
        title: &str,
        body: &str,
    ) -> Result<Announcement> {
        self.require(author.id(), Permission::PostAnnouncement)?;
        let title = title.trim();
        let body = body.trim();
        if title.is_empty() || title.chars().count() > 120 {
            return Err(Error::InvalidSpace(
                "announcement titles must be 1–120 characters".into(),
            ));
        }
        if body.is_empty() || body.chars().count() > MAX_BODY_CHARS {
            return Err(Error::InvalidSpace(
                "announcement body is empty or too long".into(),
            ));
        }
        let channel_id = if channel_id.trim().is_empty() {
            self.channels
                .iter()
                .find(|channel| channel.kind == ChannelKind::Announcement)
                .map(|channel| channel.id.clone())
                .unwrap_or_else(|| "announcements".into())
        } else {
            channel_id.trim().to_string()
        };
        if !self.channels.iter().any(|channel| channel.id == channel_id) {
            return Err(Error::NotFound("channel not found".into()));
        }
        let announcement = Announcement {
            id: format!("ann_{}", &Uuid::new_v4().simple().to_string()[..10]),
            channel_id,
            author_id: author.id().clone(),
            author_name: author.display_name().to_string(),
            title: title.to_string(),
            body: body.to_string(),
            created_at: Utc::now(),
            pinned: true,
        };
        self.announcements.insert(0, announcement.clone());
        self.announcements.truncate(100);
        self.updated_at = Utc::now();
        Ok(announcement)
    }

    pub fn add_event(
        &mut self,
        actor: &IdentityId,
        title: &str,
        description: &str,
        starts_at: DateTime<Utc>,
        ends_at: Option<DateTime<Utc>>,
        location: &str,
    ) -> Result<SpaceEvent> {
        self.require(actor, Permission::CreateEvent)?;
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 120 {
            return Err(Error::InvalidSpace(
                "event titles must be 1–120 characters".into(),
            ));
        }
        if ends_at.is_some_and(|end| end < starts_at) {
            return Err(Error::InvalidSpace(
                "an event cannot end before it starts".into(),
            ));
        }
        let event = SpaceEvent {
            id: format!("evt_{}", &Uuid::new_v4().simple().to_string()[..10]),
            title: title.to_string(),
            description: description.trim().chars().take(500).collect(),
            starts_at,
            ends_at,
            location: location.trim().chars().take(120).collect(),
            channel_id: String::new(),
            created_by: actor.clone(),
            created_at: Utc::now(),
        };
        self.events.push(event.clone());
        self.events.sort_by_key(|event| event.starts_at);
        self.updated_at = Utc::now();
        Ok(event)
    }

    pub fn add_resource(
        &mut self,
        actor: &IdentityId,
        title: &str,
        reference: &str,
        kind: &str,
    ) -> Result<SpaceResource> {
        self.require(actor, Permission::ManageResources)?;
        let title = title.trim();
        let reference = reference.trim();
        if title.is_empty() || reference.is_empty() {
            return Err(Error::InvalidSpace(
                "resources need a title and a reference".into(),
            ));
        }
        if title.chars().count() > 120 || reference.chars().count() > 500 {
            return Err(Error::InvalidSpace("resource fields are too long".into()));
        }
        let resource = SpaceResource {
            id: format!("res_{}", &Uuid::new_v4().simple().to_string()[..10]),
            title: title.to_string(),
            reference: reference.to_string(),
            kind: kind.trim().to_ascii_lowercase(),
            added_by: actor.clone(),
            created_at: Utc::now(),
        };
        self.resources.insert(0, resource.clone());
        self.updated_at = Utc::now();
        Ok(resource)
    }

    pub fn add_boundary(
        &mut self,
        actor: &IdentityId,
        name: &str,
        description: &str,
        channel_id: &str,
    ) -> Result<Boundary> {
        self.require(actor, Permission::ManageSpace)?;
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(Error::InvalidSpace(
                "boundary names must be 1–80 characters".into(),
            ));
        }
        let boundary = Boundary {
            id: format!("bnd_{}", &Uuid::new_v4().simple().to_string()[..10]),
            name: name.to_string(),
            description: description.trim().chars().take(300).collect(),
            applies_to_channel: channel_id.trim().to_string(),
        };
        self.boundaries.push(boundary.clone());
        self.updated_at = Utc::now();
        Ok(boundary)
    }

    pub fn invite(&self, inviter: &Identity, ttl_hours: i64) -> Result<SpaceInvite> {
        self.require(inviter.id(), Permission::ManageMembers)?;
        let ttl = ttl_hours.clamp(1, 24 * 30);
        let mut invite = SpaceInvite {
            space: self.clone(),
            inviter_id: inviter.id().clone(),
            inviter_signing_key: inviter.public().signing_key,
            expires_at: Utc::now() + Duration::hours(ttl),
            signature: String::new(),
        };
        invite.signature = crypto::sign_bytes(inviter.signing_key(), &invite.signing_bytes());
        Ok(invite)
    }

    pub fn view_for(&self, viewer: &IdentityId) -> SpaceView {
        SpaceView {
            version: self.version,
            id: self.id.clone(),
            kind: self.kind,
            kind_label: self.kind.label().into(),
            name: self.name.clone(),
            handle: self.handle.clone(),
            description: self.description.clone(),
            color: self.color.clone(),
            owner_id: self.owner_id.clone(),
            visibility: self.visibility,
            join_policy: self.join_policy,
            role: self.role_of(viewer).unwrap_or(SpaceRole::Guest),
            member_count: self.members.len(),
            channel_count: self.channels.len(),
            members: self.members.clone(),
            channels: self.channels.clone(),
            announcements: self.announcements.clone(),
            events: self.events.clone(),
            resources: self.resources.clone(),
            boundaries: self.boundaries.clone(),
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }

    pub fn summary_for(
        &self,
        viewer: &IdentityId,
        last_activity: Option<DateTime<Utc>>,
    ) -> SpaceSummary {
        SpaceSummary {
            id: self.id.clone(),
            kind: self.kind,
            kind_label: self.kind.label().into(),
            name: self.name.clone(),
            handle: self.handle.clone(),
            description: self.description.clone(),
            color: self.color.clone(),
            role: self.role_of(viewer).unwrap_or(SpaceRole::Guest),
            member_count: self.members.len(),
            channel_count: self.channels.len(),
            event_count: self.events.len(),
            resource_count: self.resources.len(),
            last_activity: last_activity.or(Some(self.updated_at)),
        }
    }

    /// Validate the secret and reduce a potentially hostile invitation snapshot.
    pub fn sanitise_snapshot(mut self) -> Result<Self> {
        if self.version != SPACE_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if !self.id.starts_with("spc_") || self.id.len() < 12 {
            return Err(Error::InvalidSpace("invalid Space identifier".into()));
        }
        self.name = validate_name(&self.name)?;
        self.handle = validate_handle(&self.handle)?;
        self.color = validate_color(&self.color)?;
        let secret = b64_decode(&self.secret)?;
        if secret.len() != 32 {
            return Err(Error::InvalidSpace("invalid Space secret".into()));
        }
        self.members.truncate(MAX_MEMBERS);
        self.channels.truncate(MAX_CHANNELS);
        self.announcements.truncate(100);
        self.events.truncate(200);
        self.resources.truncate(200);
        self.boundaries.truncate(50);
        Ok(self)
    }
}

impl SpaceInvite {
    pub fn from_uri(uri: &str) -> Result<Self> {
        let trimmed = uri.trim();
        let Some(rest) = trimmed.strip_prefix(SPACE_INVITE_PREFIX) else {
            return Err(Error::InvalidSpace(
                "space invitations start with intouch://space/".into(),
            ));
        };
        let token = rest
            .split(['?', '#'])
            .next()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| Error::InvalidSpace("space invitation token is missing".into()))?;
        let bytes = b64_decode(token)?;
        let invite: Self = serde_json::from_slice(&bytes)?;
        invite.verify()?;
        Ok(invite)
    }

    pub fn to_uri(&self) -> Result<String> {
        let json = serde_json::to_vec(self)?;
        Ok(format!("{SPACE_INVITE_PREFIX}{}", b64_encode(&json)))
    }

    pub fn verify(&self) -> Result<()> {
        if self.expires_at < Utc::now() {
            return Err(Error::InviteExpired);
        }
        let key = crypto::verifying_key_from_b64(&self.inviter_signing_key)?;
        if crypto::identity_id_for_signing_key(&key) != self.inviter_id.as_str() {
            return Err(Error::InvalidSpace(
                "inviter identity does not match signing key".into(),
            ));
        }
        crypto::verify_bytes(&key, &self.signing_bytes(), &self.signature)?;
        let space = self.space.clone().sanitise_snapshot()?;
        let role = space
            .role_of(&self.inviter_id)
            .ok_or_else(|| Error::InvalidSpace("inviter is not a member".into()))?;
        if !role.can_manage_members() {
            return Err(Error::PermissionDenied(
                "the inviter cannot add members".into(),
            ));
        }
        Ok(())
    }

    /// Verify the invitation and add the local identity to the Space.
    pub fn accept(&self, identity: &Identity) -> Result<Space> {
        self.verify()?;
        let mut space = self.space.clone().sanitise_snapshot()?;
        space.add_member(
            identity.id(),
            identity.handle(),
            identity.display_name(),
            &identity.public().signing_key,
            SpaceRole::Member,
        )?;
        space.touch_member(identity.id());
        space.updated_at = Utc::now();
        Ok(space)
    }

    fn signing_bytes(&self) -> Vec<u8> {
        let mut bytes = b"intouch.space.invite.v1\n".to_vec();
        bytes.extend(
            serde_json::to_vec(&(
                &self.space,
                &self.inviter_id,
                &self.inviter_signing_key,
                self.expires_at,
            ))
            .expect("space invitation is serialisable"),
        );
        bytes
    }
}

impl SpaceMessage {
    pub fn new(space: &Space, channel_id: &str, sender: &Identity, body: &str) -> Result<Self> {
        let body = body.trim_end();
        if body.trim().is_empty() {
            return Err(Error::InvalidSpace("message cannot be empty".into()));
        }
        if body.chars().count() > MAX_BODY_CHARS {
            return Err(Error::InvalidSpace("message is too long".into()));
        }
        if !space
            .channels
            .iter()
            .any(|channel| channel.id == channel_id)
        {
            return Err(Error::NotFound("channel not found".into()));
        }
        Ok(Self {
            version: SPACE_VERSION,
            space_id: space.id.clone(),
            channel_id: channel_id.to_string(),
            space_name: space.name.clone(),
            sender_id: sender.id().clone(),
            sender_handle: sender.handle().to_string(),
            sender_name: sender.display_name().to_string(),
            body: body.to_string(),
            sent_at: Utc::now(),
            nonce: crypto::random_token(),
        })
    }

    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(value: &str) -> Result<Self> {
        let message: Self = serde_json::from_str(value)?;
        if message.version != SPACE_VERSION {
            return Err(Error::UnsupportedVersion(message.version));
        }
        Ok(message)
    }
}

fn validate_name(value: &str) -> Result<String> {
    let value = value.trim();
    if value.chars().count() < 2 || value.chars().count() > 64 {
        return Err(Error::InvalidSpace(
            "Space names must be 2–64 characters".into(),
        ));
    }
    Ok(value.to_string())
}

fn channel_slug(value: &str) -> Result<String> {
    let value = value.trim().trim_start_matches('#');
    let slug = value.to_ascii_lowercase();
    let valid = (2..=32).contains(&slug.len())
        && slug
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'));
    if valid {
        Ok(slug)
    } else {
        Err(Error::InvalidSpace(
            "channel names use 2–32 letters, numbers, hyphens or underscores".into(),
        ))
    }
}

fn validate_color(value: &str) -> Result<String> {
    let value = value.trim();
    if value.len() == 7
        && value.starts_with('#')
        && value[1..]
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        Ok(value.to_ascii_uppercase())
    } else {
        Err(Error::InvalidSpace(
            "Space colour must look like #RRGGBB".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner() -> Identity {
        Identity::new("alice", "Alice").unwrap()
    }

    #[test]
    fn space_can_be_created_and_invited() {
        let alice = owner();
        let mut space = Space::new(
            SpaceKind::Agency,
            "OneOrigin",
            "oneorigin",
            "A studio",
            &alice,
            None,
        )
        .unwrap();
        assert_eq!(space.role_of(alice.id()), Some(SpaceRole::Owner));
        assert_eq!(space.channels.len(), 2);

        let bob = Identity::new("bob", "Bob").unwrap();
        let invite = space.invite(&alice, 24).unwrap();
        let uri = invite.to_uri().unwrap();
        let parsed = SpaceInvite::from_uri(&uri).unwrap();
        let joined = parsed.accept(&bob).unwrap();
        assert_eq!(joined.role_of(bob.id()), Some(SpaceRole::Member));

        space
            .add_member(
                bob.id(),
                bob.handle(),
                bob.display_name(),
                &bob.public().signing_key,
                SpaceRole::Moderator,
            )
            .unwrap();
        space
            .add_channel(alice.id(), "design", ChannelKind::Text, "Work in progress")
            .unwrap();
        assert!(
            space
                .add_channel(bob.id(), "ops", ChannelKind::Text, "")
                .is_err()
        );
        let message = SpaceMessage::new(&space, "general", &alice, "Hello team").unwrap();
        let decoded = SpaceMessage::from_json(&message.to_json().unwrap()).unwrap();
        assert_eq!(decoded.body, "Hello team");
    }

    #[test]
    fn a_member_cannot_escalate_roles() {
        let alice = owner();
        let mut space =
            Space::new(SpaceKind::Community, "Garden", "garden", "", &alice, None).unwrap();
        let bob = Identity::new("bob", "Bob").unwrap();
        space
            .add_member(
                bob.id(),
                bob.handle(),
                bob.display_name(),
                &bob.public().signing_key,
                SpaceRole::Member,
            )
            .unwrap();
        assert!(
            space
                .set_role(bob.id(), bob.id(), SpaceRole::Admin)
                .is_err()
        );
    }
}
