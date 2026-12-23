use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::settings::AlertSound;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tune {
    NeedsYou,
    Done,
    Failed,
}

impl Tune {
    pub const fn for_notice(kind: NoticeKind, wanted: AlertSound) -> Option<Self> {
        match (wanted, kind) {
            (AlertSound::NeedsYou | AlertSound::All, NoticeKind::NeedsYou) => Some(Self::NeedsYou),
            (AlertSound::All, NoticeKind::Done) => Some(Self::Done),
            (AlertSound::All, NoticeKind::Failed) => Some(Self::Failed),
            _ => None,
        }
    }

    pub const fn wave_file(self) -> &'static [u8] {
        match self {
            Self::NeedsYou => include_bytes!("../../../../assets/sounds/needs_you.wav"),
            Self::Done => include_bytes!("../../../../assets/sounds/done.wav"),
            Self::Failed => include_bytes!("../../../../assets/sounds/failed.wav"),
        }
    }
}
