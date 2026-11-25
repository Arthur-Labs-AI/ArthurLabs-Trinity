//! CGv2.5 Phase 1b: deterministic native segmentation.
//!
//! Replaces generative P1 claim extraction on the critical path. Every
//! segment is a sentence (or bullet line) of the body with an exact UTF-8
//! span. Clauses are deliberately *not* split at commas or semicolons, so a
//! compound condition ("only if A, unless B") stays inside one segment and
//! is additionally exposed as condition spans. The title is attached as
//! context. Identity is revision-bound through the projection fingerprint
//! (see `storage::graph_v2_claims`), while embeddings are reused across
//! revisions whenever the embedded text is byte-identical.
//!
//! The cues below are lexical hints for downstream reasoning only; nothing
//! here asserts a relationship or a truth value.

use super::claims::{
    Claim, ClaimExtractor, ClaimId, Condition, ConditionKind, EpistemicStatus, Extraction,
    ExtractionFailure, ExtractionStatus, Field, Modality, Polarity, Snapshot, Span,
};
use super::CLAIMS_VERSION;

pub const SEGMENTS_VERSION: &str = "cg25.segments.1";
/// Mirrors the index's per-object cap; later segments are dropped and the
/// extraction is marked partial so the object is never silently truncated.
pub const MAX_SEGMENTS: usize = 256;

#[derive(Debug, Default, Clone, Copy)]
pub struct SegmentExtractor;

impl ClaimExtractor for SegmentExtractor {
    fn version(&self) -> &str {
        SEGMENTS_VERSION
    }

    fn extract<'a>(
        &'a self,
        snapshot: &'a Snapshot,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Extraction, ExtractionFailure>> + Send + 'a>,
    > {
        Box::pin(async move { Ok(segment(snapshot)) })
    }
}

/// Pure and deterministic: equal snapshots give equal extractions.
pub fn segment(snapshot: &Snapshot) -> Extraction {
    let title = trimmed(&snapshot.title, 0, snapshot.title.len());
    let context: Vec<Span> = title
        .map(|(s, e)| span(snapshot, Field::Title, s, e))
        .into_iter()
        .collect();
    let subject = title
        .map(|(s, e)| snapshot.title[s..e].to_string())
        .unwrap_or_else(|| "source".into());
    let mut ranges: Vec<(Field, usize, usize)> = sentences(&snapshot.body)
        .into_iter()
        .map(|(s, e)| (Field::Body, s, e))
        .collect();
    if ranges.is_empty() {
        if let Some((s, e)) = title {
            ranges.push((Field::Title, s, e));
        }
    }
    let partial = ranges.len() > MAX_SEGMENTS;
    let claims = ranges
        .into_iter()
        .take(MAX_SEGMENTS)
        .enumerate()
        .map(|(index, (field, start, end))| {
            let anchor = span(snapshot, field, start, end);
            let text = anchor.quote.clone();
            let conditions = conditions(&text)
                .into_iter()
                .map(|(kind, s, e)| Condition {
                    kind,
                    source: span(snapshot, field, start + s, start + e),
                })
                .collect();
            Claim {
                id: ClaimId(format!("seg-{index}")),
                statement: text.clone(),
                subject: subject.clone(),
                predicate: "states".into(),
                value: None,
                polarity: polarity(&text),
                modality: modality(&text),
                epistemic_status: EpistemicStatus::Asserted,
                anchors: vec![anchor],
                context: if field == Field::Title {
                    Vec::new()
                } else {
                    context.clone()
                },
                context_group: None,
                conditions,
                quantifiers: Vec::new(),
                scope: None,
                time: None,
            }
        })
        .collect();
    Extraction {
        version: CLAIMS_VERSION.into(),
        key: snapshot.key.clone(),
        status: if partial {
            ExtractionStatus::Partial
        } else {
            ExtractionStatus::Complete
        },
        claims,
    }
}

fn span(snapshot: &Snapshot, field: Field, start: usize, end: usize) -> Span {
    let text = match field {
        Field::Title => &snapshot.title,
        Field::Body => &snapshot.body,
    };
    Span {
        field,
        start_utf8: start,
        end_utf8: end,
        quote: text[start..end].to_string(),
    }
}

/// Byte range of `text[start..end]` without surrounding whitespace, list
/// markers or quotes; `None` when nothing alphanumeric remains.
fn trimmed(text: &str, mut start: usize, end: usize) -> Option<(usize, usize)> {
    loop {
        let rest = &text[start..end];
        start += rest.len() - rest.trim_start().len();
        match marker(&text[start..end]) {
            Some(n) => start += n,
            None => break,
        }
    }
    let end = start + text[start..end].trim_end().len();
    let has_word = text[start..end].chars().any(char::is_alphanumeric);
    (start < end && has_word).then_some((start, end))
}

/// Length of a leading list marker ("-", "*", bullet, "1.", "1)", "a)")
/// that is followed by whitespace.
fn marker(rest: &str) -> Option<usize> {
    let first = rest.chars().next()?;
    let n = if matches!(
        first,
        '-' | '*' | '\u{2022}' | '\u{2013}' | '\u{2014}' | '\u{b7}'
    ) {
        first.len_utf8()
    } else {
        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        let n = if digits == 0 && first.is_alphabetic() && rest[first.len_utf8()..].starts_with(')')
        {
            first.len_utf8()
        } else {
            digits
        };
        if n == 0 || n > 3 || !matches!(rest[n..].chars().next(), Some('.') | Some(')')) {
            return None;
        }
        n + 1
    };
    rest[n..].starts_with(char::is_whitespace).then_some(n)
}

const ABBREVIATIONS: &[&str] = &[
    "e.g", "i.e", "etc", "vs", "mr", "mrs", "ms", "dr", "prof", "st", "no", "fig", "approx", "т.е",
    "напр", "др", "г", "гр", "ул", "бел", "вж", "с-р", "проф", "д-р", "стр", "млн", "млрд",
];

/// Sentence ranges over `body`. Boundaries: newlines, `.`, `!`, `?`, `…`
/// (with closing quotes/brackets) followed by whitespace or end of text,
/// except after abbreviations, single initials, or inside numbers.
pub fn sentences(body: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = body.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (at, c) = chars[i];
        let boundary_end = if c == '\n' {
            Some(at)
        } else if matches!(c, '.' | '!' | '?' | '…') {
            // Absorb runs like "?!" or "..." and closing quotes/brackets.
            let mut j = i + 1;
            while j < chars.len() && matches!(chars[j].1, '.' | '!' | '?' | '…') {
                j += 1;
            }
            while j < chars.len() && matches!(chars[j].1, '"' | '\'' | ')' | ']' | '»' | '”' | '’')
            {
                j += 1;
            }
            let next = chars.get(j).map(|&(_, c)| c);
            let terminal = next.is_none_or(char::is_whitespace);
            let end = chars.get(j).map_or(body.len(), |&(b, _)| b);
            if terminal && !(c == '.' && j == i + 1 && abbreviation(body, start, at)) {
                i = j - 1;
                Some(end)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(end) = boundary_end {
            if let Some(range) = trimmed(body, start, end) {
                out.push(range);
            }
            start = end;
        }
        i += 1;
    }
    if let Some(range) = trimmed(body, start, body.len()) {
        out.push(range);
    }
    out
}

/// True when the word that ends at `dot` (exclusive) is a known
/// abbreviation or a single-letter initial.
fn abbreviation(body: &str, start: usize, dot: usize) -> bool {
    let before = &body[start..dot];
    let word_start = before
        .char_indices()
        .rev()
        .find(|&(_, c)| c.is_whitespace() || c == '(')
        .map_or(0, |(i, c)| i + c.len_utf8());
    let word = before[word_start..].to_lowercase();
    if word.is_empty() {
        return false;
    }
    if word.chars().count() == 1 && word.chars().all(char::is_alphabetic) {
        return true;
    }
    // Enumerators at the start of a line or sentence ("1. First").
    if word.len() <= 3
        && word.chars().all(|c| c.is_ascii_digit())
        && before[..word_start].trim().is_empty()
    {
        return true;
    }
    ABBREVIATIONS.contains(&word.as_str())
}

/// Byte offsets of case-insensitive whole-word matches of `cue` in `text`.
fn find_words(text: &str, cue: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (i, _) in text.char_indices() {
        if text[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
        {
            continue;
        }
        let mut t = text[i..].char_indices();
        let mut matched = true;
        let mut end = i;
        for want in cue.chars() {
            match t.next() {
                Some((o, got)) if got.to_lowercase().eq(want.to_lowercase()) => {
                    end = i + o + got.len_utf8();
                }
                _ => {
                    matched = false;
                    break;
                }
            }
        }
        if matched
            && !text[end..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric)
        {
            out.push((i, end));
        }
    }
    out
}

fn has_any(text: &str, cues: &[&str]) -> bool {
    cues.iter().any(|cue| !find_words(text, cue).is_empty())
}

const CONDITION_CUES: &[(&str, ConditionKind)] = &[
    ("only if", ConditionKind::OnlyWhen),
    ("only when", ConditionKind::OnlyWhen),
    ("само ако", ConditionKind::OnlyWhen),
    ("само когато", ConditionKind::OnlyWhen),
    ("unless", ConditionKind::Unless),
    ("освен ако", ConditionKind::Unless),
    ("except", ConditionKind::Exception),
    ("с изключение на", ConditionKind::Exception),
    ("if", ConditionKind::If),
    ("when", ConditionKind::If),
    ("in case", ConditionKind::If),
    ("provided that", ConditionKind::If),
    ("ако", ConditionKind::If),
    ("когато", ConditionKind::If),
    ("в случай че", ConditionKind::If),
    ("при условие че", ConditionKind::If),
];

/// Condition spans relative to `text`: from the cue to the next clause
/// separator or terminal punctuation. Overlapping weaker cues ("if" inside
/// "only if", "ако" inside "освен ако") are suppressed.
pub fn conditions(text: &str) -> Vec<(ConditionKind, usize, usize)> {
    let mut found: Vec<(ConditionKind, usize, usize)> = Vec::new();
    for (cue, kind) in CONDITION_CUES {
        for (s, _) in find_words(text, cue) {
            if found.iter().any(|&(_, fs, fe)| s >= fs && s < fe) {
                continue;
            }
            let tail = &text[s..];
            let stop = tail
                .char_indices()
                .skip(cue.chars().count())
                .find(|&(_, c)| matches!(c, ',' | ';' | ':' | '.' | '!' | '?' | '…' | '—'))
                .map_or(tail.len(), |(o, _)| o);
            let e = s + tail[..stop].trim_end().len();
            if e > s {
                found.push((*kind, s, e));
            }
        }
    }
    found.sort_by_key(|&(_, s, _)| s);
    found
}

const NEGATION: &[&str] = &[
    "not",
    "never",
    "no",
    "cannot",
    "can't",
    "don't",
    "doesn't",
    "won't",
    "isn't",
    "aren't",
    "shouldn't",
    "mustn't",
    "without",
    "neither",
    "nor",
    "не",
    "никога",
    "без",
    "няма",
    "нито",
    "не бива",
];

pub fn polarity(text: &str) -> Polarity {
    if has_any(text, NEGATION) {
        Polarity::Negative
    } else {
        Polarity::Positive
    }
}

pub fn modality(text: &str) -> Modality {
    if text.trim_end().ends_with('?') {
        return Modality::Question;
    }
    let cues: &[(&[&str], Modality)] = &[
        (
            &[
                "must not",
                "mustn't",
                "should not",
                "shouldn't",
                "never",
                "forbidden",
                "prohibited",
                "не трябва",
                "не бива",
                "забранено",
                "никога",
            ],
            Modality::Prohibition,
        ),
        (
            &[
                "must",
                "should",
                "need to",
                "needs to",
                "required",
                "requires",
                "have to",
                "has to",
                "трябва",
                "необходимо",
                "изисква",
                "задължително",
            ],
            Modality::Requirement,
        ),
        (
            &[
                "want",
                "wants",
                "wish",
                "would like",
                "искам",
                "иска",
                "искаме",
                "бих искал",
            ],
            Modality::Desire,
        ),
        (
            &["will", "plan to", "going to", "ще", "планираме", "планирам"],
            Modality::Plan,
        ),
        (
            &[
                "may",
                "might",
                "could",
                "maybe",
                "perhaps",
                "може",
                "би могло",
                "вероятно",
            ],
            Modality::Possibility,
        ),
    ];
    cues.iter()
        .find(|(words, _)| has_any(text, words))
        .map_or(Modality::Assertion, |&(_, m)| m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph_v2::claims::{ObjectId, ProjectId, RevisionId, RevisionKey};

    fn snap(title: &str, body: &str) -> Snapshot {
        Snapshot {
            key: RevisionKey {
                project: ProjectId("p".into()),
                object: ObjectId("o".into()),
                revision: RevisionId("r".into()),
            },
            title: title.into(),
            body: body.into(),
        }
    }

    fn quotes(e: &Extraction) -> Vec<&str> {
        e.claims.iter().map(|c| c.statement.as_str()).collect()
    }

    #[test]
    fn english_sentences_have_exact_spans_and_title_context() {
        let s = snap(
            "Offline mode",
            "The app must work offline. Sync happens later, e.g. at night! Is 2.5 MB enough?",
        );
        let e = segment(&s);
        e.validate(&s).unwrap();
        assert_eq!(
            quotes(&e),
            [
                "The app must work offline.",
                "Sync happens later, e.g. at night!",
                "Is 2.5 MB enough?"
            ]
        );
        assert_eq!(e.claims[0].modality, Modality::Requirement);
        assert_eq!(e.claims[2].modality, Modality::Question);
        assert_eq!(e.claims[0].context[0].quote, "Offline mode");
        assert_eq!(e.claims[0].subject, "Offline mode");
    }

    #[test]
    fn bulgarian_sentences_spans_polarity_and_conditions() {
        let s = snap("Синхронизация", "Приложението не трябва да изпраща данни без съгласие. Ще синхронизираме само ако има Wi-Fi, освен ако потребителят не избере друго.\n- Напр. в 22 ч. всеки ден");
        let e = segment(&s);
        e.validate(&s).unwrap();
        assert_eq!(e.claims.len(), 3, "{:?}", quotes(&e));
        assert_eq!(e.claims[0].polarity, Polarity::Negative);
        assert_eq!(e.claims[0].modality, Modality::Prohibition);
        let kinds: Vec<_> = e.claims[1]
            .conditions
            .iter()
            .map(|c| (c.kind, c.source.quote.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                (ConditionKind::OnlyWhen, "само ако има Wi-Fi"),
                (
                    ConditionKind::Unless,
                    "освен ако потребителят не избере друго"
                )
            ]
        );
        assert_eq!(e.claims[2].statement, "Напр. в 22 ч. всеки ден");
    }

    #[test]
    fn compound_conditions_stay_in_one_segment() {
        let s = snap("Export", "Export runs only if the user is online, unless an admin disabled it; otherwise it waits.");
        let e = segment(&s);
        e.validate(&s).unwrap();
        assert_eq!(e.claims.len(), 1);
        let kinds: Vec<_> = e.claims[0].conditions.iter().map(|c| c.kind).collect();
        assert_eq!(kinds, [ConditionKind::OnlyWhen, ConditionKind::Unless]);
    }

    #[test]
    fn bullets_numbers_and_empty_body() {
        let s = snap("List", "1. First item\n2) Second item\n\n* third\n...\n");
        let e = segment(&s);
        e.validate(&s).unwrap();
        assert_eq!(quotes(&e), ["First item", "Second item", "third"]);
        let t = snap("Only a title idea", "   ");
        let e = segment(&t);
        e.validate(&t).unwrap();
        assert_eq!(quotes(&e), ["Only a title idea"]);
        assert!(e.claims[0].context.is_empty());
        let none = snap("", "");
        let e = segment(&none);
        e.validate(&none).unwrap();
        assert!(e.claims.is_empty());
        assert_eq!(e.status, ExtractionStatus::Complete);
    }

    #[test]
    fn deterministic_and_capped() {
        let body: String = (0..300)
            .map(|i| format!("Sentence number {i} is here. "))
            .collect();
        let s = snap("Many", &body);
        let a = segment(&s);
        let b = segment(&s);
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
        assert_eq!(a.claims.len(), MAX_SEGMENTS);
        assert_eq!(a.status, ExtractionStatus::Partial);
        a.validate(&s).unwrap();
    }

    #[test]
    fn multibyte_spans_never_split_characters() {
        let s = snap("Émoji 🚀", "Café ☕ is open. Ще бъде 🚀 скоро… Готово");
        let e = segment(&s);
        e.validate(&s).unwrap();
        assert_eq!(
            quotes(&e),
            ["Café ☕ is open.", "Ще бъде 🚀 скоро…", "Готово"]
        );
    }

    /// Offline export for the Phase 1b retrieval comparison. Read-only.
    /// CG25_SEGMENTS_DB=<arthur.db> CG25_SEGMENTS_OUT=<file.json>
    #[test]
    #[ignore]
    fn export_segments_for_retrieval_comparison() {
        let db = std::env::var("CG25_SEGMENTS_DB").expect("CG25_SEGMENTS_DB");
        let out = std::env::var("CG25_SEGMENTS_OUT").expect("CG25_SEGMENTS_OUT");
        let c =
            rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        let mut q = c.prepare("SELECT id, coalesce(project_id,''), title, body FROM knowledge_objects ORDER BY seq").unwrap();
        let rows: Vec<serde_json::Value> = q
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))
            .unwrap()
            .map(|row| {
                let (id, project, title, body) = row.unwrap();
                let e = segment(&snap(&title, &body));
                e.validate(&snap(&title, &body)).unwrap();
                serde_json::json!({
                    "object": id, "project": project, "title": title,
                    "segments": e.claims.iter().map(|c| serde_json::json!({
                        "text": c.statement, "start": c.anchors[0].start_utf8, "end": c.anchors[0].end_utf8,
                        "polarity": c.polarity, "modality": c.modality,
                        "conditions": c.conditions.iter().map(|k| (k.kind, k.source.quote.clone())).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        std::fs::write(out, serde_json::to_vec_pretty(&rows).unwrap()).unwrap();
    }
}
