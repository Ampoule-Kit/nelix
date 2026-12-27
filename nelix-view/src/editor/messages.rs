//! The message below the status line, and those that wait for their turn there.
//!
//! There is room for one message, which stays until the next key. A message from a command is
//! shown at once, because it answers what the user just did. One that nobody asked for, such as
//! from a language server, waits until the user had time to read the message before it.

use std::{borrow::Cow, collections::VecDeque};

use tokio::time::{Duration, Instant};

use super::Severity;

/// How long a message stays before one that waits can take its place.
const READING_TIME: Duration = Duration::from_secs(3);

/// How many messages can wait. A server that sends more than this isn't worth listening to.
const MAX_WAITING: usize = 8;

type Text = Cow<'static, str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// Something that the user did.
    Command,
    /// Something that happened by itself.
    Background,
    /// How far background work is. Any other message is more important.
    Progress,
}

#[derive(Debug)]
struct Shown {
    text: Text,
    severity: Severity,
    source: Source,
    since: Instant,
}

#[derive(Debug, Default)]
pub(super) struct Messages {
    shown: Option<Shown>,
    waiting: VecDeque<(Text, Severity)>,
}

impl Messages {
    pub fn shown(&self) -> Option<(&Text, &Severity)> {
        let shown = self.shown.as_ref()?;
        Some((&shown.text, &shown.severity))
    }

    /// Removes the message that is shown, but not those that wait.
    pub fn clear(&mut self) {
        self.shown = None;
    }

    /// Shows the result of a command. A background message that the user had no time to read is
    /// shown again later.
    pub fn show(&mut self, text: Text, severity: Severity, now: Instant) {
        let unread = self
            .shown
            .take()
            .filter(|shown| shown.source == Source::Background && now < shown.since + READING_TIME);
        if let Some(unread) = unread {
            self.waiting.push_front((unread.text, unread.severity));
            self.limit_waiting();
        }
        self.set(text, severity, Source::Command, now);
    }

    /// Shows a message about something that happened by itself, now or when it is its turn.
    pub fn notify(&mut self, text: Text, severity: Severity, now: Instant) {
        let is_shown = self.shown.as_ref().is_some_and(|shown| shown.text == text);
        if is_shown || self.waiting.iter().any(|(waiting, _)| *waiting == text) {
            return;
        }
        self.waiting.push_back((text, severity));
        self.limit_waiting();
        self.advance(now);
    }

    /// Shows how far background work is, unless there is another message. `None` when it is done.
    pub fn progress(&mut self, text: Option<Text>, now: Instant) {
        let shown = self.shown.as_ref();
        if shown.is_some_and(|shown| shown.source != Source::Progress) {
            return;
        }
        match text {
            Some(text) => self.set(text, Severity::Info, Source::Progress, now),
            None => self.clear(),
        }
    }

    /// Whether the message is an error from a command.
    pub fn is_command_error(&self) -> bool {
        self.shown.as_ref().is_some_and(|shown| {
            shown.source == Source::Command && shown.severity == Severity::Error
        })
    }

    /// When to call [`Self::advance`], if a message waits that can be shown without a key press.
    pub fn next_turn(&self) -> Option<Instant> {
        self.next_waiting()?;
        Some(match &self.shown {
            Some(shown) if shown.source != Source::Progress => shown.since + READING_TIME,
            _ => Instant::now(),
        })
    }

    /// Shows the next message that waits, if it is its turn.
    pub fn advance(&mut self, now: Instant) {
        let unread = self.shown.as_ref().is_some_and(|shown| {
            shown.source != Source::Progress && now < shown.since + READING_TIME
        });
        if unread {
            return;
        }
        if let Some((text, severity)) = self
            .next_waiting()
            .and_then(|next| self.waiting.remove(next))
        {
            self.set(text, severity, Source::Background, now);
        }
    }

    /// The first message that may replace the one that is shown. An error stays until the user
    /// presses a key, unless there is another error.
    fn next_waiting(&self) -> Option<usize> {
        let shown = self.shown.as_ref();
        let least = shown
            .filter(|shown| shown.source != Source::Progress)
            .map_or(Severity::Hint, |shown| shown.severity);
        self.waiting
            .iter()
            .position(|(_, severity)| *severity >= least)
    }

    fn set(&mut self, text: Text, severity: Severity, source: Source, now: Instant) {
        self.shown = Some(Shown {
            text,
            severity,
            source,
            since: now,
        });
    }

    /// Drops the oldest of the least severe messages if there are too many.
    fn limit_waiting(&mut self) {
        if self.waiting.len() <= MAX_WAITING {
            return;
        }
        let waiting = self.waiting.iter().enumerate();
        if let Some((oldest, _)) = waiting.min_by_key(|(_, (_, severity))| *severity) {
            self.waiting.remove(oldest);
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn text(messages: &Messages) -> Option<&str> {
        messages.shown().map(|(text, _)| text.as_ref())
    }

    #[test]
    fn a_background_message_waits_until_the_one_before_it_is_read() {
        let mut messages = Messages::default();
        let now = Instant::now();
        messages.show("written".into(), Severity::Info, now);
        messages.notify("indexed".into(), Severity::Info, now);
        assert_eq!(text(&messages), Some("written"));
        assert_eq!(messages.next_turn(), Some(now + READING_TIME));

        messages.advance(now + READING_TIME);
        assert_eq!(text(&messages), Some("indexed"));
        assert_eq!(messages.next_turn(), None);
    }

    #[test]
    fn a_background_message_is_shown_at_once_if_there_is_no_other() {
        let mut messages = Messages::default();
        let now = Instant::now();
        messages.notify("indexed".into(), Severity::Info, now);
        assert_eq!(text(&messages), Some("indexed"));

        messages.notify("failed".into(), Severity::Error, now);
        messages.clear();
        assert!(messages.next_turn().is_some());
        messages.advance(now);
        assert_eq!(text(&messages), Some("failed"));
    }

    #[test]
    fn an_error_stays_until_a_key_press_or_another_error() {
        let mut messages = Messages::default();
        let now = Instant::now();
        messages.show("not saved".into(), Severity::Error, now);
        messages.notify("indexed".into(), Severity::Info, now);
        assert_eq!(messages.next_turn(), None);
        messages.advance(now + READING_TIME);
        assert_eq!(text(&messages), Some("not saved"));

        messages.notify("crashed".into(), Severity::Error, now + READING_TIME);
        assert_eq!(text(&messages), Some("crashed"));
        messages.clear();
        messages.advance(now + READING_TIME);
        assert_eq!(text(&messages), Some("indexed"));
    }

    #[test]
    fn a_command_replaces_a_background_message_only_until_it_is_read() {
        let mut messages = Messages::default();
        let now = Instant::now();
        messages.notify("failed".into(), Severity::Error, now);
        messages.show("written".into(), Severity::Info, now);
        assert_eq!(text(&messages), Some("written"));
        messages.advance(now + READING_TIME);
        assert_eq!(text(&messages), Some("failed"));

        messages.show("written".into(), Severity::Info, now + READING_TIME * 2);
        assert_eq!(messages.next_turn(), None);
    }

    #[test]
    fn progress_gives_way_to_every_message() {
        let mut messages = Messages::default();
        let now = Instant::now();
        messages.progress(Some("10%".into()), now);
        messages.progress(Some("20%".into()), now);
        assert_eq!(text(&messages), Some("20%"));
        messages.notify("indexed".into(), Severity::Info, now);
        assert_eq!(text(&messages), Some("indexed"));

        messages.progress(Some("30%".into()), now);
        messages.progress(None, now);
        assert_eq!(text(&messages), Some("indexed"));

        messages.clear();
        messages.progress(Some("40%".into()), now);
        messages.progress(None, now);
        assert_eq!(text(&messages), None);
    }

    #[test]
    fn repeated_and_too_many_messages_are_dropped() {
        let mut messages = Messages::default();
        let now = Instant::now();
        messages.show("written".into(), Severity::Info, now);
        messages.notify("failed".into(), Severity::Error, now);
        messages.notify("failed".into(), Severity::Error, now);
        assert_eq!(messages.waiting.len(), 1);

        for i in 0..MAX_WAITING * 2 {
            messages.notify(i.to_string().into(), Severity::Info, now);
        }
        assert_eq!(messages.waiting.len(), MAX_WAITING);
        assert_eq!(messages.waiting[0].0, "failed");
    }
}
