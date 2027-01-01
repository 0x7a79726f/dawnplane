use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
#[error("invalid {enum_name} value: {value}")]
pub struct EnumParseError {
    pub enum_name: &'static str,
    pub value: i32,
}

macro_rules! int_enum {
    ($name:ident { $($variant:ident = $value:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
        #[repr(i32)]
        pub enum $name {
            $($variant = $value),+
        }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub const fn as_i32(self) -> i32 {
                self as i32
            }
        }
        impl TryFrom<i32> for $name {
            type Error = EnumParseError;
            fn try_from(value: i32) -> Result<Self, Self::Error> {
                match value {
                    $($value => Ok(Self::$variant),)+
                    _ => Err(EnumParseError {
                        enum_name: stringify!($name),
                        value,
                    }),
                }
            }
        }
        impl From<$name> for i32 {
            fn from(value: $name) -> Self {
                value.as_i32()
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.as_i32())
            }
        }
        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                serializer.serialize_i32(self.as_i32())
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = i32::deserialize(deserializer)?;
                Self::try_from(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

int_enum!(SessionStatus {
    Idle = 0,
    Running = 1,
    Closed = 2,
    Failed = 3,
});

int_enum!(ActorKind {
    Human = 0,
    Agent = 1,
    System = 2,
});

int_enum!(TaskStatus {
    Pending = 0,
    InProgress = 1,
    Blocked = 2,
    Completed = 3,
    Failed = 4,
    Cancelled = 5,
});

int_enum!(RunStatus {
    Queued = 0,
    Running = 1,
    Succeeded = 2,
    Failed = 3,
    Cancelled = 4,
    ReconciliationPending = 5,
});

int_enum!(OrganizationRole {
    Member = 0,
    Admin = 1,
    Owner = 2,
});
