use crate::candidate_pipeline::candidate::PostCandidate;
use crate::candidate_pipeline::query::ScoredPostsQuery;
use std::time::{SystemTime, UNIX_EPOCH};
use tonic::async_trait;
use xai_candidate_pipeline::scorer::Scorer;

/// RecencyScorer boosts recent content in the feed to surface fresh, timely posts.
///
/// This scorer applies a time-decay multiplier to post scores based on their age.
/// Recent posts receive a higher boost, while older posts receive diminishing multipliers.
///
/// The decay follows an exponential function:
///   multiplier = base_boost * exp(-decay_rate * age_in_hours)
///
/// This ensures that:
/// - Very recent posts (< 1 hour) get maximum boost
/// - Posts decay smoothly over time
/// - Very old posts approach a minimum multiplier floor
pub struct RecencyScorer {
    /// Base boost multiplier for brand new posts (default: 1.5)
    base_boost: f64,
    /// Decay rate per hour (default: 0.1, meaning ~10% decay per hour)
    decay_rate: f64,
    /// Minimum multiplier floor to prevent over-penalizing old content (default: 0.5)
    floor: f64,
    /// Half-life in hours - time for boost to decay to 50% (default: 6.93 hours for decay_rate=0.1)
    half_life_hours: f64,
}

impl Default for RecencyScorer {
    fn default() -> Self {
        Self::new(1.5, 0.1, 0.5)
    }
}

impl RecencyScorer {
    /// Create a new RecencyScorer with custom parameters
    ///
    /// # Arguments
    /// * `base_boost` - Maximum multiplier for brand new posts (e.g., 1.5 = 50% boost)
    /// * `decay_rate` - Exponential decay rate per hour (e.g., 0.1 = ~10% decay/hour)
    /// * `floor` - Minimum multiplier to prevent over-penalizing old posts (e.g., 0.5 = 50% of original)
    pub fn new(base_boost: f64, decay_rate: f64, floor: f64) -> Self {
        let half_life_hours = (2.0_f64).ln() / decay_rate;
        Self {
            base_boost,
            decay_rate,
            floor,
            half_life_hours,
        }
    }

    /// Calculate the recency multiplier for a post based on its age
    ///
    /// Formula: multiplier = floor + (base_boost - floor) * exp(-decay_rate * age_hours)
    fn calculate_multiplier(&self, age_ms: u64) -> f64 {
        let age_hours = age_ms as f64 / (1000.0 * 60.0 * 60.0);
        let decay = (-self.decay_rate * age_hours).exp();
        self.floor + (self.base_boost - self.floor) * decay
    }

    /// Get current time in milliseconds since UNIX epoch
    fn current_time_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}

#[async_trait]
impl Scorer<ScoredPostsQuery, PostCandidate> for RecencyScorer {
    #[xai_stats_macro::receive_stats]
    async fn score(
        &self,
        _query: &ScoredPostsQuery,
        candidates: &[PostCandidate],
    ) -> Result<Vec<PostCandidate>, String> {
        let current_time = Self::current_time_ms();

        let scored: Vec<PostCandidate> = candidates
            .iter()
            .map(|candidate| {
                // Calculate age and multiplier
                let multiplier = if let Some(created_at_ms) = candidate.created_at_ms {
                    if created_at_ms <= current_time {
                        let age_ms = current_time - created_at_ms;
                        self.calculate_multiplier(age_ms)
                    } else {
                        // Future timestamp (clock skew) - treat as brand new
                        self.base_boost
                    }
                } else {
                    // No timestamp available - use neutral multiplier
                    1.0
                };

                // Apply multiplier to the current score
                let boosted_score = candidate.score.map(|s| s * multiplier);

                PostCandidate {
                    score: boosted_score,
                    ..Default::default()
                }
            })
            .collect();

        Ok(scored)
    }

    fn update(&self, candidate: &mut PostCandidate, scored: PostCandidate) {
        candidate.score = scored.score;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recency_multiplier_brand_new() {
        let scorer = RecencyScorer::default();
        // Brand new post (0 age)
        let multiplier = scorer.calculate_multiplier(0);
        assert!((multiplier - 1.5).abs() < 0.01);
    }

    #[test]
    fn test_recency_multiplier_one_hour() {
        let scorer = RecencyScorer::default();
        // 1 hour old post
        let one_hour_ms = 60 * 60 * 1000;
        let multiplier = scorer.calculate_multiplier(one_hour_ms);
        // Should be between floor and base_boost
        assert!(multiplier > scorer.floor && multiplier < scorer.base_boost);
    }

    #[test]
    fn test_recency_multiplier_very_old() {
        let scorer = RecencyScorer::default();
        // 100 hours old post
        let very_old_ms = 100 * 60 * 60 * 1000;
        let multiplier = scorer.calculate_multiplier(very_old_ms);
        // Should approach floor
        assert!((multiplier - scorer.floor).abs() < 0.1);
    }

    #[test]
    fn test_half_life_calculation() {
        let scorer = RecencyScorer::default();
        // At half-life, multiplier should be halfway between base_boost and floor
        let half_life_ms = (scorer.half_life_hours * 60.0 * 60.0 * 1000.0) as u64;
        let multiplier = scorer.calculate_multiplier(half_life_ms);
        let expected = (scorer.base_boost + scorer.floor) / 2.0;
        assert!((multiplier - expected).abs() < 0.01);
    }
}
