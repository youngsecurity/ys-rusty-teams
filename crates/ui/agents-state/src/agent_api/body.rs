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

/// The blocks of a finished run's answer, or `None` when it has no Markdown to render. Plain
/// text is then shown as it came: the conversion would drop its indentation and its line breaks.
pub fn answer_blocks(text: &str) -> Option<Vec<Block>> {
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
    use super::{answer_blocks, body_blocks};
    use crate::render::Block;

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
