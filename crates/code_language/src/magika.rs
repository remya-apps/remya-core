//! Magika standard_v3_3 inference, matching the upstream Rust reference
//! (`rust/lib/src/input.rs`, `file.rs`, `options.rs`) at the vendored commit.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use rten::{Model, ModelOptions, RunOptions, ThreadPool};
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;
use serde::Deserialize;

static MODEL: &[u8] = include_bytes!("../model/model.onnx");
static CONFIG: &str = include_str!("../model/config.min.json");

#[derive(Deserialize)]
pub(crate) struct Config {
    pub beg_size: usize,
    pub mid_size: usize,
    pub end_size: usize,
    pub use_inputs_at_offsets: bool,
    pub medium_confidence_threshold: f32,
    pub min_file_size_for_dl: usize,
    pub padding_token: i32,
    pub block_size: usize,
    pub target_labels_space: Vec<String>,
    pub thresholds: HashMap<String, f32>,
    pub overwrite_map: HashMap<String, String>,
}

struct Magika {
    config: Config,
    model: Model,
    options: RunOptions,
}

/// A small private pool instead of rten's all-cores global pool: measured on a
/// 16-thread CPU, 2 threads cost ~5.5 ms per snippet and +6 MB RSS after warm-up,
/// while all cores saved ~1 ms for +60 MB of per-thread arenas.
const THREADS: usize = 2;

/// The raw model verdict after thresholds and the overwrite map.
pub(crate) struct Prediction<'a> {
    pub label: &'a str,
    pub score: f32,
    pub confident: bool,
}

pub(crate) fn config() -> &'static Config {
    &magika().config
}

fn magika() -> &'static Magika {
    static MAGIKA: OnceLock<Magika> = OnceLock::new();
    MAGIKA.get_or_init(|| {
        // Both inputs are vendored and covered by tests, so failure is a build defect.
        let config: Config = serde_json::from_str(CONFIG).expect("vendored Magika config");
        assert!(config.mid_size == 0 && !config.use_inputs_at_offsets);
        // Graph optimization brings no measurable speedup for this small model, but
        // it spins up a process-wide rayon pool with one idle thread per core.
        let model = ModelOptions::with_all_ops()
            .enable_optimization(false)
            .load_static_slice(MODEL)
            .expect("vendored Magika model");
        let mut options = RunOptions::default();
        options.thread_pool = Some(Arc::new(ThreadPool::with_num_threads(THREADS)));
        Magika {
            config,
            model,
            options,
        }
    })
}

/// Returns `None` when the content is too small for the model, like Magika's
/// `min_file_size_for_dl` heuristic, which then answers `txt` without inference.
pub(crate) fn predict(content: &[u8]) -> Option<Prediction<'static>> {
    let Magika {
        config,
        model,
        options,
    } = magika();
    let prefix = &content[..content.len().min(config.block_size)];
    if strip_start(prefix).len() < config.min_file_size_for_dl {
        return None;
    }
    let features = extract_features(config, content);
    let input = NdTensor::from_data([1, features.len()], features);
    let output: NdTensor<f32, 2> = model
        .run_one(input.view().into(), Some(options.clone()))
        .ok()?
        .try_into()
        .ok()?;
    let scores = output.to_vec();
    let best = best_index(&scores);
    let trained = config.target_labels_space.get(best)?.as_str();
    let score = scores[best];
    let threshold = config.thresholds.get(trained).copied();
    let confident = score >= threshold.unwrap_or(config.medium_confidence_threshold);
    let label = config
        .overwrite_map
        .get(trained)
        .map_or(trained, String::as_str);
    Some(Prediction {
        label,
        score,
        confident,
    })
}

/// Leading `beg_size` bytes of the stripped first block, then trailing
/// `end_size` bytes of the stripped last block, padded with `padding_token`.
pub(crate) fn extract_features(config: &Config, content: &[u8]) -> Vec<i32> {
    let block = config.block_size.min(content.len());
    let beg = strip_start(&content[..block]);
    let end = strip_end(&content[content.len() - block..]);
    let mut features = vec![config.padding_token; config.beg_size + config.end_size];
    let (beg_features, end_features) = features.split_at_mut(config.beg_size);
    for (dst, src) in beg_features.iter_mut().zip(beg) {
        *dst = i32::from(*src);
    }
    let len = end_features.len().min(end.len());
    let start = end_features.len() - len;
    for (dst, src) in end_features[start..]
        .iter_mut()
        .zip(&end[end.len() - len..])
    {
        *dst = i32::from(*src);
    }
    features
}

fn is_whitespace(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == 0x0b
}

fn strip_start(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|b| !is_whitespace(*b))
        .unwrap_or(bytes.len());
    &bytes[start..]
}

fn strip_end(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .rposition(|b| !is_whitespace(*b))
        .map_or(0, |i| i + 1);
    &bytes[..end]
}

/// Upstream picks the last index among equal maxima.
fn best_index(scores: &[f32]) -> usize {
    let mut best = 0;
    for (index, &score) in scores.iter().enumerate() {
        if scores[best].max(score) == score {
            best = index;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Case {
        beg_size: usize,
        end_size: usize,
        block_size: usize,
        content: String,
        features: Vec<i32>,
    }

    /// A subset of upstream `tests_data/reference/features_extraction_examples.json.gz`.
    #[test]
    fn features_match_magika_reference() {
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../tests/features_reference.json")).unwrap();
        assert!(!cases.is_empty());
        for case in cases {
            let config = Config {
                beg_size: case.beg_size,
                end_size: case.end_size,
                block_size: case.block_size,
                ..serde_json::from_str(CONFIG).unwrap()
            };
            let content: Vec<u8> = case.content.bytes().collect();
            assert_eq!(
                extract_features(&config, &content),
                case.features,
                "{:?}",
                case.content
            );
        }
    }

    #[test]
    fn model_outputs_probabilities_for_every_label() {
        let Magika {
            config,
            model,
            options,
        } = magika();
        let features = extract_features(config, b"fn main() { println!(\"hi\"); }\n");
        let input = NdTensor::from_data([1, features.len()], features);
        let output: NdTensor<f32, 2> = model
            .run_one(input.view().into(), Some(options.clone()))
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!(output.shape(), [1, config.target_labels_space.len()]);
        let sum: f32 = output.to_vec().iter().sum();
        assert!((sum - 1.0).abs() < 1e-3, "{sum}");
    }
}
