macro_rules! named_choices {
    (
        $(#[$attribute:meta])*
        pub enum $Choice:ident {
            $($(#[$variant_attribute:meta])* $Variant:ident => $name:literal),+ $(,)?
        }
    ) => {
        $(#[$attribute])*
        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            ::enum_map::Enum,
            ::serde::Deserialize,
            ::serde::Serialize,
        )]
        pub enum $Choice {
            $($(#[$variant_attribute])* #[serde(rename = $name)] $Variant),+
        }

        impl $Choice {
            pub const ALL: &'static [Self] = &[$(Self::$Variant),+];

            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$Variant => $name),+
                }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|choice| choice.name() == name)
            }
        }

        impl ::std::fmt::Display for $Choice {
            fn fmt(&self, formatter: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                formatter.write_str(self.name())
            }
        }
    };
}
