use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

static NEXT_NUMBER: AtomicU64 = AtomicU64::new(1);

macro_rules! identifier {
    ($Identifier:ident) => {
        #[derive(
            Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
        )]
        #[serde(transparent)]
        pub struct $Identifier(u64);

        impl $Identifier {
            pub fn unique() -> Self {
                Self(NEXT_NUMBER.fetch_add(1, Ordering::Relaxed))
            }

            pub const fn from_number(number: u64) -> Self {
                Self(number)
            }

            pub const fn number(self) -> u64 {
                self.0
            }
        }

        impl fmt::Display for $Identifier {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }
    };
}

identifier!(PaneId);
identifier!(TabId);
identifier!(GroupId);
