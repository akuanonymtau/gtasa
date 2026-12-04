//! Batch planning: pre-filtering, deduplication, table grouping, and char-budgeted chunking.

use super::filter::is_translatable_entry;
use super::prompt::{AiTranslationInput, AiTranslationOutput};
use std::collections::{BTreeMap, HashMap};

/// Max combined source+draft characters per LLM batch request (~2.5k-3.5k tokens).
const MAX_CHUNK_CHARS: usize = 10_000;

#[derive(Debug, Clone)]
pub struct BatchTarget {
    pub table: String,
    pub crc32: u32,
}

#[derive(Debug, Clone)]
pub struct PlannedChunk {
    pub inputs: Vec<AiTranslationInput>,
    pub targets: Vec<Vec<BatchTarget>>,
}

impl PlannedChunk {
    pub fn total_targets(&self) -> usize {
        self.targets.iter().map(Vec::len).sum()
    }
}

/// Deduplicates `items` by `(source_text, draft)` and groups into char-budgeted chunks.
pub fn plan_translation_batches(
    items: Vec<AiTranslationInput>,
    max_items_per_chunk: usize,
) -> Vec<PlannedChunk> {
    let max_items = max_items_per_chunk.clamp(1, 200);
    let mut dedup: HashMap<(String, Option<String>), usize> = HashMap::new();
    let mut reps: Vec<AiTranslationInput> = Vec::new();
    let mut target_groups: Vec<Vec<BatchTarget>> = Vec::new();

    for item in items {
        if !is_translatable_entry(&item.source_text) {
            continue;
        }
        let draft = item
            .current_text
            .as_ref()
            .filter(|c| *c != &item.source_text && !c.trim().is_empty())
            .cloned();
        let key = (item.source_text.clone(), draft);
        let target = BatchTarget {
            table: item.table.clone(),
            crc32: item.crc32,
        };
        if let Some(&idx) = dedup.get(&key) {
            target_groups[idx].push(target);
        } else {
            let idx = reps.len();
            dedup.insert(key, idx);
            reps.push(item);
            target_groups.push(vec![target]);
        }
    }

    // Group unique items by table so each chunk minimizes repeated table names in prompts.
    let mut by_table: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, rep) in reps.iter().enumerate() {
        by_table.entry(rep.table.clone()).or_default().push(idx);
    }

    let ordered_indices: Vec<usize> = by_table.into_values().flatten().collect();
    let mut chunks = Vec::new();
    let mut cur_inputs = Vec::new();
    let mut cur_targets = Vec::new();
    let mut cur_chars = 0usize;

    for idx in ordered_indices {
        let rep = reps[idx].clone();
        let item_chars = rep.source_text.len()
            + rep.current_text.as_ref().map_or(0, String::len)
            + 16;

        if !cur_inputs.is_empty()
            && (cur_inputs.len() >= max_items || cur_chars + item_chars > MAX_CHUNK_CHARS)
        {
            chunks.push(PlannedChunk {
                inputs: std::mem::take(&mut cur_inputs),
                targets: std::mem::take(&mut cur_targets),
            });
            cur_chars = 0;
        }

        cur_chars += item_chars;
        cur_inputs.push(rep);
        cur_targets.push(std::mem::take(&mut target_groups[idx]));
    }

    if !cur_inputs.is_empty() {
        chunks.push(PlannedChunk {
            inputs: cur_inputs,
            targets: cur_targets,
        });
    }
    chunks
}

/// Expands deduplicated LLM outputs back to every matching `(table, crc32)` target.
pub fn expand_chunk_results(
    results: Vec<Result<AiTranslationOutput, String>>,
    targets: &[Vec<BatchTarget>],
) -> (Vec<AiTranslationOutput>, usize) {
    let mut outputs = Vec::new();
    let mut item_errors = 0usize;

    for (res, group) in results.into_iter().zip(targets.iter()) {
        match res {
            Ok(out) => {
                for t in group {
                    outputs.push(AiTranslationOutput {
                        table: t.table.clone(),
                        crc32: t.crc32,
                        translated_text: out.translated_text.clone(),
                        warning: out.warning.clone(),
                    });
                }
            }
            Err(_) => item_errors += group.len(),
        }
    }
    (outputs, item_errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(table: &str, crc32: u32, src: &str) -> AiTranslationInput {
        AiTranslationInput {
            table: table.to_string(),
            crc32,
            key: None,
            source_text: src.to_string(),
            current_text: None,
        }
    }

    #[test]
    fn deduplicates_identical_sources_and_skips_non_translatable() {
        let items = vec![
            mk("MAIN", 1, "Mission Passed!"),
            mk("SWEET1", 2, "Mission Passed!"),
            mk("MAIN", 3, "~1~"),
            mk("MAIN", 4, "Get in the car!"),
        ];
        let chunks = plan_translation_batches(items, 50);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].inputs.len(), 2);
        assert_eq!(chunks[0].total_targets(), 3);
    }

    #[test]
    fn splits_chunks_when_char_budget_exceeded() {
        let long_a = "A".repeat(6_000);
        let long_b = "B".repeat(6_000);
        let items = vec![mk("MAIN", 1, &long_a), mk("MAIN", 2, &long_b)];
        let chunks = plan_translation_batches(items, 100);
        assert_eq!(chunks.len(), 2);
    }
}
