//! Unicode bidirectional analysis with explicit logical and visual indices.
//!
//! This is an analysis API, not a string transformation. The source remains in
//! logical order, including directional controls. Resolve paragraphs before
//! shaping, shape each directional/script/font run in its resolved direction,
//! choose line breaks in logical order, then call [`BidiText::line`] (or
//! [`BidiText::line_with_clusters`]) for each final line. This applies Unicode
//! rules L1 and L2 per line, rather than reversing a whole wrapped paragraph.
//!
//! Cluster slots are abstract units, not pixel coordinates or glyph indices.
//! Mirroring, shaping, script/font segmentation and pixel hit testing remain
//! the layout engine's responsibility. The fork's [`super::Galley`] renderer
//! consumes these maps after directional shaping and logical wrapping.

use core::ops::Range;

use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{ByteIndex, ByteRange, ByteRangeExt as _, CharIndex, CharRange};

/// Paragraph base direction. Auto uses the first strong character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BidiDirection {
    #[default]
    Auto,
    LeftToRight,
    RightToLeft,
}

impl BidiDirection {
    fn level(self) -> Option<Level> {
        match self {
            Self::Auto => None,
            Self::LeftToRight => Some(Level::ltr()),
            Self::RightToLeft => Some(Level::rtl()),
        }
    }
}

/// Logical paragraph bounds in the unmodified source text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BidiParagraph {
    pub bytes: ByteRange,
    pub chars: CharRange,
    /// Unicode resolved embedding level; odd levels run right-to-left.
    pub level: u8,
}

/// A directional run, in logical source coordinates.
///
/// The caller must additionally split this by script, font face and format
/// before shaping. The byte order within the run must remain logical.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct BidiRun {
    pub bytes: ByteRange,
    pub chars: CharRange,
    pub level: u8,
}

impl BidiRun {
    pub fn is_rtl(&self) -> bool {
        self.level % 2 == 1
    }
}

/// A source boundary's association with adjacent logical text.
///
/// One logical boundary can have two visual locations at a direction change.
/// This association is independent of the preference between wrapped rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum BidiAffinity {
    /// Associate with the preceding cluster in logical order.
    Upstream,
    /// Associate with the following cluster in logical order.
    #[default]
    Downstream,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BidiCaret {
    /// Absolute Unicode scalar boundary in the original source.
    pub index: CharIndex,
    pub affinity: BidiAffinity,
}

/// Invalid layout input is rejected without slicing at unchecked offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BidiError {
    /// Missing paragraph or a line extending outside that paragraph.
    LineOutsideParagraph,
    /// A reversed range, out-of-bounds offset, or a boundary inside UTF-8.
    InvalidBoundary,
    /// Clusters must be nonempty and partition the whole line in logical order.
    InvalidClusterPartition,
    /// A cluster spans resolved embedding levels; split the shaping run first.
    ClusterCrossesDirectionalRun,
}

/// Analysis borrowing the original, unmodified logical source.
#[derive(Debug)]
pub struct BidiText<'text> {
    info: BidiInfo<'text>,
    /// One UTF-8 byte boundary per Unicode scalar, plus the end sentinel.
    char_bytes: Vec<ByteIndex>,
    paragraphs: Vec<BidiParagraph>,
}

impl<'text> BidiText<'text> {
    pub fn new(text: &'text str, direction: BidiDirection) -> Self {
        let info = BidiInfo::new(text, direction.level());
        let char_bytes: Vec<_> = text
            .char_indices()
            .map(|(byte, _)| ByteIndex(byte))
            .chain(core::iter::once(ByteIndex(text.len())))
            .collect();
        let mut paragraphs: Vec<_> = info
            .paragraphs
            .iter()
            .map(|para| BidiParagraph {
                bytes: ByteIndex(para.range.start)..ByteIndex(para.range.end),
                chars: CharIndex(char_bytes.partition_point(|byte| byte.0 < para.range.start))
                    ..CharIndex(char_bytes.partition_point(|byte| byte.0 < para.range.end)),
                level: para.level.number(),
            })
            .collect();
        // A useful empty editor has one paragraph and one caret position.
        if paragraphs.is_empty() {
            paragraphs.push(BidiParagraph {
                bytes: ByteIndex::ZERO..ByteIndex::ZERO,
                chars: CharIndex::ZERO..CharIndex::ZERO,
                level: direction.level().unwrap_or_else(Level::ltr).number(),
            });
        }
        Self {
            info,
            char_bytes,
            paragraphs,
        }
    }

    pub fn text(&self) -> &'text str {
        self.info.text
    }

    pub fn paragraphs(&self) -> &[BidiParagraph] {
        &self.paragraphs
    }

    pub fn byte_from_char(&self, index: CharIndex) -> Option<ByteIndex> {
        self.char_bytes.get(index.0).copied()
    }

    /// Rejects offsets inside a multi-byte character.
    pub fn char_from_byte(&self, index: ByteIndex) -> Option<CharIndex> {
        self.char_bytes.binary_search(&index).ok().map(CharIndex)
    }

    pub(crate) fn resolved_level(&self, byte: ByteIndex) -> Option<u8> {
        self.info.levels.get(byte.0).map(|level| level.number())
    }

    pub(crate) fn has_rtl(&self) -> bool {
        self.info.has_rtl()
    }

    /// Directional shaping runs in logical order, before line-specific L1.
    pub fn logical_runs(&self, paragraph: usize) -> Option<Vec<BidiRun>> {
        let paragraph = self.paragraphs.get(paragraph)?;
        let mut runs: Vec<BidiRun> = Vec::new();
        for chr in paragraph.chars.start.0..paragraph.chars.end.0 {
            let start = self.char_bytes[chr];
            let end = self.char_bytes[chr + 1];
            let level = self.info.levels[start.0].number();
            if let Some(last) = runs.last_mut()
                && last.level == level
            {
                last.bytes.end = end;
                last.chars.end = CharIndex(chr + 1);
            } else {
                runs.push(BidiRun {
                    bytes: start..end,
                    chars: CharIndex(chr)..CharIndex(chr + 1),
                    level,
                });
            }
        }
        Some(runs)
    }

    /// Map a final line, retaining extended grapheme clusters as indivisible units.
    ///
    /// If shaping joins graphemes (e.g. a ligature), pass the actual shaping
    /// clusters to [`Self::line_with_clusters`] instead. No glyph shaping or
    /// bracket mirroring is performed by this method.
    ///
    /// # Errors
    ///
    /// Returns [`BidiError`] for an invalid UTF-8 boundary, a line outside the
    /// requested paragraph, or a grapheme spanning distinct directional runs.
    pub fn line(&self, paragraph: usize, bytes: ByteRange) -> Result<BidiLine, BidiError> {
        self.validate_line(paragraph, &bytes)?;
        let clusters: Vec<_> = bytes
            .slice(self.text())
            .grapheme_indices(true)
            .map(|(start, grapheme)| (bytes.start + start)..(bytes.start + start + grapheme.len()))
            .collect();
        self.line_with_clusters(paragraph, bytes, &clusters)
    }

    /// Map a final line using shaping clusters in ascending logical byte order.
    ///
    /// Each cluster is placed as one unit. Characters within a cluster retain
    /// their logical order; they are never individually reversed. Cluster
    /// offsets must be absolute in the original source, even if a shaper emits
    /// offsets relative to a run (and in descending order for RTL).
    ///
    /// # Errors
    ///
    /// Returns [`BidiError`] if the line is invalid, the clusters do not form
    /// a complete logical partition, or a cluster crosses directional levels.
    pub fn line_with_clusters(
        &self,
        paragraph: usize,
        bytes: ByteRange,
        clusters: &[ByteRange],
    ) -> Result<BidiLine, BidiError> {
        self.validate_line(paragraph, &bytes)?;
        let chars = self
            .char_from_byte(bytes.start)
            .ok_or(BidiError::InvalidBoundary)?
            ..self
                .char_from_byte(bytes.end)
                .ok_or(BidiError::InvalidBoundary)?;
        let levels = if bytes.is_empty() {
            Vec::new()
        } else {
            self.info
                .reordered_levels(&self.info.paragraphs[paragraph], bytes.as_usize())
        };
        let mut expected = bytes.start;
        let mut logical_clusters = Vec::with_capacity(clusters.len());
        let mut cluster_levels = Vec::with_capacity(clusters.len());
        for cluster in clusters {
            if cluster.start != expected || cluster.start >= cluster.end || cluster.end > bytes.end
            {
                return Err(BidiError::InvalidClusterPartition);
            }
            let start = self
                .char_from_byte(cluster.start)
                .ok_or(BidiError::InvalidBoundary)?;
            let end = self
                .char_from_byte(cluster.end)
                .ok_or(BidiError::InvalidBoundary)?;
            let level = levels[cluster.start.0];
            if (start.0..end.0).any(|chr| levels[self.char_bytes[chr].0] != level) {
                return Err(BidiError::ClusterCrossesDirectionalRun);
            }
            logical_clusters.push(BidiRun {
                bytes: cluster.clone(),
                chars: start..end,
                level: level.number(),
            });
            cluster_levels.push(level);
            expected = cluster.end;
        }
        if expected != bytes.end {
            return Err(BidiError::InvalidClusterPartition);
        }
        let cluster_order = BidiInfo::reorder_visual(&cluster_levels);
        let visual_clusters: Vec<_> = cluster_order
            .into_iter()
            .map(|logical| logical_clusters[logical].clone())
            .collect();
        let visual_to_logical: Vec<_> = visual_clusters
            .iter()
            .flat_map(|cluster| (cluster.chars.start.0..cluster.chars.end.0).map(CharIndex))
            .collect();
        let mut logical_to_visual = vec![0; chars.end.0 - chars.start.0];
        for (visual, logical) in visual_to_logical.iter().enumerate() {
            logical_to_visual[logical.0 - chars.start.0] = visual;
        }
        Ok(BidiLine {
            bytes,
            chars,
            visual_clusters,
            visual_to_logical,
            logical_to_visual,
        })
    }

    /// A physical row can contain several UAX paragraphs when hard wrapping is
    /// disabled, or when a paragraph separator is rendered as a control.
    /// Resolve L1/L2 independently for each intersection and concatenate their
    /// visual clusters without reversing the order of the paragraphs.
    pub(crate) fn row_with_clusters(
        &self,
        bytes: ByteRange,
        clusters: &[ByteRange],
    ) -> Result<BidiLine, BidiError> {
        if let Some(paragraph) = self.paragraphs.iter().position(|paragraph| {
            paragraph.bytes.start <= bytes.start && bytes.end <= paragraph.bytes.end
        }) {
            return self.line_with_clusters(paragraph, bytes, clusters);
        }
        let chars = self
            .char_from_byte(bytes.start)
            .ok_or(BidiError::InvalidBoundary)?
            ..self
                .char_from_byte(bytes.end)
                .ok_or(BidiError::InvalidBoundary)?;
        if bytes.start > bytes.end {
            return Err(BidiError::InvalidBoundary);
        }
        let mut visual_clusters = Vec::new();
        let mut cluster_start = 0;
        let mut expected = bytes.start;
        for (index, paragraph) in self.paragraphs.iter().enumerate() {
            let start = paragraph.bytes.start.max(bytes.start);
            let end = paragraph.bytes.end.min(bytes.end);
            if start >= end {
                continue;
            }
            if start != expected {
                return Err(BidiError::LineOutsideParagraph);
            }
            let count = clusters[cluster_start..].partition_point(|cluster| cluster.end <= end);
            let line = self.line_with_clusters(
                index,
                start..end,
                &clusters[cluster_start..cluster_start + count],
            )?;
            visual_clusters.extend(line.visual_clusters);
            cluster_start += count;
            expected = end;
        }
        if expected != bytes.end || cluster_start != clusters.len() {
            return Err(BidiError::InvalidClusterPartition);
        }
        let visual_to_logical: Vec<_> = visual_clusters
            .iter()
            .flat_map(|cluster| (cluster.chars.start.0..cluster.chars.end.0).map(CharIndex))
            .collect();
        let mut logical_to_visual = vec![0; chars.end.0 - chars.start.0];
        for (visual, logical) in visual_to_logical.iter().enumerate() {
            logical_to_visual[logical.0 - chars.start.0] = visual;
        }
        Ok(BidiLine {
            bytes,
            chars,
            visual_clusters,
            visual_to_logical,
            logical_to_visual,
        })
    }

    fn validate_line(&self, paragraph: usize, bytes: &ByteRange) -> Result<(), BidiError> {
        if bytes.start > bytes.end
            || self.char_from_byte(bytes.start).is_none()
            || self.char_from_byte(bytes.end).is_none()
        {
            return Err(BidiError::InvalidBoundary);
        }
        let paragraph = self
            .paragraphs
            .get(paragraph)
            .ok_or(BidiError::LineOutsideParagraph)?;
        if bytes.start < paragraph.bytes.start || paragraph.bytes.end < bytes.end {
            return Err(BidiError::LineOutsideParagraph);
        }
        Ok(())
    }
}

/// Bidirectional line mapping, after logical wrapping and line-specific L1/L2.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct BidiLine {
    bytes: ByteRange,
    chars: CharRange,
    visual_clusters: Vec<BidiRun>,
    visual_to_logical: Vec<CharIndex>,
    logical_to_visual: Vec<usize>,
}

impl BidiLine {
    pub(crate) fn make_relative(&mut self) {
        for cluster in &mut self.visual_clusters {
            cluster.bytes.start = ByteIndex(cluster.bytes.start.0 - self.bytes.start.0);
            cluster.bytes.end = ByteIndex(cluster.bytes.end.0 - self.bytes.start.0);
            cluster.chars.start = CharIndex(cluster.chars.start.0 - self.chars.start.0);
            cluster.chars.end = CharIndex(cluster.chars.end.0 - self.chars.start.0);
        }
        for logical in &mut self.visual_to_logical {
            logical.0 -= self.chars.start.0;
        }
        self.bytes.end = ByteIndex(self.bytes.end.0 - self.bytes.start.0);
        self.bytes.start = ByteIndex::ZERO;
        self.chars.end = CharIndex(self.chars.end.0 - self.chars.start.0);
        self.chars.start = CharIndex::ZERO;
    }
    pub fn bytes(&self) -> ByteRange {
        self.bytes.clone()
    }

    pub fn chars(&self) -> CharRange {
        self.chars.clone()
    }

    /// Indivisible clusters in left-to-right visual order.
    pub fn visual_clusters(&self) -> &[BidiRun] {
        &self.visual_clusters
    }

    /// Absolute logical scalar index for each line-relative visual scalar slot.
    ///
    /// This is a mapping only, not a display string: glyph order and bracket
    /// mirroring must come from shaping each directional run.
    pub fn visual_to_logical(&self) -> &[CharIndex] {
        &self.visual_to_logical
    }

    pub fn visual_from_logical(&self, logical: CharIndex) -> Option<usize> {
        if logical < self.chars.start {
            return None;
        }
        self.logical_to_visual
            .get(logical.0 - self.chars.start.0)
            .copied()
    }

    /// Visual cluster edge for an associated logical caret.
    ///
    /// Interior cluster boundaries have no independent caret and return `None`.
    /// A caret facing away from an outer line edge also returns `None`; its
    /// affinity belongs to the neighbouring wrapped line.
    pub fn visual_edge(&self, caret: BidiCaret) -> Option<usize> {
        if self.visual_clusters.is_empty() && caret.index == self.chars.start {
            return Some(0);
        }
        self.visual_clusters
            .iter()
            .enumerate()
            .find_map(|(slot, cluster)| match caret.affinity {
                BidiAffinity::Downstream if caret.index == cluster.chars.start => {
                    Some(slot + usize::from(cluster.is_rtl()))
                }
                BidiAffinity::Upstream if caret.index == cluster.chars.end => {
                    Some(slot + usize::from(!cluster.is_rtl()))
                }
                _ => None,
            })
    }

    /// Carets touching the left and right sides of a visual cluster edge.
    ///
    /// Both can be meaningful at a direction change. Pixel hit testing chooses
    /// the appropriate side and retains the returned affinity. The two entries
    /// can reference the same logical boundary with different affinities.
    pub fn carets_at_edge(&self, edge: usize) -> [Option<BidiCaret>; 2] {
        if edge > self.visual_clusters.len() {
            return [None, None];
        }
        if self.visual_clusters.is_empty() {
            return [
                Some(BidiCaret {
                    index: self.chars.start,
                    affinity: BidiAffinity::Downstream,
                }),
                None,
            ];
        }
        let left = edge
            .checked_sub(1)
            .and_then(|slot| self.visual_clusters.get(slot))
            .map(|cluster| BidiCaret {
                index: if cluster.is_rtl() {
                    cluster.chars.start
                } else {
                    cluster.chars.end
                },
                affinity: if cluster.is_rtl() {
                    BidiAffinity::Downstream
                } else {
                    BidiAffinity::Upstream
                },
            });
        let right = self.visual_clusters.get(edge).map(|cluster| BidiCaret {
            index: if cluster.is_rtl() {
                cluster.chars.end
            } else {
                cluster.chars.start
            },
            affinity: if cluster.is_rtl() {
                BidiAffinity::Upstream
            } else {
                BidiAffinity::Downstream
            },
        });
        [left, right]
    }

    /// Visual cluster spans covered by a logical selection.
    ///
    /// A contiguous logical selection can yield disjoint visual spans. Selecting
    /// part of a shaped cluster covers that whole cluster; glyph recolouring
    /// must use the same coverage. Ranges outside this line are clipped.
    pub fn selection_spans(&self, selection: CharRange) -> Vec<Range<usize>> {
        let mut spans: Vec<Range<usize>> = Vec::new();
        if selection.start >= selection.end {
            return spans;
        }
        for (visual, cluster) in self.visual_clusters.iter().enumerate() {
            if cluster.chars.start < selection.end && selection.start < cluster.chars.end {
                if let Some(last) = spans.last_mut()
                    && last.end == visual
                {
                    last.end += 1;
                } else {
                    spans.push(visual..visual + 1);
                }
            }
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_line(text: &BidiText<'_>) -> BidiLine {
        text.line(0, ByteRange::full(text.text()))
            .expect("valid line")
    }

    fn visual_indices(line: &BidiLine) -> Vec<usize> {
        line.visual_to_logical()
            .iter()
            .map(|index| index.0)
            .collect()
    }

    #[test]
    fn ltr_identity_and_utf8_indices_are_distinct() {
        let text = BidiText::new("aé😀", BidiDirection::Auto);
        assert_eq!(visual_indices(&full_line(&text)), [0, 1, 2]);
        assert_eq!(text.byte_from_char(CharIndex(2)), Some(ByteIndex(3)));
        assert_eq!(text.char_from_byte(ByteIndex(3)), Some(CharIndex(2)));
        assert_eq!(text.char_from_byte(ByteIndex(2)), None);
        assert_eq!(text.byte_from_char(CharIndex(3)), Some(ByteIndex(7)));
        assert_eq!(text.byte_from_char(CharIndex(4)), None);
    }

    #[test]
    fn rtl_and_embedded_numbers_have_expected_order() {
        let hebrew = BidiText::new("אבג", BidiDirection::Auto);
        assert_eq!(hebrew.paragraphs()[0].level, 1);
        assert_eq!(visual_indices(&full_line(&hebrew)), [2, 1, 0]);

        let mixed = BidiText::new("abc אבג 12", BidiDirection::Auto);
        assert_eq!(
            visual_indices(&full_line(&mixed)),
            [0, 1, 2, 3, 8, 9, 7, 6, 5, 4]
        );
    }

    #[test]
    fn arabic_mixed_with_latin_and_digits_keeps_logical_source() {
        let source = "مرحبا abc 123";
        let text = BidiText::new(source, BidiDirection::Auto);
        assert_eq!(
            visual_indices(&full_line(&text)),
            [6, 7, 8, 9, 10, 11, 12, 5, 4, 3, 2, 1, 0]
        );
        assert_eq!(text.text(), source);
        let runs = text.logical_runs(0).expect("paragraph");
        assert!(runs[0].is_rtl());
        assert_eq!(runs[0].bytes.start, ByteIndex(0));
        assert_eq!(runs.last().expect("run").bytes.end, ByteIndex(source.len()));
    }

    #[test]
    fn line_reset_applies_after_wrapping() {
        let source = "a אב  גד";
        let text = BidiText::new(source, BidiDirection::Auto);
        let end = text.byte_from_char(CharIndex(6)).expect("boundary");
        let first = text.line(0, ByteIndex(0)..end).expect("first wrapped line");
        let second = text
            .line(0, end..ByteIndex(source.len()))
            .expect("second wrapped line");
        // The trailing spaces belong at the line's LTR end, not inside RTL.
        assert_eq!(visual_indices(&first), [0, 1, 3, 2, 4, 5]);
        assert_eq!(visual_indices(&second), [7, 6]);
        assert_eq!(second.visual_from_logical(CharIndex(6)), Some(1));
        assert_eq!(second.visual_from_logical(CharIndex(5)), None);
    }

    #[test]
    fn grapheme_clusters_preserve_combining_marks_and_emoji() {
        let text = BidiText::new("באַ", BidiDirection::Auto);
        let line = full_line(&text);
        assert_eq!(visual_indices(&line), [1, 2, 0]);
        assert_eq!(line.visual_clusters().len(), 2);
        assert_eq!(line.visual_clusters()[0].chars, CharIndex(1)..CharIndex(3));
        let interior = BidiCaret {
            index: CharIndex(2),
            affinity: BidiAffinity::Downstream,
        };
        assert_eq!(line.visual_edge(interior), None);
        let selection = line.selection_spans(CharIndex(2)..CharIndex(3));
        assert_eq!(selection.len(), 1);
        assert_eq!(selection[0], 0..1);

        let emoji = BidiText::new("א👨‍👩‍👧‍👦ב", BidiDirection::Auto);
        let line = full_line(&emoji);
        assert_eq!(line.visual_clusters().len(), 3);
        assert_eq!(line.visual_clusters()[1].chars, CharIndex(1)..CharIndex(8));
    }

    #[test]
    fn shaped_ligature_cluster_remains_indivisible() {
        let text = BidiText::new("אבfiג", BidiDirection::Auto);
        let clusters = [
            ByteIndex(0)..ByteIndex(2),
            ByteIndex(2)..ByteIndex(4),
            ByteIndex(4)..ByteIndex(6),
            ByteIndex(6)..ByteIndex(8),
        ];
        let line = text
            .line_with_clusters(0, ByteRange::full(text.text()), &clusters)
            .expect("ligature clusters");
        assert_eq!(visual_indices(&line), [4, 2, 3, 1, 0]);
        assert_eq!(line.visual_clusters()[1].bytes, ByteIndex(4)..ByteIndex(6));
        assert_eq!(
            line.visual_edge(BidiCaret {
                index: CharIndex(3),
                affinity: BidiAffinity::Upstream
            }),
            None
        );
    }

    #[test]
    fn selections_can_have_disjoint_visual_spans() {
        let text = BidiText::new("a אב c", BidiDirection::Auto);
        let line = full_line(&text);
        assert_eq!(
            line.selection_spans(CharIndex(1)..CharIndex(3)),
            [1..2, 3..4]
        );
        let selection = line.selection_spans(CharIndex(0)..CharIndex(99));
        assert_eq!(selection.len(), 1);
        assert_eq!(selection[0], 0..6);
        assert_eq!(line.selection_spans(CharIndex(2)..CharIndex(2)), []);
    }

    #[test]
    fn direction_boundary_retains_two_caret_locations() {
        let text = BidiText::new("a אב c", BidiDirection::Auto);
        let line = full_line(&text);
        let upstream = BidiCaret {
            index: CharIndex(2),
            affinity: BidiAffinity::Upstream,
        };
        let downstream = BidiCaret {
            index: CharIndex(2),
            affinity: BidiAffinity::Downstream,
        };
        assert_eq!(line.visual_edge(upstream), Some(2));
        assert_eq!(line.visual_edge(downstream), Some(4));
        assert_eq!(line.carets_at_edge(2)[0], Some(upstream));
        assert_eq!(line.carets_at_edge(4)[0], Some(downstream));
    }

    #[test]
    fn caret_and_scalar_maps_round_trip_across_scripts_and_controls() {
        for source in [
            "abc",
            "אבג",
            "مرحبا",
            "a אב (12) c",
            "مرحبا (42) abc",
            "a\u{2067}אב 12\u{2069} c",
            "a\u{202e}abc\u{202c} z",
            "بِسْمِ ١٢٣",
            "הַיי e\u{301}",
            "日本語 한국어 ไทย",
            "א👨‍👩‍👧‍👦ב",
        ] {
            let text = BidiText::new(source, BidiDirection::Auto);
            let line = full_line(&text);
            assert_eq!(
                line.visual_to_logical().len(),
                source.chars().count(),
                "{source:?}"
            );
            for (slot, &logical) in line.visual_to_logical().iter().enumerate() {
                assert_eq!(line.visual_from_logical(logical), Some(slot), "{source:?}");
            }
            for edge in 0..=line.visual_clusters().len() {
                for caret in line.carets_at_edge(edge).into_iter().flatten() {
                    assert_eq!(line.visual_edge(caret), Some(edge), "{source:?}");
                }
            }
            assert_eq!(text.text(), source);
        }
    }

    #[test]
    fn paragraphs_use_absolute_indices_and_reject_cross_paragraph_lines() {
        let text = BidiText::new("א\nab", BidiDirection::Auto);
        assert_eq!(text.paragraphs().len(), 2);
        assert_eq!(text.paragraphs()[1].chars, CharIndex(2)..CharIndex(4));
        let line = text
            .line(1, ByteIndex(3)..ByteIndex(5))
            .expect("second paragraph");
        assert_eq!(visual_indices(&line), [2, 3]);
        assert_eq!(
            text.line(0, ByteRange::full(text.text())),
            Err(BidiError::LineOutsideParagraph)
        );
        assert_eq!(
            text.line(2, ByteIndex(0)..ByteIndex(0)),
            Err(BidiError::LineOutsideParagraph)
        );
        assert_eq!(
            BidiText::new("a\u{2029}ב", BidiDirection::Auto)
                .paragraphs()
                .len(),
            2
        );
    }

    #[test]
    fn empty_text_and_empty_wrapped_line_have_a_caret() {
        let text = BidiText::new("", BidiDirection::RightToLeft);
        assert_eq!(text.paragraphs()[0].level, 1);
        let line = full_line(&text);
        assert_eq!(line.visual_to_logical(), []);
        assert_eq!(
            line.visual_edge(line.carets_at_edge(0)[0].expect("empty caret")),
            Some(0)
        );
        assert_eq!(line.carets_at_edge(1), [None, None]);
        let text = BidiText::new("abc", BidiDirection::Auto);
        let line = text
            .line(0, ByteIndex(1)..ByteIndex(1))
            .expect("empty line");
        assert_eq!(
            line.carets_at_edge(0)[0].expect("caret").index,
            CharIndex(1)
        );
    }

    #[test]
    fn malformed_line_and_cluster_ranges_are_rejected() {
        let text = BidiText::new("aא", BidiDirection::Auto);
        assert_eq!(
            text.line(0, ByteIndex(2)..ByteIndex(3)),
            Err(BidiError::InvalidBoundary)
        );
        assert_eq!(
            text.line(0, ByteIndex(3)..ByteIndex(1)),
            Err(BidiError::InvalidBoundary)
        );
        assert_eq!(
            text.line(0, ByteIndex(0)..ByteIndex(9)),
            Err(BidiError::InvalidBoundary)
        );
        let whole = ByteRange::full(text.text());
        assert_eq!(
            text.line_with_clusters(0, whole.clone(), &[]),
            Err(BidiError::InvalidClusterPartition)
        );
        assert_eq!(
            text.line_with_clusters(0, whole.clone(), core::slice::from_ref(&whole)),
            Err(BidiError::ClusterCrossesDirectionalRun)
        );
        for clusters in [
            vec![ByteIndex(0)..ByteIndex(1), ByteIndex(0)..ByteIndex(3)],
            vec![ByteIndex(1)..ByteIndex(3)],
            vec![ByteIndex(0)..ByteIndex(0)],
        ] {
            assert_eq!(
                text.line_with_clusters(0, whole.clone(), &clusters),
                Err(BidiError::InvalidClusterPartition)
            );
        }
    }
}
