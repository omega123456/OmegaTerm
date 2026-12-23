use std::collections::BTreeMap;

const LONGEST_CHANGE: usize = 12;
const ENOUGH_TO_RECOGNISE: usize = 6;
const EXTRA_LINE: &str = "an extra line arrived";

#[derive(Clone, Copy)]
pub struct Typed<'text> {
    pub place: &'text str,
    pub text: &'text [u8],
}

struct WaitingLines<'text> {
    waiting: &'text [Vec<u8>],
    expected: usize,
}

#[derive(Default)]
pub struct Differences(BTreeMap<String, Occurrences>);

struct Occurrences {
    first: String,
    count: usize,
}

enum Change<'text> {
    Cut {
        missing: usize,
    },
    LineGoesOn,
    Replaced {
        sent: &'text [u8],
        arrived: &'text [u8],
    },
    Unrecognisable,
}

#[derive(Clone, Copy)]
struct ReplacedLengths {
    sent: usize,
    arrived: usize,
}

struct Rest<'text> {
    sent: &'text [u8],
    arrived: &'text [u8],
}

impl Differences {
    pub fn note_echo(&mut self) {
        self.note("the echo stayed on, and typed text came back", "the screen");
    }

    pub fn compare_lines(&mut self, sent: &[Vec<u8>], arrived: &[Vec<u8>]) {
        let mut waiting = arrived;
        for (index, text) in sent.iter().enumerate() {
            let place = format!("line {}", index + 1);
            let typed = Typed {
                place: &place,
                text,
            };
            let lines = WaitingLines {
                waiting,
                expected: sent.len() - index,
            };
            waiting = self.compare_next(typed, lines);
        }
        for _ in waiting {
            self.note(EXTRA_LINE, "the end");
        }
    }

    fn compare_next<'text>(
        &mut self,
        typed: Typed<'_>,
        lines: WaitingLines<'text>,
    ) -> &'text [Vec<u8>] {
        let extra = lines.count_before(typed);
        for _ in 0..extra {
            self.note(EXTRA_LINE, typed.place);
        }
        let waiting = &lines.waiting[extra..];
        let next = waiting.split_first().filter(|_| !lines.misses(typed));
        let Some((arrived, others)) = next else {
            self.note("a line never arrived", typed.place);
            return waiting;
        };
        self.compare(typed, arrived);
        others
    }

    pub fn compare(&mut self, typed: Typed<'_>, arrived: &[u8]) {
        let rest = Rest {
            sent: typed.text,
            arrived,
        };
        for change in rest {
            self.note(&change.text(), typed.place);
        }
    }

    pub fn into_texts(self) -> Vec<String> {
        let text = |(what, seen): (String, Occurrences)| {
            format!("{what} (first in {}, times: {})", seen.first, seen.count)
        };
        self.0.into_iter().map(text).collect()
    }

    fn note(&mut self, what: &str, place: &str) {
        let occurrences = self.0.entry(what.into()).or_insert_with(|| Occurrences {
            first: place.into(),
            count: 0,
        });
        occurrences.count += 1;
    }
}

impl WaitingLines<'_> {
    fn count_before(&self, typed: Typed<'_>) -> usize {
        let spare_lines = self.waiting.len().saturating_sub(self.expected);
        self.waiting
            .iter()
            .take(spare_lines)
            .take_while(|line| !begins_like(typed.text, line))
            .count()
    }

    fn misses(&self, typed: Typed<'_>) -> bool {
        let next = self.waiting.first();
        let is_next = next.is_some_and(|line| begins_like(typed.text, line));
        self.waiting.len() < self.expected && !is_next
    }
}

impl<'text> Iterator for Rest<'text> {
    type Item = Change<'text>;

    fn next(&mut self) -> Option<Change<'text>> {
        self.skip_what_is_alike();
        match (self.sent.len(), self.arrived.len()) {
            (0, 0) => None,
            (missing, 0) => {
                self.sent = &[];
                Some(Change::Cut { missing })
            }
            (0, _) => {
                self.arrived = &[];
                Some(Change::LineGoesOn)
            }
            _ => Some(self.take_replaced()),
        }
    }
}

impl<'text> Rest<'text> {
    fn skip_what_is_alike(&mut self) {
        let pairs = self.sent.iter().zip(self.arrived);
        let alike = pairs.take_while(|(sent, arrived)| sent == arrived).count();
        self.sent = &self.sent[alike..];
        self.arrived = &self.arrived[alike..];
    }

    fn take_replaced(&mut self) -> Change<'text> {
        let shortest = ReplacedLengths::from_short_to_long()
            .find(|lengths| self.continues_alike_after(*lengths));
        let Some(lengths) = shortest else {
            self.sent = &[];
            self.arrived = &[];
            return Change::Unrecognisable;
        };
        let replaced = Change::Replaced {
            sent: &self.sent[..lengths.sent],
            arrived: &self.arrived[..lengths.arrived],
        };
        self.sent = &self.sent[lengths.sent..];
        self.arrived = &self.arrived[lengths.arrived..];
        replaced
    }

    fn continues_alike_after(&self, lengths: ReplacedLengths) -> bool {
        let sent = self.sent.get(lengths.sent..);
        let arrived = self.arrived.get(lengths.arrived..);
        sent.zip(arrived)
            .is_some_and(|(sent, arrived)| begins_like(sent, arrived))
    }
}

impl ReplacedLengths {
    fn from_short_to_long() -> impl Iterator<Item = Self> {
        (1..=LONGEST_CHANGE).flat_map(|total| {
            (0..=total).map(move |sent| Self {
                sent,
                arrived: total - sent,
            })
        })
    }
}

impl Change<'_> {
    fn text(&self) -> String {
        match self {
            Self::Cut { missing } => format!("cut, the last {missing} characters are missing"),
            Self::LineGoesOn => "more follows, Enter was lost or changed".into(),
            Self::Unrecognisable => "the rest is not recognisable".into(),
            Self::Replaced { sent, arrived } => replaced_text(sent, arrived),
        }
    }
}

fn replaced_text(sent: &[u8], arrived: &[u8]) -> String {
    let kind = kind_of_character(sent, arrived);
    let sent_text = sent.escape_ascii();
    let arrived_text = arrived.escape_ascii();
    if arrived.is_empty() {
        return format!("{kind} lost: `{sent_text}`");
    }
    if sent.is_empty() {
        return format!("{kind} added: `{arrived_text}`");
    }
    format!("{kind} changed: `{sent_text}` became `{arrived_text}`")
}

fn kind_of_character(sent: &[u8], arrived: &[u8]) -> &'static str {
    let has_control = sent.iter().chain(arrived).any(u8::is_ascii_control);
    if has_control {
        return "control character";
    }
    "printable character"
}

fn begins_like(sent: &[u8], arrived: &[u8]) -> bool {
    beginning(sent) == beginning(arrived)
}

fn beginning(text: &[u8]) -> &[u8] {
    &text[..text.len().min(ENOUGH_TO_RECOGNISE)]
}
