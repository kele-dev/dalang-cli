//! Token counts that mean the same thing for every CLI.
//!
//! The CLIs disagree on what "input" and "output" include, so each report is split into
//! parts that never overlap before anything is added up:
//!
//! | CLI | reported input | reported output | how it is split |
//! | --- | --- | --- | --- |
//! | claude | without cache | with thinking | as reported |
//! | codex | **with** cache | with reasoning | input minus cache read and cache write |
//! | agy | without cache | **without** thinking | output plus thinking |
//! | opencode | without cache | **without** reasoning | output plus reasoning |
//! | omp | without cache | with reasoning (never separate) | as reported |

use crate::event::Usage;
use crate::spec::CliId;

/// Token counts with the same meaning for every CLI. The parts do not overlap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TokenSplit {
    /// New input: nothing read from or written to the prompt cache.
    pub input: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    /// Everything the model wrote, reasoning included.
    pub output: Option<u64>,
    /// The part of `output` that was reasoning, where the CLI says so.
    pub reasoning: Option<u64>,
}

impl TokenSplit {
    /// Splits one CLI's report the way the module docs describe.
    pub fn of(cli: CliId, usage: &Usage) -> Self {
        match cli {
            CliId::Claude => Self {
                input: usage.input_tokens,
                cache_read: usage.cache_read_tokens,
                cache_write: usage.cache_write_tokens,
                output: usage.output_tokens,
                reasoning: usage.reasoning_tokens,
            },
            CliId::Codex => Self {
                input: usage.input_tokens.map(|input| {
                    input
                        .saturating_sub(usage.cache_read_tokens.unwrap_or(0))
                        .saturating_sub(usage.cache_write_tokens.unwrap_or(0))
                }),
                cache_read: usage.cache_read_tokens,
                cache_write: usage.cache_write_tokens,
                output: usage.output_tokens,
                reasoning: usage.reasoning_tokens,
            },
            CliId::Agy | CliId::Opencode => Self {
                input: usage.input_tokens,
                cache_read: usage.cache_read_tokens,
                cache_write: usage.cache_write_tokens,
                output: sum_opt(usage.output_tokens, usage.reasoning_tokens),
                reasoning: usage.reasoning_tokens,
            },
            CliId::Omp => Self {
                input: usage.input_tokens,
                cache_read: usage.cache_read_tokens,
                cache_write: usage.cache_write_tokens,
                output: usage.output_tokens,
                reasoning: None,
            },
        }
    }

    /// input + cache_read + cache_write + output; `None` when none of them was reported.
    pub fn total(&self) -> Option<u64> {
        let parts = [self.input, self.cache_read, self.cache_write, self.output];
        if parts.iter().all(Option::is_none) {
            None
        } else {
            Some(parts.iter().map(|p| p.unwrap_or(0)).sum())
        }
    }

    /// Adds another split to this one. Counts that are `None` on both sides stay `None`.
    pub fn add(&mut self, other: &TokenSplit) {
        self.input = sum_opt(self.input, other.input);
        self.cache_read = sum_opt(self.cache_read, other.cache_read);
        self.cache_write = sum_opt(self.cache_write, other.cache_write);
        self.output = sum_opt(self.output, other.output);
        self.reasoning = sum_opt(self.reasoning, other.reasoning);
    }
}

/// Sums two counts; `None` only when both are `None`.
fn sum_opt(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(
        input: u64,
        cache_read: Option<u64>,
        cache_write: Option<u64>,
        output: Option<u64>,
        reasoning: Option<u64>,
    ) -> Usage {
        Usage {
            input_tokens: Some(input),
            cache_read_tokens: cache_read,
            cache_write_tokens: cache_write,
            output_tokens: output,
            reasoning_tokens: reasoning,
            ..Usage::default()
        }
    }

    #[test]
    fn claude_row() {
        let s = TokenSplit::of(
            CliId::Claude,
            &usage(1200, Some(9000), Some(300), Some(210), None),
        );
        assert_eq!(s.input, Some(1200));
        assert_eq!(s.output, Some(210));
        assert_eq!(s.total(), Some(10710));
    }

    #[test]
    fn codex_row() {
        let s = TokenSplit::of(
            CliId::Codex,
            &usage(18200, Some(12000), None, Some(640), Some(210)),
        );
        assert_eq!(s.input, Some(6200));
        assert_eq!(s.output, Some(640));
        assert_eq!(s.total(), Some(18840));
    }

    #[test]
    fn agy_row() {
        let s = TokenSplit::of(
            CliId::Agy,
            &usage(30384, Some(8000), None, Some(52), Some(120)),
        );
        assert_eq!(s.input, Some(30384));
        assert_eq!(s.output, Some(172));
        assert_eq!(s.total(), Some(38556));
    }

    #[test]
    fn opencode_row() {
        let s = TokenSplit::of(
            CliId::Opencode,
            &usage(5, Some(1), Some(3), Some(2), Some(1)),
        );
        assert_eq!(s.input, Some(5));
        assert_eq!(s.output, Some(3));
        assert_eq!(s.total(), Some(12));
    }

    #[test]
    fn omp_row() {
        let s = TokenSplit::of(
            CliId::Omp,
            &usage(4000, Some(1000), Some(0), Some(70), None),
        );
        assert_eq!(s.input, Some(4000));
        assert_eq!(s.output, Some(70));
        assert_eq!(s.total(), Some(5070));
    }

    #[test]
    fn nothing_reported_is_none_for_every_cli() {
        for cli in CliId::ALL {
            assert_eq!(TokenSplit::of(cli, &Usage::default()).total(), None);
        }
    }

    #[test]
    fn add_keeps_none_and_sums_the_rest() {
        let mut a = TokenSplit::default();
        a.add(&TokenSplit::default());
        assert_eq!(a.input, None);
        let mut b = TokenSplit::default();
        b.add(&TokenSplit {
            input: Some(2),
            ..TokenSplit::default()
        });
        assert_eq!(b.input, Some(2));
    }
}
