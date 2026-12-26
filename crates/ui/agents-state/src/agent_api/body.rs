use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::rc::Rc;

use teams_core::{Draft, MentionInput};

use crate::render::{Block, layout_blocks};

pub fn body_blocks(text: &str, mentions: &[mcp::ProposalMention]) -> Vec<Block> {
    let inputs: Vec<MentionInput> = mentions
        .iter()
        .map(|mention| MentionInput::user(&mention.user_id, &mention.name))
        .collect();
    let (html, _) =
        teams_core::apply_mentions(&Draft::from_markdown(text.trim()).to_html(), &inputs);
    layout_blocks(&teams_core::html_to_spans(&html))
}

/// An answer longer than this is shown as plain text: the conversion and the blocks of a huge
/// answer would cost more than the rendered Markdown is worth.
const RENDERED_ANSWER_LIMIT: usize = 64 * 1024;
/// More runs than the app keeps, so the cache never grows without bound.
const CACHED_ANSWERS: usize = 64;

struct CachedAnswer {
    /// Length and hash of the text the blocks were made from.
    fingerprint: (usize, u64),
    blocks: Option<Rc<Vec<Block>>>,
}

thread_local! {
    /// The converted answer of each run. An expanded chip renders many times, and the answer
    /// comes from an agent, so its size is not ours to choose.
    static ANSWERS: RefCell<HashMap<u64, CachedAnswer>> = RefCell::new(HashMap::new());
}

/// `answer_blocks` for the answer of run `run_id`, converted once per text.
pub fn run_answer_blocks(run_id: u64, text: &str) -> Option<Rc<Vec<Block>>> {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    let fingerprint = (text.len(), hasher.finish());
    ANSWERS.with_borrow_mut(|answers| {
        if let Some(cached) = answers
            .get(&run_id)
            .filter(|cached| cached.fingerprint == fingerprint)
        {
            return cached.blocks.clone();
        }
        if answers.len() >= CACHED_ANSWERS {
            answers.clear();
        }
        let blocks = answer_blocks(text).map(Rc::new);
        answers.insert(
            run_id,
            CachedAnswer {
                fingerprint,
                blocks: blocks.clone(),
            },
        );
        blocks
    })
}

/// The blocks of a finished run's answer, or `None` when it has no Markdown to render. Plain
/// text is then shown as it came: the conversion would drop its indentation and its line breaks.
pub fn answer_blocks(text: &str) -> Option<Vec<Block>> {
    if text.len() > RENDERED_ANSWER_LIMIT {
        return None;
    }
    let blocks = body_blocks(text, &[]);
    let plain = blocks.iter().all(|block| match block {
        Block::Paragraph(inline) => inline
            .segments
            .iter()
            .all(|segment| segment.style.is_plain() && segment.link.is_none()),
        _ => false,
    });
    (!plain).then_some(blocks)
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{RENDERED_ANSWER_LIMIT, answer_blocks, body_blocks, run_answer_blocks};
    use crate::render::Block;

    #[test]
    fn the_answer_of_a_run_is_converted_once_per_text() {
        let first = run_answer_blocks(901, "A **bold** word").unwrap();
        let again = run_answer_blocks(901, "A **bold** word").unwrap();
        assert!(Rc::ptr_eq(&first, &again));
        let changed = run_answer_blocks(901, "Another **bold** word").unwrap();
        assert!(!Rc::ptr_eq(&first, &changed));
        assert_eq!(run_answer_blocks(902, "Done."), None);
    }

    #[test]
    fn a_huge_answer_is_left_as_plain_text() {
        let huge = format!(
            "## Heading\n\n{}",
            "word ".repeat(RENDERED_ANSWER_LIMIT / 4)
        );
        assert!(huge.len() > RENDERED_ANSWER_LIMIT);
        assert_eq!(answer_blocks(&huge), None);
    }

    #[test]
    fn an_answer_without_markdown_is_left_as_plain_text() {
        assert_eq!(answer_blocks("Done."), None);
        assert_eq!(
            answer_blocks("\tfn first() {}\n\nresult line one\nline two\n"),
            None
        );
    }

    #[test]
    fn an_answer_with_markdown_is_rendered() {
        for answer in [
            "## Open points\n\ntext",
            "A **bold** word",
            "- one\n- two",
            "Run `cargo t` first",
            "See https://example.com/columns",
        ] {
            assert!(answer_blocks(answer).is_some(), "{answer}");
        }
    }

    #[test]
    fn the_card_body_renders_markdown_like_a_sent_message() {
        let blocks = body_blocks("- item\n- `code`", &[]);
        let [Block::List { items, ordered, .. }] = blocks.as_slice() else {
            panic!("{blocks:?}");
        };
        assert!(!ordered);
        assert_eq!(items.len(), 2);
        let Block::Paragraph(inline) = &items[1][0] else {
            panic!("{items:?}");
        };
        assert_eq!(inline.text, "code");
        assert!(inline.segments.iter().any(|segment| segment.style.code));
    }

    /// The answer of a finished run goes through here too, and agents write headings.
    #[test]
    fn a_heading_and_bold_text_lose_their_markdown_marks() {
        let blocks = body_blocks("## Open points\n\n**Why it matters:** the rest", &[]);
        let [
            Block::Heading {
                level,
                inline: heading,
            },
            Block::Paragraph(paragraph),
        ] = blocks.as_slice()
        else {
            panic!("{blocks:?}");
        };
        assert_eq!(*level, 2);
        assert_eq!(heading.text, "Open points");
        assert_eq!(paragraph.text, "Why it matters: the rest");
        assert!(paragraph.segments.iter().any(|segment| segment.style.bold));
    }

    #[test]
    fn long_bodies_keep_their_end() {
        let long = format!("{}the end", "word ".repeat(2000));
        let blocks = body_blocks(&long, &[]);
        let Block::Paragraph(inline) = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert!(inline.text.ends_with("the end"));
    }

    #[test]
    fn mentions_and_links_render_as_styled_segments() {
        let blocks = body_blocks(
            "**Hi** @Ada Example, see https://example.com/x",
            &[mcp::ProposalMention {
                user_id: "u1".to_owned(),
                name: "Ada Example".to_owned(),
            }],
        );
        let Block::Paragraph(inline) = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert!(inline.segments.iter().any(|segment| segment.style.bold));
        assert!(inline.segments.iter().any(|segment| segment.style.mention));
        assert!(inline.segments.iter().any(|segment| segment.link.is_some()));
        assert!(!inline.text.contains("**"));
    }
}
